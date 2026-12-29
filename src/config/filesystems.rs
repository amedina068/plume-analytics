use laravel::config::filesystems::{Filesystems, S3Disk};
use laravel::config::{self, Env};

/// The bucket of `BACKUP_S3_BUCKET`.
pub const BACKUPS: &str = "backups";

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    let text = |name| env.get::<String>(name).filter(|value| !value.is_empty());

    if let Some(bucket) = text("BACKUP_S3_BUCKET") {
        let region = text("BACKUP_S3_REGION").unwrap_or_else(|| "us-east-1".to_owned());
        let mut disk = S3Disk::new(bucket, region).prefix(text("BACKUP_S3_PREFIX").unwrap_or_default());
        if let Some(endpoint) = text("BACKUP_S3_ENDPOINT") {
            disk = disk.endpoint(endpoint).path_style();
        }
        // Without these two values, the AWS SDK uses `AWS_ACCESS_KEY_ID` or the IAM role of the server.
        if let (Some(id), Some(secret)) = (text("BACKUP_S3_ACCESS_KEY_ID"), text("BACKUP_S3_SECRET_ACCESS_KEY")) {
            disk = disk.credentials(id, secret);
        }
        filesystems.add_disk(BACKUPS, disk);
    }

    filesystems
}
