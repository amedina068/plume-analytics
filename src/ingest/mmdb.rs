//! Reads a location database in the MaxMind format from the disk.
//!
//! The city database has 125 MB, so the server does not keep it in memory. A lookup reads some small blocks of the
//! file, and the system keeps the blocks that it uses often. The format is on <https://maxmind.github.io/MaxMind-DB/>.

use std::fs::File;
use std::io;
use std::net::IpAddr;
use std::os::unix::fs::FileExt;
use std::path::Path;

const MARKER: &[u8] = b"\xab\xcd\xefMaxMind.com";
/// The metadata is at the end of the file.
const MAX_METADATA: u64 = 128 * 1024;
/// The zeros between the tree and the values.
const SEPARATOR: u64 = 16;
const BLOCK: u64 = 4096;
/// The names are shorter. A longer text is damage.
const MAX_TEXT: u64 = 1024;

pub struct Database {
    file: File,
    kind: String,
    has_ipv6: bool,
    nodes: u64,
    node_size: u64,
}

impl Database {
    /// Reads only the metadata.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let start = size.saturating_sub(MAX_METADATA);
        let mut end = vec![0; (size - start) as usize];
        file.read_exact_at(&mut end, start)?;
        let marker = end.windows(MARKER.len()).rposition(|part| part == MARKER);
        let marker = marker.ok_or_else(|| damage("it has no metadata"))?;
        let metadata = start + (marker + MARKER.len()) as u64;

        let mut values = Values::new(&file, metadata);
        let nodes = values.number(metadata, "node_count")?;
        let bits = values.number(metadata, "record_size")?;
        let has_ipv6 = values.number(metadata, "ip_version")? == 6;
        let kind = values.text(metadata, &["database_type"])?.unwrap_or_default();
        if !matches!(bits, 24 | 28 | 32) || nodes > u64::from(u32::MAX) || nodes * bits / 4 + SEPARATOR > metadata {
            return Err(damage("the size of its tree is not correct"));
        }

        Ok(Self {
            file,
            kind,
            has_ipv6,
            nodes,
            node_size: bits / 4,
        })
    }

    /// For example `DBIP-City-Lite`.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn find(&self, ip: IpAddr) -> io::Result<Option<Record<'_>>> {
        // An IPv4 address is at `::a.b.c.d` in a tree with IPv6.
        let (address, levels) = match ip {
            IpAddr::V4(ip) if self.has_ipv6 => (u128::from(ip.to_bits()), 128),
            IpAddr::V4(ip) => (u128::from(ip.to_bits()) << 96, 32),
            IpAddr::V6(ip) if self.has_ipv6 => (ip.to_bits(), 128),
            IpAddr::V6(_) => return Ok(None),
        };
        let tree = self.nodes * self.node_size;
        let mut values = Values::new(&self.file, tree + SEPARATOR);
        let mut node = 0;
        for level in 0..levels {
            let is_right = (address >> (127 - level)) & 1 == 1;
            node = self.child(&mut values.blocks, node, is_right)?;
            if node >= self.nodes {
                break;
            }
        }

        // The number of nodes itself says that the address has no record.
        Ok((node > self.nodes).then(|| Record {
            start: tree + node - self.nodes,
            values,
        }))
    }

    fn child(&self, blocks: &mut Blocks<'_>, node: u64, is_right: bool) -> io::Result<u64> {
        let mut bytes = [0; 8];
        let bytes = &mut bytes[..self.node_size as usize];
        blocks.read(node * self.node_size, bytes)?;
        let side = bytes.len() / 2;

        Ok(match (bytes.len(), is_right) {
            // The two numbers of 28 bits share the byte in the middle.
            (7, false) => (u64::from(bytes[3] >> 4) << 24) | number(&bytes[..3]),
            (7, true) => (u64::from(bytes[3] & 15) << 24) | number(&bytes[4..]),
            (_, false) => number(&bytes[..side]),
            (_, true) => number(&bytes[side..]),
        })
    }
}

pub struct Record<'a> {
    start: u64,
    values: Values<'a>,
}

impl Record<'_> {
    /// The text at the end of a path of keys. In a list, the path uses the first item.
    pub fn text(&mut self, path: &[&str]) -> io::Result<Option<String>> {
        self.values.text(self.start, path)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Pointer,
    Text,
    Number,
    Map,
    List,
    Bool,
    Other,
}

#[derive(Clone, Copy)]
struct Value {
    kind: Kind,
    /// The bytes of a text or a number, the items of a map or a list, or the target of a pointer.
    size: u64,
    body: u64,
}

struct Values<'a> {
    blocks: Blocks<'a>,
    /// The pointers count from this position.
    base: u64,
}

impl<'a> Values<'a> {
    fn new(file: &'a File, base: u64) -> Self {
        let blocks = Blocks { file, read: Vec::new() };

        Self { blocks, base }
    }

    fn text(&mut self, start: u64, path: &[&str]) -> io::Result<Option<String>> {
        match self.at(start, path)? {
            Some(value) if value.kind == Kind::Text => self.string(value).map(Some),
            _ => Ok(None),
        }
    }

    fn number(&mut self, start: u64, key: &str) -> io::Result<u64> {
        match self.at(start, &[key])? {
            Some(value) if value.kind == Kind::Number => self.integer(value.body, value.size),
            _ => Err(damage("its metadata is not complete")),
        }
    }

    fn at(&mut self, start: u64, path: &[&str]) -> io::Result<Option<Value>> {
        let mut value = self.target(start)?;
        for key in path {
            if value.kind == Kind::List && value.size > 0 {
                value = self.target(value.body)?;
            }
            let Some(found) = self.field(value, key)? else {
                return Ok(None);
            };
            value = found;
        }

        Ok(Some(value))
    }

    fn field(&mut self, map: Value, key: &str) -> io::Result<Option<Value>> {
        if map.kind != Kind::Map {
            return Ok(None);
        }
        let mut at = map.body;
        for _ in 0..map.size {
            let name = self.target(at)?;
            let value = self.skip(at)?;
            if name.size == key.len() as u64 && self.string(name)? == key {
                return self.target(value).map(Some);
            }
            at = self.skip(value)?;
        }

        Ok(None)
    }

    /// The value at this position, or the value that the pointer at this position shows.
    fn target(&mut self, at: u64) -> io::Result<Value> {
        let value = self.value(at)?;
        if value.kind == Kind::Pointer {
            return self.value(self.base + value.size);
        }

        Ok(value)
    }

    /// The position after the value.
    fn skip(&mut self, start: u64) -> io::Result<u64> {
        let mut at = start;
        let mut left = 1;
        while left > 0 {
            let value = self.value(at)?;
            at = value.body;
            left -= 1;
            match value.kind {
                Kind::Map => left += value.size * 2,
                Kind::List => left += value.size,
                Kind::Pointer | Kind::Bool => {}
                Kind::Text | Kind::Number | Kind::Other => at += value.size,
            }
        }

        Ok(at)
    }

    fn value(&mut self, start: u64) -> io::Result<Value> {
        let first = self.integer(start, 1)?;
        let (kind, low) = (first >> 5, first & 31);
        let mut at = start + 1;
        if kind == 1 {
            let extra = (low >> 3) + 1;
            let offset = self.integer(at, extra)?;
            let high = (low & 7) << (8 * extra);
            let size = match extra {
                1 => high + offset,
                2 => high + offset + 2_048,
                3 => high + offset + 526_336,
                _ => offset,
            };

            return Ok(Value {
                kind: Kind::Pointer,
                size,
                body: at + extra,
            });
        }

        let kind = if kind == 0 {
            at += 1;
            7 + self.integer(at - 1, 1)?
        } else {
            kind
        };
        let kind = match kind {
            2 => Kind::Text,
            5 | 6 | 9 => Kind::Number,
            7 => Kind::Map,
            11 => Kind::List,
            14 => Kind::Bool,
            _ => Kind::Other,
        };
        let extra = low.saturating_sub(28);
        let size = match extra {
            0 => low,
            1 => 29 + self.integer(at, 1)?,
            2 => 285 + self.integer(at, 2)?,
            _ => 65_821 + self.integer(at, 3)?,
        };

        Ok(Value {
            kind,
            size,
            body: at + extra,
        })
    }

    fn integer(&mut self, at: u64, size: u64) -> io::Result<u64> {
        let mut bytes = [0; 8];
        let bytes = bytes
            .get_mut(..size as usize)
            .ok_or_else(|| damage("a number is too large"))?;
        self.blocks.read(at, bytes)?;

        Ok(number(bytes))
    }

    fn string(&mut self, value: Value) -> io::Result<String> {
        if value.size > MAX_TEXT {
            return Err(damage("a text is too long"));
        }
        let mut bytes = vec![0; value.size as usize];
        self.blocks.read(value.body, &mut bytes)?;

        String::from_utf8(bytes).map_err(|_| damage("a text is not UTF-8"))
    }
}

/// The blocks that one lookup used.
struct Blocks<'a> {
    file: &'a File,
    read: Vec<(u64, Vec<u8>)>,
}

impl Blocks<'_> {
    fn read(&mut self, start: u64, bytes: &mut [u8]) -> io::Result<()> {
        let mut at = start;
        let mut rest = bytes;
        while !rest.is_empty() {
            let block = self.block(at / BLOCK)?;
            let part = block.get((at % BLOCK) as usize..).unwrap_or_default();
            let size = part.len().min(rest.len());
            if size == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let (now, later) = rest.split_at_mut(size);
            now.copy_from_slice(&part[..size]);
            rest = later;
            at += size as u64;
        }

        Ok(())
    }

    fn block(&mut self, number: u64) -> io::Result<&[u8]> {
        let index = match self.read.iter().position(|(known, _)| *known == number) {
            Some(index) => index,
            None => {
                let mut block = vec![0; BLOCK as usize];
                let size = self.file.read_at(&mut block, number * BLOCK)?;
                block.truncate(size);
                self.read.push((number, block));
                self.read.len() - 1
            }
        };

        Ok(&self.read[index].1)
    }
}

fn number(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |number, byte| (number << 8) | u64::from(*byte))
}

fn damage(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
