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
        while let Ok(msg) = rx.try_recv() {
            match app.update(msg) {
                UpdateResult::Continue => {}
                UpdateResult::Action(action) => {
                    spawn_action(action, tx.clone());
                }
                UpdateResult::Quit => {
                    return Ok(());
                }
            }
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
            Action::FetchAllTranscripts(video_ids) => {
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
                    .fetch_all_transcripts(video_ids, &languages, move |current, total| {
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

                let total = channels.len();
                let mut total_transcripts = 0;

                for (index, channel_config) in channels.iter().enumerate() {
                    use crate::models::state::ChannelStatus;

                    // Update status: Resolving
                    tx.send(app::Message::BatchChannelUpdate {
                        index,
                        status: ChannelStatus::Resolving,
                    })
                    .await
                    .ok();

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
                            tx.send(app::Message::BatchChannelUpdate {
                                index,
                                status: ChannelStatus::Failed {
                                    error: e.to_string(),
                                },
                            })
                            .await
                            .ok();
                            continue;
                        }
                    };

                    // Update status: Fetching videos
                    tx.send(app::Message::BatchChannelUpdate {
                        index,
                        status: ChannelStatus::FetchingVideos,
                    })
                    .await
                    .ok();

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
                            tx.send(app::Message::BatchChannelUpdate {
                                index,
                                status: ChannelStatus::Failed {
                                    error: e.to_string(),
                                },
                            })
                            .await
                            .ok();
                            continue;
                        }
                    };

                    if videos.is_empty() {
                        tracing::warn!("No videos found for channel {}", channel_config.identifier);
                        tx.send(app::Message::BatchChannelUpdate {
                            index,
                            status: ChannelStatus::Failed {
                                error: "No videos found".to_string(),
                            },
                        })
                        .await
                        .ok();
                        continue;
                    }

                    let video_ids: Vec<String> =
                        videos.iter().map(|v| v.video_id.clone()).collect();

                    // Fetch transcripts with progress
                    let languages = vec!["en".to_string()];
                    let tx_clone = tx.clone();
                    let transcripts = transcript_service
                        .fetch_all_transcripts(video_ids, &languages, move |current, total| {
                            let _ = tx_clone.try_send(app::Message::BatchChannelUpdate {
                                index,
                                status: ChannelStatus::FetchingTranscripts { current, total },
                            });
                        })
                        .await;

                    let fetched_count = transcripts.len();
                    total_transcripts += fetched_count;
                    tracing::info!(
                        "Fetched {} transcripts from {}",
                        fetched_count,
                        channel_config.identifier
                    );

                    // Update status: Completed
                    tx.send(app::Message::BatchChannelUpdate {
                        index,
                        status: ChannelStatus::Completed {
                            count: fetched_count,
                        },
                    })
                    .await
                    .ok();
                }

                // Done with batch processing
                tx.send(app::Message::BatchComplete {
                    total_transcripts,
                    total_channels: total,
                })
                .await
                .ok();
            }
        }
    });
}
