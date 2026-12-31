use laravel::db;
use sha2::{Digest, Sha256};

use super::Site;

/// What a key can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    AllSites,
    Site(i64),
}

impl Scope {
    pub fn has(self, site: &Site) -> bool {
        match self {
            Self::AllSites => true,
            Self::Site(id) => id == site.id,
        }
    }
}

/// A key that only reads.
pub async fn create(name: &str, scope: Scope) -> laravel::Result<String> {
    store(name, scope, false, None).await
}

/// Store a new key and return its plain token. Only the hash is stored. The key goes away with its creator.
pub async fn store(name: &str, scope: Scope, manage: bool, creator: Option<u64>) -> laravel::Result<String> {
    let known = db::query!("SELECT 1 FROM api_keys WHERE name = {name}")
        .scalar::<i64>()
        .await?;
    if known.is_some() {
        return Err(laravel::Error::msg(format!(
            "A key with the name {name} exists. Use another name."
        )));
    }
    let token = format!("plume_{}", laravel::str::random(40));
    let hash = hash(&token);
    let now = laravel::now().timestamp().as_second();

    let site_id = match scope {
        Scope::AllSites => None,
        Scope::Site(id) => Some(id),
    };

    db::query!(
        "INSERT INTO api_keys (name, token_hash, created_at, site_id, manage, created_by)
         VALUES ({name}, {hash}, {now}, {site_id}, {manage}, {creator})"
    )
    .insert()
    .await?;

    Ok(token)
}

/// `true` when the key can change its sites.
pub async fn can_manage(token: &str) -> laravel::Result<bool> {
    let hash = hash(token);
    let found = db::query!("SELECT 1 FROM api_keys WHERE token_hash = {hash} AND manage = 1")
        .scalar::<i64>()
        .await?;

    Ok(found.is_some())
}

/// The administrator who created the key, or `None` for a key of the command line.
pub async fn creator(token: &str) -> laravel::Result<Option<u64>> {
    let hash = hash(token);
    let found: Vec<(Option<u64>,)> = db::query!("SELECT created_by FROM api_keys WHERE token_hash = {hash}")
        .select_as()
        .await?;

    Ok(found.first().and_then(|(id,)| *id))
}

/// Returns `None` when the key does not exist.
pub async fn scope(token: &str) -> laravel::Result<Option<Scope>> {
    let hash = hash(token);
    let found: Vec<(Option<i64>,)> = db::query!("SELECT site_id FROM api_keys WHERE token_hash = {hash}")
        .select_as()
        .await?;

    Ok(found
        .first()
        .map(|(site_id,)| site_id.map_or(Scope::AllSites, Scope::Site)))
}

/// Returns `false` when no key has this name.
pub async fn delete(name: &str) -> laravel::Result<bool> {
    Ok(db::query!("DELETE FROM api_keys WHERE name = {name}").delete().await? > 0)
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
