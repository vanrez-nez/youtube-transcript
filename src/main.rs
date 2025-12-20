// YouTube Transcript TUI - Main Entry Point
// Implements The Elm Architecture pattern with Ratatui

mod app;
mod commands;
mod config;
mod events;
mod export;
mod logging;
mod models;
mod services;
mod ui;
mod utils;

use anyhow::Result;
use app::{Action, App, UpdateResult};
use crossterm::{
    event::{self, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables from .env file
    dotenv::dotenv().ok();

    // Initialize logging (keep guard alive for lifetime of program)
    let _log_guard = logging::init()?;

    // Initialize terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app state and message channel
    let mut app = App::new();
    let (tx, mut rx) = mpsc::channel(100);

    // Main event loop
    let result = run_app(&mut terminal, &mut app, tx, &mut rx).await;

    // Cleanup terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

async fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    tx: mpsc::Sender<app::Message>,
    rx: &mut mpsc::Receiver<app::Message>,
) -> Result<()> {
    loop {
        // Render
        terminal.draw(|f| ui::render(app, f))?;

        // Handle keyboard events
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    let msg = events::handle_key(&app.state, key);
                    tx.send(msg).await?;
                }
            }
        }

        // Process messages
        let mut should_redraw = false;
        while let Ok(msg) = rx.try_recv() {
            // Check if this is a progress update that needs immediate redraw
            let is_progress_msg = matches!(
                msg,
                app::Message::DigestProgress { .. } | app::Message::BatchChannelUpdate { .. }
            );

            match app.update(msg) {
                UpdateResult::Continue => {}
                UpdateResult::Action(action) => {
                    spawn_action(*action, tx.clone());
                }
                UpdateResult::Quit => {
                    return Ok(());
                }
            }

            // If this was a progress message, redraw immediately to show progress
            if is_progress_msg {
                should_redraw = true;
                break; // Exit message processing loop to trigger redraw
            }
        }

        // Force immediate redraw for progress updates
        if should_redraw {
            continue;
        }
    }
}

fn spawn_action(action: Action, tx: mpsc::Sender<app::Message>) {
    tokio::spawn(async move {
        match action {
            Action::Search(query) => {
                let service = match services::youtube::YouTubeService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "YouTube API setup failed:\n\n{}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                match service.search(&query).await {
                    Ok(results) => {
                        tx.send(app::Message::SearchComplete(results)).await.ok();
                    }
                    Err(e) => {
                        tx.send(app::Message::Error(format!("Search failed: {}", e)))
                            .await
                            .ok();
                    }
                }
            }
            Action::FetchTranscripts(video_ids) => {
                let service = match services::transcript::TranscriptService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "Failed to initialize transcript service: {}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };
                let languages = vec!["en".to_string()]; // Default to English

                // Fetch transcripts with progress updates
                let tx_clone = tx.clone();
                let results = service
                    .fetch_transcripts_batch(
                        video_ids.clone(),
                        &languages,
                        move |current, total| {
                            // Send progress update
                            let _ = tx_clone.try_send(app::Message::UpdateProgress(current, total));
                        },
                    )
                    .await;

                // Handle the first successful transcript
                for (i, result) in results.into_iter().enumerate() {
                    match result {
                        Ok(transcript) => {
                            tx.send(app::Message::TranscriptFetched(transcript))
                                .await
                                .ok();
                            return; // Show first transcript
                        }
                        Err(e) => {
                            if i == video_ids.len() - 1 {
                                // All failed, send error
                                tx.send(app::Message::Error(format!(
                                    "Failed to fetch transcripts: {}",
                                    e
                                )))
                                .await
                                .ok();
                            }
                        }
                    }
                }
            }
            Action::Export(_transcript, path) => {
                // Will be implemented in Phase 5
                eprintln!(
                    "Exporting transcript to {} (not yet implemented)",
                    path.display()
                );
            }
            Action::ResolveChannel(input) => {
                let service = match services::youtube::YouTubeService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "YouTube API setup failed:\n\n{}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                match service.resolve_channel(&input).await {
                    Ok((channel_id, channel_title)) => {
                        tx.send(app::Message::ChannelResolved(channel_id, channel_title))
                            .await
                            .ok();
                    }
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "Failed to resolve channel:\n\n{}\n\nPlease check:\n\
                            - Channel handle (@username)\n\
                            - Channel URL (youtube.com/@username)\n\
                            - Channel ID (UCxxxxxx)",
                            e
                        )))
                        .await
                        .ok();
                    }
                }
            }
            Action::FetchChannelVideos {
                channel_id,
                max_results,
            } => {
                let service = match services::youtube::YouTubeService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "YouTube API setup failed:\n\n{}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                match service.fetch_channel_videos(&channel_id, max_results).await {
                    Ok(results) => {
                        tx.send(app::Message::ChannelVideosFound(results))
                            .await
                            .ok();
                    }
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "Failed to fetch channel videos: {}",
                            e
                        )))
                        .await
                        .ok();
                    }
                }
            }
            Action::FetchAllTranscripts(video_items) => {
                let service = match services::transcript::TranscriptService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "Failed to initialize transcript service: {}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                let languages = vec!["en".to_string()];
                let tx_clone = tx.clone();

                let transcripts = service
                    .fetch_all_transcripts(video_items, &languages, move |current, total| {
                        let _ = tx_clone.try_send(app::Message::UpdateProgress(current, total));
                    })
                    .await;

                tx.send(app::Message::AllTranscriptsFetched(transcripts))
                    .await
                    .ok();
            }
            Action::LoadCacheList => {
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "Failed to initialize cache: {}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                match cache_service.list_all().await {
                    Ok(entries) => {
                        tx.send(app::Message::CacheListLoaded(entries)).await.ok();
                    }
                    Err(e) => {
                        tx.send(app::Message::Error(format!("Failed to load cache: {}", e)))
                            .await
                            .ok();
                    }
                }
            }
            Action::BatchFetch(channels) => {
                let youtube_service = match services::youtube::YouTubeService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "YouTube API setup failed: {}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                let transcript_service = match services::transcript::TranscriptService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        tx.send(app::Message::Error(format!(
                            "Transcript service setup failed: {}",
                            e
                        )))
                        .await
                        .ok();
                        return;
                    }
                };

                use crate::models::state::ChannelStatus;
                use futures::stream::{self, StreamExt};

                const CHANNEL_CONCURRENCY: usize = 3;
                let total = channels.len();

                tracing::info!(
                    "Starting parallel channel processing: {} channels with concurrency {}",
                    total,
                    CHANNEL_CONCURRENCY
                );

                // Process channels in parallel
                let channel_items: Vec<_> = channels
                    .iter()
                    .enumerate()
                    .map(|(index, config)| (index, config.clone()))
                    .collect();

                let results: Vec<_> = stream::iter(channel_items)
                    .map(|(index, channel_config)| {
                        let youtube_service = youtube_service.clone();
                        let transcript_service = transcript_service.clone();
                        let tx = tx.clone();

                        async move {
                            // Update status: Resolving
                            let _ = tx
                                .send(app::Message::BatchChannelUpdate {
                                    index,
                                    status: ChannelStatus::Resolving,
                                })
                                .await;

                            // Resolve channel
                            let (channel_id, _channel_title) = match youtube_service
                                .resolve_channel(&channel_config.identifier)
                                .await
                            {
                                Ok(result) => result,
                                Err(e) => {
                                    tracing::warn!(
                                        "Failed to resolve channel {}: {}",
                                        channel_config.identifier,
                                        e
                                    );
                                    let _ = tx
                                        .send(app::Message::BatchChannelUpdate {
                                            index,
                                            status: ChannelStatus::Failed {
                                                error: e.to_string(),
                                            },
                                        })
                                        .await;
                                    return (index, 0);
                                }
                            };

                            // Update status: Fetching videos
                            let _ = tx
                                .send(app::Message::BatchChannelUpdate {
                                    index,
                                    status: ChannelStatus::FetchingVideos,
                                })
                                .await;

                            // Fetch videos
                            let videos = match youtube_service
                                .fetch_channel_videos(&channel_id, channel_config.limit)
                                .await
                            {
                                Ok(v) => v,
                                Err(e) => {
                                    tracing::warn!(
                                        "Failed to fetch videos from {}: {}",
                                        channel_config.identifier,
                                        e
                                    );
                                    let _ = tx
                                        .send(app::Message::BatchChannelUpdate {
                                            index,
                                            status: ChannelStatus::Failed {
                                                error: e.to_string(),
                                            },
                                        })
                                        .await;
                                    return (index, 0);
                                }
                            };

                            if videos.is_empty() {
                                tracing::warn!(
                                    "No videos found for channel {}",
                                    channel_config.identifier
                                );
                                let _ = tx
                                    .send(app::Message::BatchChannelUpdate {
                                        index,
                                        status: ChannelStatus::Failed {
                                            error: "No videos found".to_string(),
                                        },
                                    })
                                    .await;
                                return (index, 0);
                            }

                            let video_items: Vec<(String, Option<String>)> = videos
                                .iter()
                                .map(|v| (v.video_id.clone(), Some(v.published_date.clone())))
                                .collect();

                            // Fetch transcripts with progress
                            let languages = vec!["en".to_string()];
                            let tx_clone = tx.clone();
                            let transcripts = transcript_service
                                .fetch_all_transcripts(
                                    video_items,
                                    &languages,
                                    move |current, total| {
                                        let _ =
                                            tx_clone.try_send(app::Message::BatchChannelUpdate {
                                                index,
                                                status: ChannelStatus::FetchingTranscripts {
                                                    current,
                                                    total,
                                                },
                                            });
                                    },
                                )
                                .await;

                            let fetched_count = transcripts.len();
                            tracing::info!(
                                "Fetched {} transcripts from {}",
                                fetched_count,
                                channel_config.identifier
                            );

                            // Update status: Completed
                            let _ = tx
                                .send(app::Message::BatchChannelUpdate {
                                    index,
                                    status: ChannelStatus::Completed {
                                        count: fetched_count,
                                    },
                                })
                                .await;

                            (index, fetched_count)
                        }
                    })
                    .buffer_unordered(CHANNEL_CONCURRENCY)
                    .collect()
                    .await;

                // Calculate total transcripts from results
                let total_transcripts: usize = results.iter().map(|(_, count)| count).sum();

                // Done with batch processing
                tx.send(app::Message::BatchComplete {
                    total_transcripts,
                    total_channels: total,
                })
                .await
                .ok();
            }
            Action::LoadDigestCandidates { mode } => {
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize storage: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                let items = match mode {
                    commands::DigestMode::All => cache_service.list_pending_transcripts(),
                    commands::DigestMode::Interactive => cache_service.list_recent_transcripts(50),
                    commands::DigestMode::Force => cache_service.list_all_transcripts(),
                };

                match items {
                    Ok(list) => {
                        let _ = tx
                            .send(app::Message::DigestCandidatesLoaded { mode, items: list })
                            .await;
                    }
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to load transcripts: {}",
                                e
                            )))
                            .await;
                    }
                }
            }
            Action::StartDigest {
                mode: _,
                selected_ids,
            } => {
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize storage: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Initialize LLM service
                let llm_service = match services::llm::LLMService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize LLM service: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Load config
                let config = match crate::config::Config::load() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!("Failed to load config: {}", e)))
                            .await;
                        return;
                    }
                };

                let total = selected_ids.len();
                for (idx, video_id) in selected_ids.iter().enumerate() {
                    // Fetch transcript
                    let transcript = match cache_service.get(video_id).await {
                        Ok(Some(t)) => t,
                        Ok(None) => {
                            let _ = tx
                                .send(app::Message::Error(format!(
                                    "Transcript not found: {}",
                                    video_id
                                )))
                                .await;
                            continue;
                        }
                        Err(e) => {
                            let _ = tx
                                .send(app::Message::Error(format!(
                                    "Failed to load transcript {}: {}",
                                    video_id, e
                                )))
                                .await;
                            continue;
                        }
                    };

                    // Send progress update with current transcript info
                    let _ = tx
                        .send(app::Message::DigestProgress {
                            current: idx + 1,
                            total,
                            video_id: video_id.clone(),
                            title: transcript.title.clone(),
                        })
                        .await;

                    // Determine which provider to use
                    let default_provider = config.llm.default_provider.to_lowercase();
                    let (provider_name, provider_config) = if default_provider == "openai" {
                        ("openai", &config.llm.openai)
                    } else if default_provider == "claude" {
                        ("claude", &config.llm.claude)
                    } else if default_provider == "groq" {
                        ("groq", &config.llm.groq)
                    } else {
                        // Default to groq if unknown
                        ("groq", &config.llm.groq)
                    };

                    // Load template file
                    let template_path = format!("templates/{}", provider_config.template);
                    let template_content = match std::fs::read_to_string(&template_path) {
                        Ok(content) => content,
                        Err(e) => {
                            let _ = tx
                                .send(app::Message::Error(format!(
                                    "Failed to read template {}: {}",
                                    template_path, e
                                )))
                                .await;
                            continue;
                        }
                    };

                    // Set status to 'processing' before LLM call
                    let prompt_filename = &provider_config.template;
                    let _ = cache_service.update_digest_status(
                        video_id,
                        "processing",
                        None,
                        None,
                        Some(provider_name),
                        Some(prompt_filename),
                    );

                    // Generate digest using LLM
                    match llm_service
                        .generate_digest(
                            provider_name,
                            &provider_config.model,
                            provider_config.max_tokens,
                            provider_config.temperature,
                            &template_content,
                            &transcript.text,
                        )
                        .await
                    {
                        Ok(response) => {
                            // Success - store response with 'success' status
                            let _ = cache_service.update_digest_status(
                                video_id,
                                "success",
                                Some(&response),
                                None,
                                Some(provider_name),
                                Some(prompt_filename),
                            );

                            // Spawn entity extraction (async, non-blocking)
                            let cache_clone = cache_service.clone();
                            let response_clone = response.clone();
                            let video_id_clone = video_id.clone();

                            tokio::spawn(async move {
                                if let Err(e) = extract_entities_from_digest(
                                    cache_clone,
                                    video_id_clone,
                                    response_clone,
                                )
                                .await
                                {
                                    tracing::warn!("Entity extraction task failed: {}", e);
                                }
                            });
                        }
                        Err(e) => {
                            // Determine if this is a rate limit error
                            let error_str = e.to_string();
                            let status =
                                if error_str.contains("rate limit") || error_str.contains("429") {
                                    "rate_limited"
                                } else {
                                    "failed"
                                };

                            // Store error status
                            let _ = cache_service.update_digest_status(
                                video_id,
                                status,
                                None,
                                Some(&error_str),
                                Some(provider_name),
                                Some(prompt_filename),
                            );

                            // Increment retry count
                            let _ = cache_service.increment_retry_count(video_id);

                            // Send error to UI
                            let _ = tx
                                .send(app::Message::Error(format!(
                                    "LLM {} failed for {}: {}",
                                    provider_name, video_id, e
                                )))
                                .await;
                        }
                    };
                }

                let _ = tx.send(app::Message::DigestComplete(total)).await;
            }
            Action::GenerateDailySummary { date } => {
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize storage: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Check if summary already exists and is fresh
                match cache_service.get_daily_summary(&date) {
                    Ok(Some((summary_text, last_updated))) => {
                        // Check if there are new digests since last update
                        match cache_service.count_digests_since(&date, last_updated) {
                            Ok(0) => {
                                // Summary is fresh, return it
                                let _ = tx
                                    .send(app::Message::SummaryLoaded {
                                        date: date.clone(),
                                        summary: summary_text,
                                    })
                                    .await;
                                return;
                            }
                            _ => {
                                // New digests exist or error checking, regenerate
                            }
                        }
                    }
                    _ => {
                        // No summary exists or error, generate new one
                    }
                }

                // Get all entities for the date
                let entities = match cache_service.get_entities_for_date(&date) {
                    Ok(e) => e,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to get entities for {}: {}",
                                date, e
                            )))
                            .await;
                        return;
                    }
                };

                if entities.is_empty() {
                    let _ = tx
                        .send(app::Message::Error(format!(
                            "No entities found for {}. Run /digest first.",
                            date
                        )))
                        .await;
                    return;
                }

                // Group entities by normalized name
                use std::collections::HashMap;
                use std::collections::HashSet;

                type EntityMention = (String, String, String, String, String, String);
                let mut entity_groups: HashMap<String, Vec<EntityMention>> = HashMap::new();

                for (
                    entity_norm,
                    entity_type,
                    sentiment,
                    context,
                    title,
                    video_id,
                    channel,
                    _upload_date,
                ) in entities
                {
                    entity_groups.entry(entity_norm.clone()).or_default().push((
                        entity_type,
                        sentiment,
                        context,
                        title,
                        video_id,
                        channel,
                    ));
                }

                // Build a markdown summary document
                let mut summary_lines = vec![
                    format!("# Daily Summary: {}", date),
                    String::new(),
                    format!("## Top Entities ({} total)", entity_groups.len()),
                    String::new(),
                ];

                // Sort entities by mention count (descending)
                let mut sorted_entities: Vec<_> = entity_groups.iter().collect();
                sorted_entities.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

                for (entity, mentions) in sorted_entities.iter().take(20) {
                    summary_lines.push(format!("### {} ({} mentions)", entity, mentions.len()));
                    summary_lines.push(String::new());

                    // Show sentiment breakdown
                    let mut sentiment_counts: HashMap<&str, usize> = HashMap::new();
                    for (_, sentiment, _, _, _, _) in mentions.iter() {
                        *sentiment_counts.entry(sentiment.as_str()).or_insert(0) += 1;
                    }

                    let sentiment_str: Vec<String> = sentiment_counts
                        .iter()
                        .map(|(s, c)| format!("{}: {}", s, c))
                        .collect();

                    summary_lines.push(format!("**Sentiment:** {}", sentiment_str.join(", ")));
                    summary_lines.push(String::new());

                    // Show videos where this entity appeared with YouTube links
                    summary_lines.push("**Videos:**".to_string());

                    // Deduplicate by video_id (in case entity appears multiple times in same video)
                    let mut seen_videos = HashSet::new();
                    for (_, _, _context, title, video_id, channel) in mentions.iter() {
                        if seen_videos.insert(video_id.clone()) {
                            summary_lines.push(format!(
                                "- [{}](https://youtube.com/watch?v={}) - {}",
                                title, video_id, channel
                            ));
                        }
                    }
                    summary_lines.push(String::new());
                }

                let summary_text = summary_lines.join("\n");

                // Store the summary in cache
                let _ = cache_service.store_daily_summary(
                    &date,
                    &summary_text,
                    entity_groups.len(),
                    0, // We'd need to count distinct digests
                    0, // We'd need to count distinct videos
                );

                let _ = tx
                    .send(app::Message::SummaryLoaded {
                        date: date.clone(),
                        summary: summary_text,
                    })
                    .await;
            }
            Action::GenerateHtmlReport { mode } => {
                // Initialize services
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize storage: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                let html_generator = match services::html::HtmlGenerator::new() {
                    Ok(g) => g,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize HTML generator: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Create reports directory
                if let Err(e) = std::fs::create_dir_all("./reports") {
                    let _ = tx
                        .send(app::Message::Error(format!(
                            "Failed to create reports directory: {}",
                            e
                        )))
                        .await;
                    return;
                }

                match mode {
                    crate::commands::GenerateMode::Daily { date } => {
                        // Determine date (use today if None)
                        let date_str = date
                            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());

                        // Get entities for the date
                        let entities = match cache_service.get_entities_for_date(&date_str) {
                            Ok(e) => e,
                            Err(e) => {
                                let _ = tx
                                    .send(app::Message::Error(format!(
                                        "Failed to get entities for {}: {}",
                                        date_str, e
                                    )))
                                    .await;
                                return;
                            }
                        };

                        if entities.is_empty() {
                            let _ = tx
                                .send(app::Message::Error(format!(
                                    "No data found for {}. Run /digest first.",
                                    date_str
                                )))
                                .await;
                            return;
                        }

                        // Get digests for the date
                        let digests = match cache_service.get_digests_for_date(&date_str) {
                            Ok(d) => d,
                            Err(e) => {
                                let _ = tx
                                    .send(app::Message::Error(format!(
                                        "Failed to get digests for {}: {}",
                                        date_str, e
                                    )))
                                    .await;
                                return;
                            }
                        };

                        // Generate HTML
                        let html = match html_generator
                            .generate_daily_report(&date_str, entities, digests)
                        {
                            Ok(h) => h,
                            Err(e) => {
                                let _ = tx
                                    .send(app::Message::Error(format!(
                                        "Failed to generate HTML: {}",
                                        e
                                    )))
                                    .await;
                                return;
                            }
                        };

                        // Write to file
                        let filename = format!("./reports/daily-{}.html", date_str);
                        if let Err(e) = std::fs::write(&filename, html) {
                            let _ = tx
                                .send(app::Message::Error(format!(
                                    "Failed to write HTML file: {}",
                                    e
                                )))
                                .await;
                            return;
                        }

                        let _ = tx
                            .send(app::Message::ReportComplete {
                                mode: "daily".to_string(),
                                count: 1,
                                path: filename,
                            })
                            .await;
                    }
                    crate::commands::GenerateMode::All => {
                        // Get all dates with digests
                        let dates = match cache_service.get_all_dates_with_digests() {
                            Ok(d) => d,
                            Err(e) => {
                                let _ = tx
                                    .send(app::Message::Error(format!(
                                        "Failed to get dates with digests: {}",
                                        e
                                    )))
                                    .await;
                                return;
                            }
                        };

                        if dates.is_empty() {
                            let _ = tx
                                .send(app::Message::Error(
                                    "No digests found. Run /digest first.".to_string(),
                                ))
                                .await;
                            return;
                        }

                        let mut generated_count = 0;
                        for date_str in dates {
                            // Get entities for the date
                            let entities = match cache_service.get_entities_for_date(&date_str) {
                                Ok(e) => e,
                                Err(e) => {
                                    tracing::warn!(
                                        "Failed to get entities for {}: {}",
                                        date_str,
                                        e
                                    );
                                    continue;
                                }
                            };

                            if entities.is_empty() {
                                tracing::warn!("No entities found for {}, skipping", date_str);
                                continue;
                            }

                            // Get digests for the date
                            let digests = match cache_service.get_digests_for_date(&date_str) {
                                Ok(d) => d,
                                Err(e) => {
                                    tracing::warn!("Failed to get digests for {}: {}", date_str, e);
                                    continue;
                                }
                            };

                            // Generate HTML
                            let html = match html_generator
                                .generate_daily_report(&date_str, entities, digests)
                            {
                                Ok(h) => h,
                                Err(e) => {
                                    tracing::warn!(
                                        "Failed to generate HTML for {}: {}",
                                        date_str,
                                        e
                                    );
                                    continue;
                                }
                            };

                            // Write to file
                            let filename = format!("./reports/daily-{}.html", date_str);
                            if let Err(e) = std::fs::write(&filename, html) {
                                tracing::warn!("Failed to write HTML file for {}: {}", date_str, e);
                                continue;
                            }

                            generated_count += 1;
                        }

                        let _ = tx
                            .send(app::Message::ReportComplete {
                                mode: "all".to_string(),
                                count: generated_count,
                                path: "./reports/".to_string(),
                            })
                            .await;
                    }
                }
            }

            Action::MigrateDates => {
                // Initialize services
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize storage: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                let youtube_service = match services::youtube::YouTubeService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize YouTube service: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Get videos with old date format
                let videos_to_migrate = match cache_service.get_videos_with_old_date_format() {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to query videos for migration: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                if videos_to_migrate.is_empty() {
                    let _ = tx
                        .send(app::Message::MigrationComplete { updated_count: 0 })
                        .await;
                    return;
                }

                tracing::info!(
                    "Found {} videos with old date format, fetching updated timestamps...",
                    videos_to_migrate.len()
                );

                // Extract video IDs
                let video_ids: Vec<String> = videos_to_migrate
                    .iter()
                    .map(|(id, _)| id.clone())
                    .collect();

                // Fetch published dates from YouTube API
                let published_dates = match youtube_service.fetch_published_dates(&video_ids).await
                {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to fetch published dates from YouTube: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Update database with new dates
                let mut updated_count = 0;
                for (video_id, old_date) in videos_to_migrate {
                    if let Some(new_date) = published_dates.get(&video_id) {
                        match cache_service.update_upload_date(&video_id, new_date) {
                            Ok(_) => {
                                updated_count += 1;
                                tracing::info!(
                                    "Updated {} from {:?} to {}",
                                    video_id,
                                    old_date,
                                    new_date
                                );
                            }
                            Err(e) => {
                                tracing::warn!(
                                    "Failed to update {} in database: {}",
                                    video_id,
                                    e
                                );
                            }
                        }
                    } else {
                        tracing::warn!(
                            "YouTube API did not return published date for {}",
                            video_id
                        );
                    }
                }

                let _ = tx
                    .send(app::Message::MigrationComplete { updated_count })
                    .await;
            }

            Action::ExportDigests { mode } => {
                // Initialize cache service
                let cache_service = match services::cache::CacheService::new() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to initialize storage: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                // Get all digests with metadata
                let all_digests = match cache_service.get_all_digests_with_metadata() {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = tx
                            .send(app::Message::Error(format!(
                                "Failed to load digests: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                };

                if all_digests.is_empty() {
                    let _ = tx
                        .send(app::Message::Error(
                            "No digests found. Run /digest first.".to_string(),
                        ))
                        .await;
                    return;
                }

                // Filter digests based on mode
                use chrono::{Datelike, NaiveDate};
                let filtered_digests: Vec<_> = match &mode {
                    crate::commands::ExportMode::Daily { date } => {
                        let target_date = if let Some(d) = date {
                            d.clone()
                        } else {
                            chrono::Local::now().format("%Y-%m-%d").to_string()
                        };

                        all_digests
                            .into_iter()
                            .filter(|(_, _, _, upload_date, _)| {
                                if let Some(ud) = upload_date {
                                    ud.starts_with(&target_date)
                                } else {
                                    false
                                }
                            })
                            .collect()
                    }
                    crate::commands::ExportMode::Weekly { date } => {
                        // Get week containing the date (or current week)
                        let target_date = if let Some(d) = date {
                            NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap_or_else(|_| {
                                chrono::Local::now().naive_local().date()
                            })
                        } else {
                            chrono::Local::now().naive_local().date()
                        };

                        // Get Monday of the week
                        let week_start = target_date
                            - chrono::Duration::days(target_date.weekday().num_days_from_monday() as i64);
                        let week_end = week_start + chrono::Duration::days(6);

                        all_digests
                            .into_iter()
                            .filter(|(_, _, _, upload_date, _)| {
                                if let Some(ud) = upload_date {
                                    if let Ok(date) =
                                        NaiveDate::parse_from_str(&ud[..10], "%Y-%m-%d")
                                    {
                                        date >= week_start && date <= week_end
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                }
                            })
                            .collect()
                    }
                    crate::commands::ExportMode::Monthly { date } => {
                        // Get month containing the date (or current month)
                        let target_month = if let Some(d) = date {
                            d[..7].to_string() // YYYY-MM
                        } else {
                            chrono::Local::now().format("%Y-%m").to_string()
                        };

                        all_digests
                            .into_iter()
                            .filter(|(_, _, _, upload_date, _)| {
                                if let Some(ud) = upload_date {
                                    ud.starts_with(&target_month)
                                } else {
                                    false
                                }
                            })
                            .collect()
                    }
                    crate::commands::ExportMode::All => all_digests,
                };

                if filtered_digests.is_empty() {
                    let _ = tx
                        .send(app::Message::Error("No digests found for selected period.".to_string()))
                        .await;
                    return;
                }

                // Group digests by date
                use std::collections::BTreeMap;
                let mut digests_by_date: BTreeMap<String, Vec<_>> = BTreeMap::new();

                for (video_id, title, channel, upload_date, response) in filtered_digests {
                    let date_key = if let Some(ud) = upload_date {
                        ud[..10].to_string() // Extract YYYY-MM-DD
                    } else {
                        "Unknown".to_string()
                    };

                    digests_by_date
                        .entry(date_key)
                        .or_default()
                        .push((video_id, title, channel, response));
                }

                // Generate markdown
                let mut markdown = String::new();

                // Add title based on mode
                match &mode {
                    crate::commands::ExportMode::Daily { date } => {
                        let default_date = chrono::Local::now().format("%Y-%m-%d").to_string();
                        let date_str = date.as_deref().unwrap_or(&default_date);
                        markdown.push_str(&format!("# Digests for {}\n\n", date_str));
                    }
                    crate::commands::ExportMode::Weekly { date } => {
                        let date_str = date.as_deref().unwrap_or("this week");
                        markdown.push_str(&format!("# Digests for week of {}\n\n", date_str));
                    }
                    crate::commands::ExportMode::Monthly { date } => {
                        let month_str = if let Some(d) = date {
                            &d[..7]
                        } else {
                            &chrono::Local::now().format("%Y-%m").to_string()
                        };
                        markdown.push_str(&format!("# Digests for {}\n\n", month_str));
                    }
                    crate::commands::ExportMode::All => {
                        markdown.push_str("# All Digests\n\n");
                    }
                }

                markdown.push_str(&format!(
                    "Generated: {}\n\n",
                    chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
                ));
                markdown.push_str("---\n\n");

                // Add digests grouped by date
                for (date, digests) in digests_by_date.iter().rev() {
                    markdown.push_str(&format!("## {}\n\n", date));

                    for (video_id, title, channel, response) in digests {
                        markdown.push_str(&format!("### {}\n\n", title));
                        markdown.push_str(&format!("**Channel:** {}\n\n", channel));
                        markdown
                            .push_str(&format!("**Video:** https://youtube.com/watch?v={}\n\n", video_id));
                        markdown.push_str(&format!("{}\n\n", response));
                        markdown.push_str("---\n\n");
                    }
                }

                // Create exports directory
                if let Err(e) = std::fs::create_dir_all("./exports") {
                    let _ = tx
                        .send(app::Message::Error(format!(
                            "Failed to create exports directory: {}",
                            e
                        )))
                        .await;
                    return;
                }

                // Generate filename based on mode
                let filename = match &mode {
                    crate::commands::ExportMode::Daily { date } => {
                        let default_date = chrono::Local::now().format("%Y-%m-%d").to_string();
                        let date_str = date.as_deref().unwrap_or(&default_date);
                        format!("./exports/digests-{}.md", date_str)
                    }
                    crate::commands::ExportMode::Weekly { date } => {
                        let default_date = chrono::Local::now().format("%Y-%m-%d").to_string();
                        let date_str = date.as_deref().unwrap_or(&default_date);
                        format!("./exports/digests-week-{}.md", date_str)
                    }
                    crate::commands::ExportMode::Monthly { date } => {
                        let month_str = if let Some(d) = date {
                            &d[..7]
                        } else {
                            &chrono::Local::now().format("%Y-%m").to_string()
                        };
                        format!("./exports/digests-{}.md", month_str)
                    }
                    crate::commands::ExportMode::All => {
                        format!(
                            "./exports/digests-all-{}.md",
                            chrono::Local::now().format("%Y%m%d-%H%M%S")
                        )
                    }
                };

                // Write to file
                if let Err(e) = std::fs::write(&filename, markdown) {
                    let _ = tx
                        .send(app::Message::Error(format!(
                            "Failed to write export file: {}",
                            e
                        )))
                        .await;
                    return;
                }

                let _ = tx
                    .send(app::Message::ExportComplete { filename })
                    .await;
            }
        }
    });
}

async fn extract_entities_from_digest(
    cache: services::cache::CacheService,
    video_id: String,
    digest_response: String,
) -> Result<(), anyhow::Error> {
    // Load extraction template
    let template = std::fs::read_to_string("templates/extract_entities.md")?;

    // Get digest_id from database
    let digest_id = cache.get_digest_id(&video_id)?;

    // Call LLM with low temperature for structured output
    let llm = services::llm::LLMService::new()?;
    let config = crate::config::Config::load()?;

    // Get default provider config
    let default_provider = &config.llm.default_provider;
    let provider_config = match default_provider.as_str() {
        "openai" => &config.llm.openai,
        "claude" => &config.llm.claude,
        "groq" => &config.llm.groq,
        _ => &config.llm.groq, // Default to groq
    };

    let json_response = llm
        .generate_digest(
            default_provider,
            &provider_config.model,
            provider_config.max_tokens,
            0.1, // Low temp for structured JSON
            &template,
            &digest_response,
        )
        .await;

    match json_response {
        Ok(json) => {
            // Clean up JSON response - remove markdown code blocks if present
            let cleaned_json = json
                .trim()
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();

            cache.insert_entities(digest_id, &video_id, cleaned_json)?;
            tracing::info!("Extracted entities for video {}", video_id);
        }
        Err(e) => {
            tracing::warn!("Entity extraction failed for {}: {}", video_id, e);
            cache.mark_extraction_failed(digest_id, &e.to_string())?;
        }
    }

    Ok(())
}
