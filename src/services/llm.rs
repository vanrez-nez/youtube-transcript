// LLM service for generating transcript digests
// Supports OpenAI, Anthropic, and Groq APIs

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::env;
use std::time::Duration;

#[derive(Clone)]
pub struct LLMService {
    openai_api_key: Option<String>,
    anthropic_api_key: Option<String>,
    groq_api_key: Option<String>,
}

// OpenAI API structures
#[derive(Serialize)]
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    max_tokens: usize,
    temperature: f32,
}

#[derive(Serialize)]
struct OpenAIMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct OpenAIResponse {
    choices: Vec<OpenAIChoice>,
}

#[derive(Deserialize)]
struct OpenAIChoice {
    message: OpenAIMessageResponse,
}

#[derive(Deserialize)]
struct OpenAIMessageResponse {
    content: String,
}

// Anthropic API structures
#[derive(Serialize)]
struct AnthropicRequest {
    model: String,
    max_tokens: usize,
    temperature: f32,
    messages: Vec<AnthropicMessage>,
}

#[derive(Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct AnthropicResponse {
    content: Vec<AnthropicContent>,
}

#[derive(Deserialize)]
struct AnthropicContent {
    text: String,
}

impl LLMService {
    pub fn new() -> Result<Self> {
        let openai_api_key = env::var("OPENAI_API_KEY").ok();
        let anthropic_api_key = env::var("ANTHROPIC_API_KEY").ok();
        let groq_api_key = env::var("GROQ_API_KEY").ok();

        Ok(Self {
            openai_api_key,
            anthropic_api_key,
            groq_api_key,
        })
    }

    // Extract retry delay from rate limit response headers
    fn get_retry_delay(response: &reqwest::Response) -> Option<Duration> {
        // Check for Retry-After header (in seconds)
        if let Some(retry_after) = response.headers().get("retry-after") {
            if let Ok(retry_str) = retry_after.to_str() {
                if let Ok(seconds) = retry_str.parse::<u64>() {
                    return Some(Duration::from_secs(seconds));
                }
            }
        }

        // Check for X-RateLimit-Reset (Unix timestamp)
        if let Some(reset_time) = response.headers().get("x-ratelimit-reset") {
            if let Ok(reset_str) = reset_time.to_str() {
                if let Ok(timestamp) = reset_str.parse::<i64>() {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as i64;
                    let wait_seconds = (timestamp - now).max(0);
                    return Some(Duration::from_secs(wait_seconds as u64));
                }
            }
        }

        // Check for X-RateLimit-Reset-Requests (time until reset, in format like "6m0s")
        if let Some(reset_requests) = response.headers().get("x-ratelimit-reset-requests") {
            if let Ok(reset_str) = reset_requests.to_str() {
                // Parse formats like "6m0s", "30s", "1m30s"
                if let Some(seconds) = Self::parse_duration_string(reset_str) {
                    return Some(Duration::from_secs(seconds));
                }
            }
        }

        None
    }

    // Parse duration strings like "6m0s", "30s", "1m30s" into seconds
    fn parse_duration_string(s: &str) -> Option<u64> {
        let mut total_seconds = 0u64;
        let mut current_num = String::new();

        for ch in s.chars() {
            if ch.is_ascii_digit() {
                current_num.push(ch);
            } else if ch == 'm' {
                if let Ok(minutes) = current_num.parse::<u64>() {
                    total_seconds += minutes * 60;
                }
                current_num.clear();
            } else if ch == 's' {
                if let Ok(seconds) = current_num.parse::<u64>() {
                    total_seconds += seconds;
                }
                current_num.clear();
            } else if ch == 'h' {
                if let Ok(hours) = current_num.parse::<u64>() {
                    total_seconds += hours * 3600;
                }
                current_num.clear();
            }
        }

        if total_seconds > 0 {
            Some(total_seconds)
        } else {
            None
        }
    }

    pub async fn generate_digest(
        &self,
        provider: &str,
        model: &str,
        max_tokens: usize,
        temperature: f32,
        template: &str,
        transcript_text: &str,
    ) -> Result<String> {
        // Construct the full prompt by combining template with transcript
        let prompt = format!(
            "{}\n\n# TRANSCRIPT\n\n{}",
            template, transcript_text
        );

        match provider.to_lowercase().as_str() {
            "openai" => self.call_openai(model, max_tokens, temperature, &prompt).await,
            "anthropic" | "claude" => {
                self.call_anthropic(model, max_tokens, temperature, &prompt)
                    .await
            }
            "groq" => self.call_groq(model, max_tokens, temperature, &prompt).await,
            _ => Err(anyhow::anyhow!("Unknown provider: {}", provider)),
        }
    }

    async fn call_openai(
        &self,
        model: &str,
        max_tokens: usize,
        temperature: f32,
        prompt: &str,
    ) -> Result<String> {
        let api_key = self
            .openai_api_key
            .as_ref()
            .context("OPENAI_API_KEY not set in .env")?;

        let client = reqwest::Client::new();

        let request = OpenAIRequest {
            model: model.to_string(),
            messages: vec![OpenAIMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens,
            temperature,
        };

        // Retry up to 3 times with rate limit handling
        let max_retries = 3;
        let mut retry_count = 0;

        loop {
            let response = client
                .post("https://api.openai.com/v1/chat/completions")
                .header("Authorization", format!("Bearer {}", api_key))
                .header("Content-Type", "application/json")
                .json(&request)
                .send()
                .await
                .context("Failed to send request to OpenAI")?;

            let status = response.status();

            // Handle rate limit (429)
            if status.as_u16() == 429 {
                retry_count += 1;
                if retry_count > max_retries {
                    let error_text = response.text().await.unwrap_or_default();
                    return Err(anyhow::anyhow!(
                        "OpenAI rate limit exceeded after {} retries: {}",
                        max_retries,
                        error_text
                    ));
                }

                // Get retry delay from headers or use exponential backoff
                let retry_delay = Self::get_retry_delay(&response)
                    .unwrap_or_else(|| Duration::from_secs(2u64.pow(retry_count)));

                tracing::warn!(
                    "OpenAI rate limit hit, waiting {:?} before retry {}/{}",
                    retry_delay,
                    retry_count,
                    max_retries
                );

                tokio::time::sleep(retry_delay).await;
                continue;
            }

            if !status.is_success() {
                let error_text = response.text().await.unwrap_or_default();
                return Err(anyhow::anyhow!(
                    "OpenAI API error {}: {}",
                    status,
                    error_text
                ));
            }

            let response_data: OpenAIResponse = response
                .json()
                .await
                .context("Failed to parse OpenAI response")?;

            return response_data
                .choices
                .first()
                .map(|c| c.message.content.clone())
                .context("No response from OpenAI");
        }
    }

    async fn call_anthropic(
        &self,
        model: &str,
        max_tokens: usize,
        temperature: f32,
        prompt: &str,
    ) -> Result<String> {
        let api_key = self
            .anthropic_api_key
            .as_ref()
            .context("ANTHROPIC_API_KEY not set in .env")?;

        let client = reqwest::Client::new();

        let request = AnthropicRequest {
            model: model.to_string(),
            max_tokens,
            temperature,
            messages: vec![AnthropicMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
        };

        // Retry up to 3 times with rate limit handling
        let max_retries = 3;
        let mut retry_count = 0;

        loop {
            let response = client
                .post("https://api.anthropic.com/v1/messages")
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .header("Content-Type", "application/json")
                .json(&request)
                .send()
                .await
                .context("Failed to send request to Anthropic")?;

            let status = response.status();

            // Handle rate limit (429)
            if status.as_u16() == 429 {
                retry_count += 1;
                if retry_count > max_retries {
                    let error_text = response.text().await.unwrap_or_default();
                    return Err(anyhow::anyhow!(
                        "Anthropic rate limit exceeded after {} retries: {}",
                        max_retries,
                        error_text
                    ));
                }

                // Get retry delay from headers or use exponential backoff
                let retry_delay = Self::get_retry_delay(&response)
                    .unwrap_or_else(|| Duration::from_secs(2u64.pow(retry_count)));

                tracing::warn!(
                    "Anthropic rate limit hit, waiting {:?} before retry {}/{}",
                    retry_delay,
                    retry_count,
                    max_retries
                );

                tokio::time::sleep(retry_delay).await;
                continue;
            }

            if !status.is_success() {
                let error_text = response.text().await.unwrap_or_default();
                return Err(anyhow::anyhow!(
                    "Anthropic API error {}: {}",
                    status,
                    error_text
                ));
            }

            let response_data: AnthropicResponse = response
                .json()
                .await
                .context("Failed to parse Anthropic response")?;

            return response_data
                .content
                .first()
                .map(|c| c.text.clone())
                .context("No response from Anthropic");
        }
    }

    async fn call_groq(
        &self,
        model: &str,
        max_tokens: usize,
        temperature: f32,
        prompt: &str,
    ) -> Result<String> {
        let api_key = self
            .groq_api_key
            .as_ref()
            .context("GROQ_API_KEY not set in .env")?;

        let client = reqwest::Client::new();

        let request = OpenAIRequest {
            model: model.to_string(),
            messages: vec![OpenAIMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens,
            temperature,
        };

        // Retry up to 3 times with rate limit handling
        let max_retries = 3;
        let mut retry_count = 0;

        loop {
            let response = client
                .post("https://api.groq.com/openai/v1/chat/completions")
                .header("Authorization", format!("Bearer {}", api_key))
                .header("Content-Type", "application/json")
                .json(&request)
                .send()
                .await
                .context("Failed to send request to Groq")?;

            let status = response.status();

            // Handle rate limit (429)
            if status.as_u16() == 429 {
                retry_count += 1;
                if retry_count > max_retries {
                    let error_text = response.text().await.unwrap_or_default();
                    return Err(anyhow::anyhow!(
                        "Groq rate limit exceeded after {} retries: {}",
                        max_retries,
                        error_text
                    ));
                }

                // Get retry delay from headers or use exponential backoff
                let retry_delay = Self::get_retry_delay(&response)
                    .unwrap_or_else(|| Duration::from_secs(2u64.pow(retry_count)));

                tracing::warn!(
                    "Groq rate limit hit, waiting {:?} before retry {}/{}",
                    retry_delay,
                    retry_count,
                    max_retries
                );

                tokio::time::sleep(retry_delay).await;
                continue;
            }

            if !status.is_success() {
                let error_text = response.text().await.unwrap_or_default();
                return Err(anyhow::anyhow!(
                    "Groq API error {}: {}",
                    status,
                    error_text
                ));
            }

            let response_data: OpenAIResponse = response
                .json()
                .await
                .context("Failed to parse Groq response")?;

            return response_data
                .choices
                .first()
                .map(|c| c.message.content.clone())
                .context("No response from Groq");
        }
    }
}
