use std::fs;
use std::io::Write as _;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use app::config::plume::Plume;
use app::ingest::geo;
use app::ingest::mmdb::Database;
use app::models::Site;
use flate2::Compression;
use flate2::write::GzEncoder;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use maxminddb::{Reader, geoip2};
use serde_json::{Value, json};

use crate::{CHROME, query};

/// A database with one network: 250.0.0.0/8 is in Mexico.
const COUNTRIES: &[u8] = include_bytes!("../fixtures/country.mmdb");
/// 251.0.0.0/8 is in Mexico City, 252.0.0.0/8 is in Toledo in Spain, 253.0.0.0/8 is in Mexico with no city, and
/// 3fff::/20 is in Toledo in the United States.
const CITIES: &[u8] = include_bytes!("../fixtures/city.mmdb");

/// Each application has a new folder, because the tests run at the same time.
fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("plume-test-{}", laravel::str::random(8)));
    fs::create_dir_all(&folder).expect("a folder");

    folder
}

fn with_download() -> Application {
    let path = folder().join("locations.mmdb");
    app::testing::configure()
        .with_envs([("GEOIP_DOWNLOAD", &*path.to_string_lossy())])
        .create()
}

fn with_countries_only() -> Application {
    let path = folder().join("locations.mmdb");
    app::testing::configure()
        .with_envs([("GEOIP_DOWNLOAD", &*path.to_string_lossy()), ("GEOIP_CITIES", "false")])
        .create()
}

fn with_own_file() -> Application {
    let folder = folder();
    let own = folder.join("own.mmdb");
    fs::write(&own, CITIES).expect("a file");
    app::testing::configure()
        .with_envs([
            ("GEOIP_DB", &*own.to_string_lossy()),
            ("GEOIP_DOWNLOAD", &*folder.join("locations.mmdb").to_string_lossy()),
        ])
        .create()
}

fn location_file() -> PathBuf {
    let config = laravel::config();

    config.section::<Plume>().location_file().expect("a path").into()
}

fn delete_folder(path: &Path) -> std::io::Result<()> {
    fs::remove_dir_all(path.parent().expect("a folder"))
}

fn packed(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(bytes)?;

    packed.finish()
}

async fn send(app: &Application, site: &Site, ip: &str, cloudflare: Option<&str>) {
    let body = json!({ "name": "pageview", "url": "https://a.test/", "site": site.domain });
    let mut request = app
        .post("/api/v1/events")
        .with_ip(ip.parse::<IpAddr>().expect("an address"))
        .header("user-agent", CHROME);
    if let Some(country) = cloudflare {
        request = request.header("cf-connecting-ip", ip).header("cf-ipcountry", country);
    }
    request.body(body.to_string()).await.assert_accepted();
}

async fn locations(app: &Application, site: &Site) -> laravel::Result<Value> {
    let body = json!({ "metrics": ["visitors"], "period": "today", "by": ["country", "region", "city"] });
    let mut rows = query(app, site, body).await?;
    rows.as_array_mut().expect("a list").sort_by_key(Value::to_string);

    Ok(rows)
}

#[laravel::test(app = with_download)]
async fn the_server_downloads_the_city_database(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-05-01T00:30:00Z".parse::<Timestamp>()?);
    let http = client::fake()
        .with("*city-lite-2026-05.mmdb.gz", 404)
        .with("*city-lite-2026-04.mmdb.gz", client::response().body(packed(CITIES)?))
        .with("*", 500);
    let path = location_file();

    geo::run_due().await?;
    geo::run_due().await?;
    http.assert_sent_count(2);
    assert_eq!(fs::read(&path)?, CITIES);
    assert!(!path.with_extension("tmp").exists());
    assert!(geo::has_cities());

    let site = Site::factory().create().await?;
    send(&app, &site, "251.0.0.1", None).await;
    send(&app, &site, "251.0.0.2", Some("MX")).await;
    send(&app, &site, "251.0.0.3", Some("CA")).await;
    send(&app, &site, "252.0.0.1", Some("XX")).await;
    send(&app, &site, "252.0.0.2", None).await;
    send(&app, &site, "3fff::1", None).await;
    assert_eq!(
        locations(&app, &site).await?,
        json!([
            ["CA", "(not set)", "(not set)", 1],
            ["ES", "Castille-La Mancha", "Toledo", 2],
            ["MX", "Mexico City", "Mexico City", 2],
            ["US", "Ohio", "Toledo", 1],
        ])
    );
    delete_folder(&path)?;

    Ok(())
}

#[laravel::test(app = with_download)]
async fn the_cities_replace_the_countries_of_an_older_version(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("*city-lite*", client::response().body(packed(CITIES)?));
    let path = location_file();
    fs::write(&path, COUNTRIES)?;
    let site = Site::factory().create().await?;

    send(&app, &site, "250.0.0.1", None).await;
    assert!(!geo::has_cities());

    // The file is open, and a rename replaces it.
    geo::run_due().await?;
    http.assert_sent_count(1);
    send(&app, &site, "252.0.0.1", None).await;
    assert_eq!(
        locations(&app, &site).await?,
        json!([
            ["ES", "Castille-La Mancha", "Toledo", 1],
            ["MX", "(not set)", "(not set)", 1],
        ])
    );
    delete_folder(&path)?;

    Ok(())
}

#[laravel::test(app = with_download)]
async fn a_bad_download_does_not_replace_the_file(_app: Application) -> laravel::Result<()> {
    let path = location_file();
    fs::write(&path, COUNTRIES)?;
    let complete = packed(CITIES)?;
    let incomplete = complete[..complete.len() / 2].to_vec();

    for body in [packed(b"not a database")?, incomplete, b"not a packed file".to_vec()] {
        let _http = client::fake().with("*", client::response().body(body));
        assert!(geo::update(&path, true).await.is_err());
        assert_eq!(fs::read(&path)?, COUNTRIES);
        assert!(!path.with_extension("tmp").exists());
    }
    delete_folder(&path)?;

    Ok(())
}

#[laravel::test(app = with_countries_only)]
async fn a_person_can_download_only_the_countries(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("*country-lite*", client::response().body(packed(COUNTRIES)?))
        .with("*", 500);
    let path = location_file();
    let site = Site::factory().create().await?;

    geo::run_due().await?;
    geo::run_due().await?;
    http.assert_sent_count(1);
    assert!(!geo::has_cities());
    send(&app, &site, "250.0.0.1", None).await;
    assert_eq!(
        locations(&app, &site).await?,
        json!([["MX", "(not set)", "(not set)", 1]])
    );
    delete_folder(&path)?;

    Ok(())
}

#[laravel::test(app = with_own_file)]
async fn the_file_of_the_person_has_priority(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("*", 500);
    let path = location_file();
    let site = Site::factory().create().await?;

    geo::run_due().await?;
    http.assert_nothing_sent();
    assert!(geo::has_cities());
    assert!(!geo::uses_db_ip());
    send(&app, &site, "252.0.0.1", None).await;
    assert_eq!(
        locations(&app, &site).await?,
        json!([["ES", "Castille-La Mancha", "Toledo", 1]])
    );
    delete_folder(&path)?;

    Ok(())
}

/// The crate `maxminddb` reads a file only from the memory, so Plume has a reader of its own.
#[test]
fn the_reader_gives_the_same_answers_as_the_crate() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let addresses = [
        "250.0.0.1",
        "251.255.0.1",
        "252.0.0.0",
        "252.255.255.255",
        "253.1.1.1",
        "254.0.0.1",
        "8.8.8.8",
        "3fff::1",
        "3fff:fff::",
        "2001:db8::1",
        "::1",
    ];
    for name in ["country.mmdb", "city.mmdb"] {
        let path = fixtures.join(name);
        let expected = Reader::open_readfile(&path).expect("a database");
        let database = Database::open(&path).expect("a database");
        assert_eq!(database.kind(), expected.metadata().database_type);
        for address in addresses {
            let ip: IpAddr = address.parse().expect("an address");
            let record: Option<geoip2::City<'_>> = expected
                .lookup(ip)
                .ok()
                .and_then(|found| found.decode().expect("a record"));
            let mut found = database.find(ip).expect("an answer");
            assert_eq!(found.is_some(), record.is_some(), "{address}");
            let (Some(record), Some(found)) = (record, &mut found) else {
                continue;
            };
            let mut text = |path: &[&str]| found.text(path).expect("a text");
            let region = record.subdivisions.first().and_then(|region| region.names.english);
            assert_eq!(text(&["country", "iso_code"]).as_deref(), record.country.iso_code);
            assert_eq!(text(&["subdivisions", "names", "en"]).as_deref(), region);
            assert_eq!(text(&["city", "names", "en"]).as_deref(), record.city.names.english);
        }
    }
}

#[test]
fn a_damaged_file_gives_an_error() {
    let path = folder().join("damaged.mmdb");
    let mut wrong_tree = CITIES.to_vec();
    // The last byte of the file is the size of a node.
    *wrong_tree.last_mut().expect("a byte") = 29;
    for bytes in [
        &b""[..],
        &CITIES[..CITIES.len() / 2],
        &CITIES[CITIES.len() - 60..],
        &wrong_tree,
    ] {
        fs::write(&path, bytes).expect("a file");
        assert!(Database::open(&path).is_err());
    }
    delete_folder(&path).expect("no folder");
}

#[laravel::test]
async fn the_download_makes_its_folder(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*city-lite*", client::response().body(packed(CITIES)?));
    let folder = folder();
    let path = folder.join("new/locations.mmdb");

    geo::update(&path, true).await?;

    assert!(path.exists());
    fs::remove_dir_all(&folder)?;

    Ok(())
}
