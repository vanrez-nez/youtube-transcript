// Transcript fetching service
// Refactored from original main.rs

use crate::models::transcript::EnhancedTranscript;
use crate::services::cache::CacheService;
use crate::utils::text::strip_emoticons;
use anyhow::{Context, Result};
use futures::stream::{self, StreamExt};
use std::sync::Arc;
use tracing::{debug, info, warn};
use yt_transcript_rs::YouTubeTranscriptApi;

#[derive(Clone)]
pub struct TranscriptService {
    api: YouTubeTranscriptApi,
    cache: Option<CacheService>,
}

impl TranscriptService {
    pub fn new() -> Result<Self> {
        let api = YouTubeTranscriptApi::new(None, None, None)?;
        let cache = CacheService::new().ok();

        if cache.is_none() {
            eprintln!("Warning: Cache disabled - unable to initialize database");
        }

        Ok(Self { api, cache })
    }

    pub async fn fetch_transcript(
        &self,
        video_id: &str,
        languages: &[String],
        upload_date: Option<String>,
    ) -> Result<EnhancedTranscript> {
        // Try cache first
        if let Some(cache) = &self.cache {
            if let Ok(Some(cached)) = cache.get(video_id).await {
                debug!("Cache hit for video: {}", video_id);
                return Ok(cached);
            }
        }

        info!(
            "Cache miss - fetching transcript for video: {} (languages: {:?})",
            video_id, languages
        );

        // Cache miss - fetch from API
        info!("Making request to fetch video details for: {}", video_id);
        let (title, channel) = match self.api.fetch_video_details(video_id).await {
            Ok(details) => {
                debug!(
                    "Video details fetched: {} by {}",
                    details.title, details.author
                );
                (
                    strip_emoticons(&details.title),
                    strip_emoticons(&details.author),
                )
            }
            Err(e) => {
                debug!("Failed to fetch video details: {}", e);
                (format!("Video {}", video_id), "Unknown".to_string())
            }
        };

        // Fetch transcript
        info!(
            "Making request to fetch transcript for: {} (languages: {:?})",
            video_id, languages
        );
        let lang_refs: Vec<&str> = languages.iter().map(|s| s.as_str()).collect();
        let transcript = self
            .api
            .fetch_transcript(video_id, &lang_refs, false)
            .await
            .context(format!("Failed to fetch transcript for {}", video_id))?;

        let text = transcript.text();
        info!(
            "Successfully fetched transcript for: {} ({} characters)",
            video_id,
            text.len()
        );

        let enhanced =
            EnhancedTranscript::new(video_id.to_string(), title, channel, text, upload_date);

        // Store in cache (fire-and-forget - don't block on errors)
        if let Some(cache) = &self.cache {
            let cache_clone = cache.clone();
            let transcript_clone = enhanced.clone();
            tokio::spawn(async move {
                let _ = cache_clone.set(&transcript_clone).await;
            });
        }

        Ok(enhanced)
    }

    /// Fetch transcripts for multiple videos with progress callback
    pub async fn fetch_transcripts_batch<F>(
        &self,
        video_ids: Vec<String>,
        languages: &[String],
        mut on_progress: F,
    ) -> Vec<Result<EnhancedTranscript>>
    where
        F: FnMut(usize, usize),
    {
        let total = video_ids.len();
        let mut results = Vec::new();

        for (i, video_id) in video_ids.into_iter().enumerate() {
            let result = self.fetch_transcript(&video_id, languages, None).await;
            results.push(result);
            on_progress(i + 1, total);
        }

        results
    }

    /// Fetch all transcripts and return only successful ones
    /// Unlike fetch_transcripts_batch, this continues on errors and returns Vec<EnhancedTranscript>
    pub async fn fetch_all_transcripts<F>(
        &self,
        video_items: Vec<(String, Option<String>)>,
        languages: &[String],
        mut on_progress: F,
    ) -> Vec<EnhancedTranscript>
    where
        F: FnMut(usize, usize),
    {
        const CONCURRENCY_LIMIT: usize = 10;
        let total = video_items.len();
        let languages = languages.to_vec();

        info!(
            "Starting parallel batch transcript fetch: {} videos with concurrency limit {}",
            total, CONCURRENCY_LIMIT
        );

        // Create Arc references for shared state
        let cache = self.cache.clone();
        let completed = Arc::new(tokio::sync::Mutex::new(0_usize));

        // Process videos in parallel with bounded concurrency
        let results: Vec<_> = stream::iter(video_items)
            .map(|(video_id, upload_date)| {
                let languages = languages.clone();
                let cache = cache.clone();
                let completed = Arc::clone(&completed);

                async move {
                    debug!("Fetching transcript for video: {}", video_id);

                    // Create a new API instance for this request (yt-transcript-rs is not Send)
                    let api = match YouTubeTranscriptApi::new(None, None, None) {
                        Ok(api) => api,
                        Err(e) => {
                            warn!("Failed to create API instance for {}: {}", video_id, e);
                            return (None, video_id.clone());
                        }
                    };

                    // Try cache first
                    if let Some(cache) = &cache {
                        if let Ok(Some(cached)) = cache.get(&video_id).await {
                            debug!("Cache hit for video: {}", video_id);
                            let mut count = completed.lock().await;
                            *count += 1;
                            return (Some(Ok(cached)), video_id);
                        }
                    }

                    // Fetch video details
                    let (title, channel) = match api.fetch_video_details(&video_id).await {
                        Ok(details) => (
                            strip_emoticons(&details.title),
                            strip_emoticons(&details.author),
                        ),
                        Err(e) => {
                            debug!("Failed to fetch video details for {}: {}", video_id, e);
                            (format!("Video {}", video_id), "Unknown".to_string())
                        }
                    };

                    // Fetch transcript
                    let lang_refs: Vec<&str> = languages.iter().map(|s| s.as_str()).collect();
                    let result = match api.fetch_transcript(&video_id, &lang_refs, false).await {
                        Ok(transcript) => {
                            let text = transcript.text();
                            let enhanced = EnhancedTranscript::new(
                                video_id.clone(),
                                title,
                                channel,
                                text,
                                upload_date,
                            );

                            // Store in cache (fire-and-forget)
                            if let Some(cache) = &cache {
                                let cache_clone = cache.clone();
                                let transcript_clone = enhanced.clone();
                                tokio::spawn(async move {
                                    let _ = cache_clone.set(&transcript_clone).await;
                                });
                            }

                            Ok(enhanced)
                        }
                        Err(e) => {
                            Err(e).context(format!("Failed to fetch transcript for {}", video_id))
                        }
                    };

                    let mut count = completed.lock().await;
                    *count += 1;
                    (Some(result), video_id)
                }
            })
            .buffer_unordered(CONCURRENCY_LIMIT)
            .collect()
            .await;

        // Process results and call progress callback
        let mut transcripts = Vec::new();
        let mut failed_count = 0;

        for (i, (result, video_id)) in results.into_iter().enumerate() {
            if let Some(result) = result {
                match result {
                    Ok(transcript) => {
                        debug!(
                            "Successfully fetched transcript for video {}/{}: {}",
                            i + 1,
                            total,
                            video_id
                        );
                        transcripts.push(transcript);
                    }
                    Err(e) => {
                        failed_count += 1;
                        warn!(
                            "Failed to fetch transcript for video {}/{} ({}): {}",
                            i + 1,
                            total,
                            video_id,
                            e
                        );
                    }
                }
            }
            on_progress(i + 1, total);
        }

        info!(
            "Parallel batch transcript fetch complete: {} succeeded, {} failed out of {} total",
            transcripts.len(),
            failed_count,
            total
        );

        transcripts
    }
}
