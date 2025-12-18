// App state machine and update logic
// Implements The Elm Architecture (TEA) pattern

use crate::models::{search::SearchResult, state::AppState, transcript::EnhancedTranscript};
use crossterm::event::KeyEvent;
use std::path::PathBuf;

#[derive(Debug, Clone)]
#[allow(dead_code)] // Some variants planned for future phases
pub enum Message {
    // Input events
    KeyPress(KeyEvent),

    // Command bar
    UpdateCommandInput(String),
    SubmitCommand,
    ExecuteSearchCommand(String),
    ExecuteChannelCommand {
        identifier: String,
        limit: usize,
    },
    ShowHelp,
    ShowCachedList,
    ExecuteBatchCommand,
    BatchChannelUpdate {
        index: usize,
        status: crate::models::state::ChannelStatus,
    },
    BatchComplete {
        total_transcripts: usize,
        total_channels: usize,
    },

    // Main menu
    // SelectMainMenuOption(usize), // DEPRECATED - replaced by command bar

    // Search flow
    UpdateSearchQuery(String),
    SubmitSearch,
    SearchComplete(Vec<SearchResult>),
    ToggleVideoSelection(usize),
    FetchSelectedTranscripts,

    // Channel workflow
    UpdateChannelInput(String),
    SubmitChannelInput,
    ChannelResolved(String, String), // (channel_id, title)
    SelectVideoLimit(usize),
    SubmitVideoLimit,
    ChannelVideosFound(Vec<SearchResult>),

    // Transcript viewing
    TranscriptFetched(EnhancedTranscript),
    ScrollTranscript(isize),
    SearchInTranscript(String),
    ClearTranscriptSearch,
    UpdateProgress(usize, usize), // (current, total)

    // Multi-transcript
    AllTranscriptsFetched(Vec<EnhancedTranscript>),
    NextTranscript,
    PreviousTranscript,

    // Cache list
    CacheListLoaded(Vec<(String, String, String)>), // (video_id, channel, title)

    // Export
    InitiateExport,
    ConfirmExport(PathBuf),
    ExportComplete,

    // Navigation
    NavigateUp,
    NavigateDown,
    CacheListNavigateUp,
    CacheListNavigateDown,
    GoBack,
    Quit,

    // Error handling
    Error(String),
}

#[derive(Debug)]
pub enum UpdateResult {
    Continue,
    Action(Action),
    Quit,
}

#[derive(Debug)]
#[allow(dead_code)] // Export action planned for future phase
pub enum Action {
    Search(String),
    FetchTranscripts(Vec<String>),
    ResolveChannel(String),
    FetchChannelVideos {
        channel_id: String,
        max_results: usize,
    },
    FetchAllTranscripts(Vec<String>),
    Export(EnhancedTranscript, PathBuf),
    LoadCacheList,
    BatchFetch(Vec<crate::config::ChannelConfig>),
}

pub struct App {
    pub state: AppState,
    pub search_query: String,
    pub channel_video_limit: Option<usize>, // Store limit for channel browsing
}

impl App {
    pub fn new() -> Self {
        Self {
            state: AppState::CommandBar {
                input: String::new(),
                error_message: None,
            },
            search_query: String::new(),
            channel_video_limit: None,
        }
    }

    pub fn update(&mut self, msg: Message) -> UpdateResult {
        match msg {
            Message::Quit => UpdateResult::Quit,

            Message::KeyPress(key) => {
                use crossterm::event::KeyCode;

                match &mut self.state {
                    // Handle character input for command bar
                    AppState::CommandBar {
                        input,
                        error_message,
                    } => {
                        match key.code {
                            KeyCode::Char(c) => {
                                input.push(c);
                                *error_message = None; // Clear error on typing
                            }
                            KeyCode::Backspace => {
                                input.pop();
                                *error_message = None;
                            }
                            _ => {}
                        }
                    }
                    // Handle character input for search
                    AppState::SearchInput => match key.code {
                        KeyCode::Char(c) => {
                            self.search_query.push(c);
                        }
                        KeyCode::Backspace => {
                            self.search_query.pop();
                        }
                        _ => {}
                    },
                    // Handle character input for channel
                    AppState::ChannelInput { input } => match key.code {
                        KeyCode::Char(c) => {
                            input.push(c);
                        }
                        KeyCode::Backspace => {
                            input.pop();
                        }
                        _ => {}
                    },
                    // DEPRECATED: MainMenu replaced by CommandBar
                    // // Handle main menu navigation
                    // AppState::MainMenu { selected_index } => {
                    //     match key.code {
                    //         KeyCode::Up | KeyCode::Char('k') => {
                    //             if *selected_index > 0 {
                    //                 *selected_index -= 1;
                    //             }
                    //         }
                    //         KeyCode::Down | KeyCode::Char('j') => {
                    //             if *selected_index < 1 {
                    //                 *selected_index += 1;
                    //             }
                    //         }
                    //         KeyCode::Enter => {
                    //             let selected = *selected_index;
                    //             return self.update(Message::SelectMainMenuOption(selected));
                    //         }
                    //         _ => {}
                    //     }
                    // }
                    // Handle video limit selection navigation
                    AppState::VideoLimitSelection { selected_index, .. } => match key.code {
                        KeyCode::Up | KeyCode::Char('k') => {
                            if *selected_index > 0 {
                                *selected_index -= 1;
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j') => {
                            if *selected_index < 3 {
                                *selected_index += 1;
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
                UpdateResult::Continue
            }

            Message::UpdateSearchQuery(query) => {
                self.search_query = query;
                UpdateResult::Continue
            }

            Message::SubmitCommand => {
                if let AppState::CommandBar {
                    input,
                    error_message,
                } = &mut self.state
                {
                    let input_clone = input.clone();

                    match crate::commands::CommandParser::parse(&input_clone) {
                        Ok(cmd) => {
                            // Clear input on successful parse
                            *input = String::new();
                            *error_message = None;

                            use crate::commands::Command;
                            match cmd {
                                Command::Search { query } => {
                                    return self.update(Message::ExecuteSearchCommand(query));
                                }
                                Command::Channel { identifier, limit } => {
                                    return self.update(Message::ExecuteChannelCommand {
                                        identifier,
                                        limit,
                                    });
                                }
                                Command::List => {
                                    return self.update(Message::ShowCachedList);
                                }
                                Command::Help => {
                                    return self.update(Message::ShowHelp);
                                }
                                Command::Batch => {
                                    return self.update(Message::ExecuteBatchCommand);
                                }
                            }
                        }
                        Err(e) => {
                            *error_message = Some(e.to_string());
                        }
                    }
                }
                UpdateResult::Continue
            }

            Message::ExecuteSearchCommand(query) => {
                self.state = AppState::Loading {
                    message: "Searching YouTube...".to_string(),
                    progress: None,
                };
                UpdateResult::Action(Action::Search(query))
            }

            Message::ExecuteChannelCommand { identifier, limit } => {
                // Store the limit for use after channel resolution
                self.channel_video_limit = Some(limit);

                self.state = AppState::Loading {
                    message: "Resolving channel...".to_string(),
                    progress: None,
                };
                UpdateResult::Action(Action::ResolveChannel(identifier))
            }

            Message::ShowHelp => {
                self.state = AppState::Help;
                UpdateResult::Continue
            }

            Message::ShowCachedList => {
                self.state = AppState::Loading {
                    message: "Loading cached transcripts...".to_string(),
                    progress: None,
                };
                UpdateResult::Action(Action::LoadCacheList)
            }

            Message::ExecuteBatchCommand => {
                // Load config and start batch processing
                match crate::config::Config::load() {
                    Ok(config) => {
                        use crate::models::state::{ChannelProgress, ChannelStatus};

                        // Initialize all channels as pending
                        let channels: Vec<ChannelProgress> = config
                            .channels
                            .iter()
                            .map(|ch| ChannelProgress {
                                identifier: ch.identifier.clone(),
                                status: ChannelStatus::Pending,
                            })
                            .collect();

                        self.state = AppState::BatchProcessing { channels };
                        UpdateResult::Action(Action::BatchFetch(config.channels))
                    }
                    Err(e) => {
                        self.state = AppState::CommandBar {
                            input: String::new(),
                            error_message: Some(format!("Failed to load config: {}", e)),
                        };
                        UpdateResult::Continue
                    }
                }
            }

            Message::BatchChannelUpdate { index, status } => {
                if let AppState::BatchProcessing { channels } = &mut self.state {
                    if let Some(channel) = channels.get_mut(index) {
                        channel.status = status;
                    }
                }
                UpdateResult::Continue
            }

            Message::BatchComplete {
                total_transcripts,
                total_channels: _,
            } => {
                // Get the current channels state and transition to completed view
                if let AppState::BatchProcessing { channels } = &self.state {
                    self.state = AppState::BatchCompleted {
                        channels: channels.clone(),
                        total_transcripts,
                    };
                } else {
                    // Fallback if we're not in BatchProcessing state
                    self.state = AppState::CommandBar {
                        input: String::new(),
                        error_message: Some(format!(
                            "✓ Batch complete: {} transcript(s) cached. Use /list to view.",
                            total_transcripts
                        )),
                    };
                }
                UpdateResult::Continue
            }

            Message::CacheListLoaded(items) => {
                let mut table_state = ratatui::widgets::TableState::default();
                if !items.is_empty() {
                    table_state.select(Some(0));
                }
                self.state = AppState::ListCache { items, table_state };
                UpdateResult::Continue
            }

            Message::SubmitSearch => {
                if !self.search_query.is_empty() {
                    self.state = AppState::Loading {
                        message: "Searching YouTube...".to_string(),
                        progress: None,
                    };
                    UpdateResult::Action(Action::Search(self.search_query.clone()))
                } else {
                    UpdateResult::Continue
                }
            }

            Message::SearchComplete(results) => {
                if results.is_empty() {
                    self.state = AppState::Error {
                        message: "No results found. Try a different search query.".to_string(),
                        previous_state: Box::new(AppState::SearchInput),
                    };
                } else {
                    let mut list_state = ratatui::widgets::ListState::default();
                    list_state.select(Some(0)); // Select first item by default

                    self.state = AppState::SearchResults {
                        results,
                        selected_indices: std::collections::HashSet::new(),
                        list_state,
                    };
                }
                UpdateResult::Continue
            }

            Message::GoBack => {
                // Navigate back to command bar from all states
                // Clear any temporary state
                self.channel_video_limit = None;

                match &self.state {
                    AppState::SearchInput
                    | AppState::SearchResults { .. }
                    | AppState::TranscriptView { .. }
                    | AppState::MultiTranscriptView { .. }
                    | AppState::Help
                    | AppState::ListCache { .. }
                    | AppState::Error { .. } => {
                        self.state = AppState::CommandBar {
                            input: String::new(),
                            error_message: None,
                        };
                    }
                    AppState::BatchCompleted {
                        total_transcripts, ..
                    } => {
                        self.state = AppState::CommandBar {
                            input: String::new(),
                            error_message: Some(format!(
                                "✓ Batch complete: {} transcript(s) cached. Use /list to view.",
                                total_transcripts
                            )),
                        };
                    }
                    AppState::ChannelInput { .. } => {
                        self.state = AppState::CommandBar {
                            input: String::new(),
                            error_message: None,
                        };
                    }
                    AppState::VideoLimitSelection { .. } => {
                        self.state = AppState::ChannelInput {
                            input: String::new(),
                        };
                    }
                    _ => {
                        self.state = AppState::CommandBar {
                            input: String::new(),
                            error_message: None,
                        };
                    }
                }
                UpdateResult::Continue
            }

            Message::NavigateUp => {
                if let AppState::SearchResults { list_state, .. } = &mut self.state {
                    let current = list_state.selected().unwrap_or(0);
                    if current > 0 {
                        list_state.select(Some(current - 1));
                    }
                }
                UpdateResult::Continue
            }

            Message::NavigateDown => {
                if let AppState::SearchResults {
                    results,
                    list_state,
                    ..
                } = &mut self.state
                {
                    let current = list_state.selected().unwrap_or(0);
                    if current + 1 < results.len() {
                        list_state.select(Some(current + 1));
                    }
                }
                UpdateResult::Continue
            }

            Message::CacheListNavigateUp => {
                if let AppState::ListCache {
                    items: _,
                    table_state,
                } = &mut self.state
                {
                    let current = table_state.selected().unwrap_or(0);
                    if current > 0 {
                        table_state.select(Some(current - 1));
                    }
                }
                UpdateResult::Continue
            }

            Message::CacheListNavigateDown => {
                if let AppState::ListCache { items, table_state } = &mut self.state {
                    let current = table_state.selected().unwrap_or(0);
                    if current + 1 < items.len() {
                        table_state.select(Some(current + 1));
                    }
                }
                UpdateResult::Continue
            }

            Message::ToggleVideoSelection(index) => {
                if let AppState::SearchResults {
                    selected_indices,
                    list_state,
                    ..
                } = &mut self.state
                {
                    // Use the current selection from list_state if index is 0 (placeholder)
                    let idx = if index == 0 {
                        list_state.selected().unwrap_or(0)
                    } else {
                        index
                    };

                    if selected_indices.contains(&idx) {
                        selected_indices.remove(&idx);
                    } else {
                        selected_indices.insert(idx);
                    }
                }
                UpdateResult::Continue
            }

            Message::FetchSelectedTranscripts => {
                if let AppState::SearchResults {
                    results,
                    selected_indices,
                    ..
                } = &self.state
                {
                    if selected_indices.is_empty() {
                        // If nothing selected, show error
                        self.state = AppState::Error {
                            message: "No videos selected. Use Space to select videos.".to_string(),
                            previous_state: Box::new(self.state.clone()),
                        };
                    } else {
                        // Collect selected video IDs
                        let video_ids: Vec<String> = selected_indices
                            .iter()
                            .filter_map(|&i| results.get(i).map(|r| r.video_id.clone()))
                            .collect();

                        self.state = AppState::Loading {
                            message: format!("Fetching {} transcript(s)...", video_ids.len()),
                            progress: Some((0, video_ids.len())),
                        };

                        return UpdateResult::Action(Action::FetchTranscripts(video_ids));
                    }
                }
                UpdateResult::Continue
            }

            Message::UpdateProgress(current, total) => {
                if let AppState::Loading { progress, .. } = &mut self.state {
                    *progress = Some((current, total));
                }
                UpdateResult::Continue
            }

            Message::TranscriptFetched(transcript) => {
                self.state = AppState::TranscriptView {
                    transcript,
                    scroll_offset: 0,
                    search_query: None,
                    filtered_lines: None,
                    current_match_index: None,
                };
                UpdateResult::Continue
            }

            Message::ScrollTranscript(delta) => {
                match &mut self.state {
                    AppState::TranscriptView {
                        transcript,
                        scroll_offset,
                        ..
                    } => {
                        let max_lines = transcript.lines.len().saturating_sub(1);

                        match delta {
                            isize::MIN => *scroll_offset = 0,
                            isize::MAX => *scroll_offset = max_lines,
                            delta => {
                                let new_offset = (*scroll_offset as isize + delta)
                                    .max(0)
                                    .min(max_lines as isize);
                                *scroll_offset = new_offset as usize;
                            }
                        }
                    }
                    AppState::MultiTranscriptView {
                        transcripts,
                        current_index,
                        scroll_offset,
                        ..
                    } => {
                        let transcript = &transcripts[*current_index];
                        let max_lines = transcript.lines.len().saturating_sub(1);

                        match delta {
                            isize::MIN => *scroll_offset = 0,
                            isize::MAX => *scroll_offset = max_lines,
                            delta => {
                                let new_offset = (*scroll_offset as isize + delta)
                                    .max(0)
                                    .min(max_lines as isize);
                                *scroll_offset = new_offset as usize;
                            }
                        }
                    }
                    _ => {}
                }
                UpdateResult::Continue
            }

            // DEPRECATED: MainMenu replaced by CommandBar
            // Message::SelectMainMenuOption(index) => {
            //     match index {
            //         0 => self.state = AppState::SearchInput,
            //         1 => self.state = AppState::ChannelInput { input: String::new() },
            //         _ => {}
            //     }
            //     UpdateResult::Continue
            // }
            Message::SubmitChannelInput => {
                if let AppState::ChannelInput { input } = &self.state {
                    if !input.is_empty() {
                        let input_clone = input.clone();
                        self.state = AppState::Loading {
                            message: "Resolving channel...".to_string(),
                            progress: None,
                        };
                        return UpdateResult::Action(Action::ResolveChannel(input_clone));
                    }
                }
                UpdateResult::Continue
            }

            Message::ChannelResolved(channel_id, _channel_title) => {
                // Use stored limit (default to 10 if not set)
                let max_results = self.channel_video_limit.unwrap_or(10);

                self.state = AppState::Loading {
                    message: format!("Fetching {} videos...", max_results),
                    progress: None,
                };

                UpdateResult::Action(Action::FetchChannelVideos {
                    channel_id,
                    max_results,
                })
            }

            Message::SubmitVideoLimit => {
                if let AppState::VideoLimitSelection {
                    channel_id,
                    selected_index,
                    ..
                } = &self.state
                {
                    let limits = [10, 25, 50, 100];
                    let max_results = limits[*selected_index];
                    let channel_id_clone = channel_id.clone();

                    self.state = AppState::Loading {
                        message: format!("Fetching {} videos...", max_results),
                        progress: None,
                    };

                    return UpdateResult::Action(Action::FetchChannelVideos {
                        channel_id: channel_id_clone,
                        max_results,
                    });
                }
                UpdateResult::Continue
            }

            Message::ChannelVideosFound(results) => {
                if results.is_empty() {
                    self.state = AppState::Error {
                        message: "No videos found in this channel.".to_string(),
                        previous_state: Box::new(AppState::CommandBar {
                            input: String::new(),
                            error_message: None,
                        }),
                    };
                } else {
                    let video_ids: Vec<String> =
                        results.iter().map(|r| r.video_id.clone()).collect();

                    self.state = AppState::Loading {
                        message: format!("Fetching {} transcript(s)...", video_ids.len()),
                        progress: Some((0, video_ids.len())),
                    };

                    return UpdateResult::Action(Action::FetchAllTranscripts(video_ids));
                }
                UpdateResult::Continue
            }

            Message::AllTranscriptsFetched(transcripts) => {
                // Clear the channel video limit now that we're done
                self.channel_video_limit = None;

                if transcripts.is_empty() {
                    self.state = AppState::Error {
                        message: "Failed to fetch any transcripts. Videos may not have transcripts available.".to_string(),
                        previous_state: Box::new(AppState::CommandBar {
                            input: String::new(),
                            error_message: None,
                        }),
                    };
                } else {
                    // Successfully fetched transcripts - they're now cached
                    // Return to command bar with success message
                    let count = transcripts.len();
                    self.state = AppState::CommandBar {
                        input: String::new(),
                        error_message: Some(format!(
                            "✓ Successfully cached {} transcript(s). Use /list to view.",
                            count
                        )),
                    };
                }
                UpdateResult::Continue
            }

            Message::NextTranscript => {
                if let AppState::MultiTranscriptView {
                    transcripts,
                    current_index,
                    scroll_offset,
                    ..
                } = &mut self.state
                {
                    if *current_index + 1 < transcripts.len() {
                        *current_index += 1;
                        *scroll_offset = 0;
                    }
                }
                UpdateResult::Continue
            }

            Message::PreviousTranscript => {
                if let AppState::MultiTranscriptView {
                    current_index,
                    scroll_offset,
                    ..
                } = &mut self.state
                {
                    if *current_index > 0 {
                        *current_index -= 1;
                        *scroll_offset = 0;
                    }
                }
                UpdateResult::Continue
            }

            // Other message handlers will be implemented in later phases
            _ => UpdateResult::Continue,
        }
    }
}
