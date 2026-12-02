use std::{path::PathBuf, sync::LazyLock};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::{BASE_PATH, DEFAULT_CONFIG_NAME, files};

pub static APP_CONFIG_PATH: LazyLock<PathBuf> = LazyLock::new(|| BASE_PATH.join("deadlocked.toml"));

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationConfig {
    pub first_launch: bool,
    pub radar_uuid: Uuid,
    pub config_name: String,
    pub overlay_enabled: bool,
}

impl Default for ApplicationConfig {
    fn default() -> Self {
        Self {
            first_launch: true,
            radar_uuid: Uuid::new_v4(),
            config_name: DEFAULT_CONFIG_NAME.to_owned(),
            overlay_enabled: true,
        }
    }
}

pub fn read_app_config() -> ApplicationConfig {
    files::load("application settings", APP_CONFIG_PATH.as_path(), |text| {
        toml::from_str(text).map_err(|err| err.to_string())
    })
}

#[allow(dead_code)]
pub fn write_app_config(config: &ApplicationConfig) {
    files::store(
        "application settings",
        APP_CONFIG_PATH.as_path(),
        toml::to_string(config).map_err(|err| err.to_string()),
    );
}
