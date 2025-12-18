// Configuration file handling
// Reads config.json for batch operations

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    pub channels: Vec<ChannelConfig>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ChannelConfig {
    pub identifier: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    10
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_path = PathBuf::from("config.json");

        if !config_path.exists() {
            return Err(anyhow::anyhow!(
                "config.json not found. Create one with:\n\
                {{\n\
                  \"channels\": [\n\
                    {{\n\
                      \"identifier\": \"@channelname\",\n\
                      \"limit\": 10\n\
                    }}\n\
                  ]\n\
                }}"
            ));
        }

        let content = std::fs::read_to_string(&config_path)?;
        let config: Config = serde_json::from_str(&content)?;

        if config.channels.is_empty() {
            return Err(anyhow::anyhow!("No channels configured in config.json"));
        }

        Ok(config)
    }
}
