//! Finds a newer version of Plume on GitHub. The request has no data of the visitors and no data of the server.

use laravel::cache;
use laravel::http::client;
use laravel::time::ToSpan;
use serde::Deserialize;

use crate::config::plume::Plume;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const SOURCE: &str = "https://api.github.com/repos/amedina068/plume-analytics/releases/latest";
const KEY: &str = "latest-version";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

pub async fn run_due() -> laravel::Result<()> {
    if !laravel::config().section::<Plume>().update_check {
        return Ok(());
    }
    if let Err(error) = check().await {
        tracing::warn!(
            %error,
            "Could not read the newest version of Plume. The server tries again in six hours. \
             To stop this request, set UPDATE_CHECK to false."
        );
    }

    Ok(())
}

pub async fn check() -> laravel::Result<()> {
    // GitHub refuses a request with no user agent.
    let response = client::get(SOURCE)
        .header("user-agent", "Plume")
        .timeout(10.seconds())
        .await?;
    if !response.successful() {
        return Err(laravel::Error::msg(format!(
            "GitHub answered {}.",
            response.status().as_u16()
        )));
    }
    let release: Release = response.json()?;
    if let Some([major, minor, patch]) = parse(&release.tag_name) {
        cache::put(KEY, format!("{major}.{minor}.{patch}"), 2.days()).await?;
    }

    Ok(())
}

/// The newest version, or `None` if the server has it.
pub async fn newer() -> laravel::Result<Option<String>> {
    let latest: Option<String> = cache::get(KEY).await?;

    Ok(latest.filter(|latest| parse(latest) > parse(VERSION)))
}

/// The three numbers of a version. The answer comes from another server, so no other text gets to the page.
fn parse(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];

    parts.next().is_none().then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse("v0.10.0") > parse("0.9.9"));
        assert_eq!(parse("v1.2.3"), parse("1.2.3"));
        for wrong in ["", "1.2", "1.2.3.4", "1.2.3-beta", "<b>1</b>.2.3"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
