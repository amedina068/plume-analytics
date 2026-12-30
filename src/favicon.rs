//! The icons of the sites. The server gets each icon from the site itself and keeps a copy. Thus, no other service learns
//! the names of the sites, and the browser of a reader asks only Plume.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;

use ipnet::IpNet;
use laravel::db;
use laravel::http::client::{Client, reqwest};
use laravel::stream::TryStreamExt;
use laravel::task;
use laravel::time::ToSpan;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use url::{Host, Url};

const DAY: i64 = 86_400;
const MAX_PAGE: usize = 512 * 1024;
const MAX_ICON: usize = 256 * 1024;
const MAX_REDIRECTS: usize = 5;
/// The networks that are not on the internet. A person can add a site whose name points to one of them.
const NOT_PUBLIC: [&str; 15] = [
    "0.0.0.0/8",
    "10.0.0.0/8",
    "100.64.0.0/10",
    "127.0.0.0/8",
    "169.254.0.0/16",
    "172.16.0.0/12",
    "192.0.0.0/24",
    "192.168.0.0/16",
    "198.18.0.0/15",
    "224.0.0.0/3",
    // The addresses of the internet are in 2000::/3. These networks contain an IPv4 address.
    "::/3",
    "4000::/2",
    "8000::/1",
    "2001::/32",
    "2002::/16",
];

pub struct Icon {
    pub image: Vec<u8>,
    pub kind: &'static str,
}

/// Get the icon of each new site, and look for a new icon each week.
pub async fn run_due() -> laravel::Result<()> {
    let now = laravel::now().timestamp().as_second();
    let due: Vec<(i64, String)> = db::query!(
        "SELECT sites.id, sites.domain FROM sites LEFT JOIN favicons ON favicons.site_id = sites.id
         WHERE checked_at IS NULL OR checked_at < {now} - {DAY} * CASE WHEN image IS NULL THEN 1 ELSE 7 END
         LIMIT 5"
    )
    .select_as()
    .await?;
    if due.is_empty() {
        return Ok(());
    }

    let client = client();
    for (site, domain) in due {
        let icon = find(&client, &domain).await;
        let (image, kind) = icon.map(|icon| (icon.image, icon.kind)).unzip();
        // A site that does not answer today keeps its last icon.
        db::query!(
            "INSERT INTO favicons (site_id, image, kind, checked_at)
             SELECT id, {image}, {kind}, {now} FROM sites WHERE id = {site}
             ON CONFLICT (site_id) DO UPDATE SET
                image = ifnull(excluded.image, image), kind = ifnull(excluded.kind, kind), checked_at = excluded.checked_at"
        )
        .insert()
        .await?;
    }

    Ok(())
}

/// The stored icon of a site, and its content type.
pub async fn of(site: i64) -> laravel::Result<Option<(Vec<u8>, String)>> {
    db::query!("SELECT image, kind FROM favicons WHERE site_id = {site} AND image IS NOT NULL")
        .select_one_as()
        .await
}

fn client() -> Client {
    Client::new()
        .timeout(10.seconds())
        .connect_timeout(5.seconds())
        .user_agent("Plume")
        .configure_transport(|transport| {
            transport
                .no_proxy()
                .dns_resolver(Arc::new(PublicOnly))
                .redirect(Policy::custom(|attempt| {
                    if attempt.previous().len() < MAX_REDIRECTS && is_allowed(attempt.url()) {
                        attempt.follow()
                    } else {
                        attempt.stop()
                    }
                }))
        })
}

/// The first icon of the page that is an image. Many sites have an empty `/favicon.ico`, so this address is the last.
async fn find(client: &Client, domain: &str) -> Option<Icon> {
    let home = Url::parse(&format!("https://{domain}/")).ok()?;
    let page = get(client, &home, MAX_PAGE).await;
    let mut links = page.map_or_else(Vec::new, |(page, address)| {
        icon_links(&String::from_utf8_lossy(&page), &address)
    });
    links.truncate(4);
    links.extend(home.join("/favicon.ico"));

    for link in links {
        if let Some((image, _)) = get(client, &link, MAX_ICON).await
            && image.len() < MAX_ICON
            && let Some(kind) = kind(&image)
        {
            return Some(Icon { image, kind });
        }
    }

    None
}

/// The start of an answer, with a maximum size, and its address after the redirects.
async fn get(client: &Client, url: &Url, max: usize) -> Option<(Vec<u8>, Url)> {
    if !is_allowed(url) {
        return None;
    }
    let response = client.get(url.as_str()).stream().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let address = Url::parse(response.url()).unwrap_or_else(|_| url.clone());
    let mut body = Vec::new();
    let mut chunks = response.chunks();
    while let Some(chunk) = chunks.try_next().await.ok()? {
        body.extend_from_slice(&chunk);
        if body.len() >= max {
            body.truncate(max);
            break;
        }
    }

    Some((body, address))
}

/// A name on the usual port. An address with numbers does not go through `PublicOnly`.
fn is_allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.port().is_none() && matches!(url.host(), Some(Host::Domain(_)))
}

/// The connection uses the addresses of this answer, so a second answer of the DNS server cannot change them.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str().to_owned();
            let found = task::spawn_blocking(move || (host.as_str(), 0).to_socket_addrs())
                .await
                .map_err(|error| error.to_string())??;
            let public: Vec<SocketAddr> = found.filter(|address| is_public(address.ip())).collect();
            if public.is_empty() {
                return Err("The site has no public address.".into());
            }

            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    let ip = ip.to_canonical();

    !NOT_PUBLIC
        .iter()
        .filter_map(|network| network.parse::<IpNet>().ok())
        .any(|network| network.contains(&ip))
}

/// The addresses of the `<link>` tags. The icons for phones come last, because they often have a large border.
fn icon_links(page: &str, address: &Url) -> Vec<Url> {
    let lower = page.to_ascii_lowercase();
    let mut links: Vec<(bool, Url)> = lower
        .match_indices("<link")
        .filter_map(|(start, _)| {
            let tag = &page[start..start + lower[start..].find('>')?];
            let rel = attribute(tag, "rel")?.to_ascii_lowercase();
            let is_icon = rel.split_whitespace().any(|name| name == "icon");
            if !is_icon && !rel.contains("apple-touch-icon") {
                return None;
            }
            let href = attribute(tag, "href")?.trim().replace("&amp;", "&");

            Some((!is_icon, address.join(&href).ok()?))
        })
        .collect();
    links.sort_by_key(|(is_last, _)| *is_last);

    links.into_iter().map(|(_, link)| link).collect()
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let value = lower.match_indices(name).find_map(|(start, _)| {
        let before = tag[..start].chars().next_back()?;
        let after = tag[start + name.len()..].trim_start().strip_prefix('=')?;
        (before.is_whitespace() || matches!(before, '"' | '\'')).then(|| after.trim_start())
    })?;
    let quote = value.chars().next().filter(|first| matches!(first, '"' | '\''));

    match quote {
        Some(quote) => value[1..].split(quote).next(),
        None => value.split(|char: char| char.is_whitespace()).next(),
    }
}

/// The type comes from the content, because the header of the site can be wrong.
fn kind(image: &[u8]) -> Option<&'static str> {
    const STARTS: [(&[u8], &str); 5] = [
        (b"\x89PNG", "image/png"),
        (b"\0\0\x01\0", "image/x-icon"),
        (b"\xff\xd8\xff", "image/jpeg"),
        (b"GIF8", "image/gif"),
        (b"<svg", "image/svg+xml"),
    ];
    let start = image.trim_ascii_start();
    if let Some((_, kind)) = STARTS.iter().find(|(bytes, _)| start.starts_with(bytes)) {
        return Some(kind);
    }
    if image.starts_with(b"RIFF") && image.get(8..12) == Some(b"WEBP") {
        return Some("image/webp");
    }
    let head = String::from_utf8_lossy(&start[..start.len().min(1024)]);

    (head.starts_with("<?xml") && head.contains("<svg")).then_some("image/svg+xml")
}

#[cfg(test)]
mod tests {
    use super::{icon_links, is_allowed, is_public, kind};
    use url::Url;

    #[test]
    fn it_reads_the_icons_of_a_page() -> Result<(), url::ParseError> {
        let page = r#"<HEAD><link rel="stylesheet" href="/a.css"><link rel="mask-icon" href="/mask.svg">
            <link rel="apple-touch-icon" href="/phone.png"><LINK data-href="no" href='img/icon.png?a=1&amp;b=2' REL="shortcut icon">
            <link rel=icon href=https://cdn.test/i.svg >é<link rel="icon"></head>"#;
        let links = icon_links(page, &Url::parse("https://a.test/en/")?);
        let links: Vec<_> = links.iter().map(Url::as_str).collect();
        assert_eq!(
            links,
            [
                "https://a.test/en/img/icon.png?a=1&b=2",
                "https://cdn.test/i.svg",
                "https://a.test/phone.png"
            ]
        );

        Ok(())
    }

    #[test]
    fn it_asks_only_the_internet() -> Result<(), Box<dyn std::error::Error>> {
        for ip in ["93.184.215.14", "2606:4700::1111"] {
            assert!(is_public(ip.parse()?), "{ip}");
        }
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "169.254.169.254",
            "100.100.100.200",
            "192.168.1.1",
            "255.255.255.255",
            "::1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "fd00::1",
            "fe80::1",
            "2002:a00:1::",
        ] {
            assert!(!is_public(ip.parse()?), "{ip}");
        }
        assert!(is_allowed(&Url::parse("https://a.test/icon.png")?));
        for url in [
            "https://10.0.0.1/",
            "https://[::1]/",
            "https://a.test:8443/",
            "file:///etc/passwd",
        ] {
            assert!(!is_allowed(&Url::parse(url)?), "{url}");
        }

        Ok(())
    }

    #[test]
    fn only_an_image_is_an_icon() {
        assert_eq!(kind(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(kind(b"\n<svg xmlns=''>"), Some("image/svg+xml"));
        assert_eq!(kind(b"<?xml version='1.0'?><svg>"), Some("image/svg+xml"));
        assert_eq!(kind(b""), None);
        assert_eq!(kind(b"<!doctype html><svg>"), None);
    }
}
