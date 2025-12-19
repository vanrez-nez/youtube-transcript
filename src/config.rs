// Configuration file handling
// Reads config.json for batch operations

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    pub channels: Vec<ChannelConfig>,
    #[serde(default = "default_llm_config")]
    pub llm: LlmConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ChannelConfig {
    pub identifier: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LlmConfig {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    pub default_provider: String,
    pub openai: ProviderConfig,
    pub claude: ProviderConfig,
    pub groq: ProviderConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ProviderConfig {
    pub model: String,
    pub max_tokens: usize,
    pub temperature: f32,
    #[serde(default = "default_template")]
    pub template: String,
}

fn default_limit() -> usize {
    10
}

fn default_enabled() -> bool {
    true
}

fn default_template() -> String {
    "digest.md".to_string()
}

fn default_llm_config() -> LlmConfig {
    LlmConfig {
        enabled: true,
        default_provider: "groq".to_string(),
        openai: ProviderConfig {
            model: "gpt-4o".to_string(),
            max_tokens: 2000,
            temperature: 0.3,
            template: default_template(),
        },
        claude: ProviderConfig {
            model: "claude-3-5-haiku-20241022".to_string(),
            max_tokens: 2000,
            temperature: 0.3,
            template: default_template(),
        },
        groq: ProviderConfig {
            model: "llama-3.3-70b-versatile".to_string(),
            max_tokens: 2000,
            temperature: 0.3,
            template: default_template(),
        },
    }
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
