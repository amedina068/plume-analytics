use std::fs;
use std::io::Write as _;

use app::ingest::geo;
use app::models::Site;
use flate2::Compression;
use flate2::write::GzEncoder;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use crate::{CHROME, query};

/// A database with one network: 250.0.0.0/8 is in Mexico. No other test uses this network, because all the tests of
/// this process have the same open database.
const COUNTRIES: &[u8] = include_bytes!("../fixtures/country.mmdb");

#[laravel::test]
async fn the_server_downloads_the_country_database(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-05-01T00:30:00Z".parse::<Timestamp>()?);
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(COUNTRIES)?;
    let http = client::fake()
        .with("*country-lite-2026-05.mmdb.gz", 404)
        .with(
            "*country-lite-2026-04.mmdb.gz",
            client::response().body(packed.finish()?),
        )
        .with("*", 500);
    let folder = std::env::temp_dir().join(format!("plume-test-{}", laravel::str::random(8)));
    fs::create_dir_all(&folder)?;
    let path = folder.join("countries.mmdb");

    geo::update(&path).await?;
    geo::update(&path).await?;
    http.assert_sent_count(2);
    assert_eq!(fs::read(&path)?, COUNTRIES);

    let site = Site::factory().create().await?;
    let send = async |ip: [u8; 4], cloudflare: Option<&str>| {
        let body = json!({ "name": "pageview", "url": "https://a.test/", "site": site.domain });
        let mut request = app.post("/api/v1/events").with_ip(ip).header("user-agent", CHROME);
        if let Some(country) = cloudflare {
            let address = ip.map(|part| part.to_string()).join(".");
            request = request
                .header("cf-connecting-ip", address)
                .header("cf-ipcountry", country);
        }
        request.body(body.to_string()).await.assert_accepted();
    };
    send([250, 0, 0, 1], None).await;
    send([250, 0, 0, 2], Some("XX")).await;
    send([250, 0, 0, 3], Some("CA")).await;
    let body = json!({ "metrics": ["visitors"], "period": "today", "by": ["country"] });
    assert_eq!(query(&app, &site, body).await?, json!([["MX", 2], ["CA", 1]]));
    fs::remove_dir_all(&folder)?;

    Ok(())
}

#[laravel::test]
async fn a_wrong_download_does_not_replace_the_file(_app: Application) -> laravel::Result<()> {
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(b"not a database")?;
    let _http = client::fake().with("*", client::response().body(packed.finish()?));
    let path = std::env::temp_dir().join(format!("plume-test-{}.mmdb", laravel::str::random(8)));

    assert!(geo::update(&path).await.is_err());
    assert!(!path.exists());
    assert!(!path.with_extension("tmp").exists());

    Ok(())
}
