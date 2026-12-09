use super::infrastructure::{config::Config, tuya};
use std::path::Path;

pub async fn probe(path: &Path) -> Result<(), String> {
    tuya::probe(Config::load(path)?).await
}
