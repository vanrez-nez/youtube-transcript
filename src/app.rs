// App state machine and update logic
// Implements The Elm Architecture (TEA) pattern

use crate::commands::{DigestMode as CmdDigestMode, ExportMode, GenerateMode};
use crate::models::{
    search::SearchResult,
    state::{AppState, DigestCandidate, DigestMode, DigestStatus},
    transcript::EnhancedTranscript,
};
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
    SelectNextSuggestion,
    SelectPrevSuggestion,
    AcceptSuggestion,
    ExecuteSearchCommand(String),
    ExecuteChannelCommand {
        identifier: String,
        limit: usize,
    },
    ShowHelp,
    ShowCachedList,
    ExecuteBatchCommand,
    ExecuteDigestCommand(CmdDigestMode),
    BatchChannelUpdate {
        index: usize,
        status: crate::models::state::ChannelStatus,
    },
    BatchComplete {
        total_transcripts: usize,
        total_channels: usize,
    },

    // Summary flow
    ExecuteSummaryCommand {
        date: String,
    },
    SummaryLoaded {
        date: String,
        summary: String,
    },
    SummaryGenerationComplete {
        date: String,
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

    // Export (old single-transcript export - not yet implemented)
    InitiateExport,
    ConfirmExport(PathBuf),

    // Digest
    DigestCandidatesLoaded {
        mode: CmdDigestMode,
        items: Vec<DigestCandidate>,
    },
    ToggleDigestSelection(usize),
    ConfirmDigest,
    DigestSelectionConfirmed(Vec<String>),
    DigestProgress {
        current: usize,
        total: usize,
        video_id: String,
        title: String,
    },
    DigestComplete(usize),

    // Generate HTML reports
    ExecuteReportCommand(GenerateMode),
    ReportComplete {
        mode: String,
        count: usize,
        path: String,
    },

    // Migration
    ExecuteMigrateCommand,
    MigrationComplete {
        updated_count: usize,
    },

    // Export
    ExecuteExportCommand(ExportMode),
    ExportComplete {
        filename: String,
    },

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
    Action(Box<Action>),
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
    FetchAllTranscripts(Vec<(String, Option<String>)>),
    Export(EnhancedTranscript, PathBuf),
    LoadCacheList,
    BatchFetch(Vec<crate::config::ChannelConfig>),
    LoadDigestCandidates {
        mode: CmdDigestMode,
    },
    StartDigest {
        mode: CmdDigestMode,
        selected_ids: Vec<String>,
    },
    GenerateDailySummary {
        date: String,
    },
    GenerateHtmlReport {
        mode: GenerateMode,
    },
    MigrateDates,
    ExportDigests {
        mode: ExportMode,
    },
}

pub struct App {
    pub state: AppState,
    pub search_query: String,
    pub channel_video_limit: Option<usize>, // Store limit for channel browsing
}

impl App {
    pub fn new() -> Self {
        Self {
            state: AppState::CommandBar(crate::models::state::CommandBar::new()),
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
                    AppState::CommandBar(command_bar) => {
                        match key.code {
                            KeyCode::Char(c) => {
                                command_bar.input.push(c);
                                command_bar.cursor_position += 1;
                                command_bar.error_message = None; // Clear error on typing
                                command_bar.update_suggestions();
                            }
                            KeyCode::Backspace => {
                                command_bar.input.pop();
                                if command_bar.cursor_position > 0 {
                                    command_bar.cursor_position -= 1;
                                }
                                command_bar.error_message = None;
                                command_bar.update_suggestions();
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
                if let AppState::CommandBar(command_bar) = &mut self.state {
                    let input_clone = command_bar.input.clone();

                    match crate::commands::CommandParser::parse(&input_clone) {
                        Ok(cmd) => {
                            // Clear input on successful parse
                            command_bar.input = String::new();
                            command_bar.cursor_position = 0;
                            command_bar.error_message = None;
                            command_bar.suggestions.clear();
                            command_bar.selected_suggestion_index = None;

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
                                Command::Digest { mode } => {
                                    return self.update(Message::ExecuteDigestCommand(mode));
                                }
                                Command::Summary { date } => {
                                    // Use today if no date provided
                                    let date_str = date.unwrap_or_else(|| {
                                        chrono::Local::now().format("%Y-%m-%d").to_string()
                                    });
                                    return self
                                        .update(Message::ExecuteSummaryCommand { date: date_str });
                                }
                                Command::Report { mode } => {
                                    return self.update(Message::ExecuteReportCommand(mode));
                                }
                                Command::Migrate => {
                                    return self.update(Message::ExecuteMigrateCommand);
                                }
                                Command::Export { mode } => {
                                    return self.update(Message::ExecuteExportCommand(mode));
                                }
                            }
                        }
                        Err(e) => {
                            command_bar.error_message = Some(e.to_string());
                        }
                    }
                }
                UpdateResult::Continue
            }

            Message::SelectNextSuggestion => {
                if let AppState::CommandBar(command_bar) = &mut self.state {
                    command_bar.select_next_suggestion();
                }
                UpdateResult::Continue
            }

            Message::SelectPrevSuggestion => {
                if let AppState::CommandBar(command_bar) = &mut self.state {
                    command_bar.select_prev_suggestion();
                }
                UpdateResult::Continue
            }

            Message::AcceptSuggestion => {
                if let AppState::CommandBar(command_bar) = &mut self.state {
                    command_bar.accept_suggestion();
                }
                UpdateResult::Continue
            }

            Message::ExecuteSearchCommand(query) => {
                self.state = AppState::Loading {
                    message: "Searching YouTube...".to_string(),
                    progress: None,
                };
                UpdateResult::Action(Box::new(Action::Search(query)))
            }

            Message::ExecuteChannelCommand { identifier, limit } => {
                // Store the limit for use after channel resolution
                self.channel_video_limit = Some(limit);

                self.state = AppState::Loading {
                    message: "Resolving channel...".to_string(),
                    progress: None,
                };
                UpdateResult::Action(Box::new(Action::ResolveChannel(identifier)))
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
                UpdateResult::Action(Box::new(Action::LoadCacheList))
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
                        UpdateResult::Action(Box::new(Action::BatchFetch(config.channels)))
                    }
                    Err(e) => {
                        let mut cmd_bar = crate::models::state::CommandBar::new();
                        cmd_bar.error_message = Some(format!("Failed to load config: {}", e));
                        self.state = AppState::CommandBar(cmd_bar);
                        UpdateResult::Continue
                    }
                }
            }

            Message::ExecuteDigestCommand(mode) => {
                // Load config
                match crate::config::Config::load() {
                    Ok(config) => {
                        if !config.llm.enabled {
                            let mut cmd_bar = crate::models::state::CommandBar::new();
                            cmd_bar.error_message = Some(
                                "LLM digesting disabled in config.json (llm.enabled = false)"
                                    .to_string(),
                            );
                            self.state = AppState::CommandBar(cmd_bar);
                            return UpdateResult::Continue;
                        }

                        // For 'all', first compute how many transcripts are pending digests
                        // For 'interactive', load last 50 and go to selection
                        self.state = AppState::Loading {
                            message: "Preparing digests...".to_string(),
                            progress: None,
                        };

                        match mode {
                            CmdDigestMode::All => {
                                UpdateResult::Action(Box::new(Action::LoadDigestCandidates {
                                    mode: CmdDigestMode::All,
                                }))
                            }
                            CmdDigestMode::Interactive => {
                                UpdateResult::Action(Box::new(Action::LoadDigestCandidates {
                                    mode: CmdDigestMode::Interactive,
                                }))
                            }
                            CmdDigestMode::Force => {
                                UpdateResult::Action(Box::new(Action::LoadDigestCandidates {
                                    mode: CmdDigestMode::Force,
                                }))
                            }
                        }
                    }
                    Err(e) => {
                        let mut cmd_bar = crate::models::state::CommandBar::new();
                        cmd_bar.error_message = Some(format!("Failed to load config: {}", e));
                        self.state = AppState::CommandBar(cmd_bar);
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
            Message::AllTranscriptsFetched(_transcripts)
                if matches!(self.state, AppState::DigestProcessing { .. }) =>
            {
                // Should not happen in digest flow; ignore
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
                    let mut cmd_bar = crate::models::state::CommandBar::new();
                    cmd_bar.error_message = Some(format!(
                        "✓ Batch complete: {} transcript(s) cached. Use /list to view.",
                        total_transcripts
                    ));
                    self.state = AppState::CommandBar(cmd_bar);
                }
                UpdateResult::Continue
            }

            Message::DigestCandidatesLoaded { mode, items } => {
                match mode {
                    CmdDigestMode::All => {
                        if items.is_empty() {
                            let mut cmd_bar = crate::models::state::CommandBar::new();
                            cmd_bar.error_message = Some(
                                "No undigested transcripts available. Use /batch to fetch first."
                                    .to_string(),
                            );
                            self.state = AppState::CommandBar(cmd_bar);
                            return UpdateResult::Continue;
                        }
                        let ids: Vec<String> = items.iter().map(|c| c.video_id.clone()).collect();
                        self.state = AppState::DigestConfirm {
                            count: ids.len(),
                            mode: DigestMode::All,
                            ids,
                        };
                    }
                    CmdDigestMode::Interactive => {
                        // Filter to show only retryable transcripts (not successfully digested)
                        let retryable_items: Vec<_> = items
                            .into_iter()
                            .filter(|item| {
                                matches!(
                                    item.status,
                                    DigestStatus::NotAttempted
                                        | DigestStatus::Failed
                                        | DigestStatus::RateLimited
                                        | DigestStatus::Pending
                                )
                            })
                            .collect();

                        if retryable_items.is_empty() {
                            let mut cmd_bar = crate::models::state::CommandBar::new();
                            cmd_bar.error_message = Some(
                                "No retryable transcripts available. Use /batch to fetch more."
                                    .to_string(),
                            );
                            self.state = AppState::CommandBar(cmd_bar);
                            return UpdateResult::Continue;
                        }

                        let mut list_state = ratatui::widgets::ListState::default();
                        list_state.select(Some(0));
                        self.state = AppState::DigestSelection {
                            items: retryable_items,
                            list_state,
                            selected: std::collections::HashSet::new(),
                        };
                    }
                    CmdDigestMode::Force => {
                        // Force mode: show ALL transcripts, including successfully digested ones
                        if items.is_empty() {
                            let mut cmd_bar = crate::models::state::CommandBar::new();
                            cmd_bar.error_message = Some(
                                "No transcripts available. Use /batch to fetch first.".to_string(),
                            );
                            self.state = AppState::CommandBar(cmd_bar);
                            return UpdateResult::Continue;
                        }

                        let mut list_state = ratatui::widgets::ListState::default();
                        list_state.select(Some(0));
                        self.state = AppState::DigestSelection {
                            items,
                            list_state,
                            selected: std::collections::HashSet::new(),
                        };
                    }
                }
                UpdateResult::Continue
            }

            Message::ConfirmDigest => {
                if let AppState::DigestConfirm { ids, .. } = &self.state {
                    let ids_clone = ids.clone();
                    if ids_clone.is_empty() {
                        let mut cmd_bar = crate::models::state::CommandBar::new();
                        cmd_bar.error_message = Some("No transcripts to digest.".to_string());
                        self.state = AppState::CommandBar(cmd_bar);
                        return UpdateResult::Continue;
                    }
                    let total = ids_clone.len();
                    self.state = AppState::DigestProcessing {
                        total,
                        current: 0,
                        current_video_id: String::new(),
                        current_title: "Preparing...".to_string(),
                    };
                    return UpdateResult::Action(Box::new(Action::StartDigest {
                        mode: CmdDigestMode::All,
                        selected_ids: ids_clone,
                    }));
                }
                UpdateResult::Continue
            }

            Message::DigestSelectionConfirmed(_) => {
                if let AppState::DigestSelection {
                    items, selected, ..
                } = &self.state
                {
                    let selected_ids: Vec<String> = selected
                        .iter()
                        .copied()
                        .filter_map(|idx| items.get(idx).map(|c| c.video_id.clone()))
                        .collect();

                    if selected_ids.is_empty() {
                        return UpdateResult::Continue;
                    }

                    let total = selected_ids.len();
                    self.state = AppState::DigestProcessing {
                        total,
                        current: 0,
                        current_video_id: String::new(),
                        current_title: "Preparing...".to_string(),
                    };
                    return UpdateResult::Action(Box::new(Action::StartDigest {
                        mode: CmdDigestMode::Interactive,
                        selected_ids,
                    }));
                }
                UpdateResult::Continue
            }

            Message::DigestProgress {
                current,
                total,
                video_id,
                title,
            } => {
                if let AppState::DigestProcessing { .. } = self.state {
                    self.state = AppState::DigestProcessing {
                        total,
                        current,
                        current_video_id: video_id,
                        current_title: title,
                    };
                }
                UpdateResult::Continue
            }

            Message::DigestComplete(processed) => {
                let mut cmd_bar = crate::models::state::CommandBar::new();
                cmd_bar.error_message = Some(format!(
                    "✓ Digest complete: {} transcript(s) processed.",
                    processed
                ));
                self.state = AppState::CommandBar(cmd_bar);
                UpdateResult::Continue
            }

            Message::ExecuteSummaryCommand { date } => {
                self.state = AppState::Loading {
                    message: format!("Generating summary for {}...", date),
                    progress: None,
                };
                UpdateResult::Action(Box::new(Action::GenerateDailySummary { date }))
            }

            Message::SummaryLoaded { date, summary } => {
                self.state = AppState::SummaryView { date, summary };
                UpdateResult::Continue
            }

            Message::SummaryGenerationComplete { date } => {
                let mut cmd_bar = crate::models::state::CommandBar::new();
                cmd_bar.error_message = Some(format!(
                    "✓ Summary generated for {}. Use /summary {} to view.",
                    date, date
                ));
                self.state = AppState::CommandBar(cmd_bar);
                UpdateResult::Continue
            }

            Message::ExecuteReportCommand(mode) => {
                let message = match &mode {
                    GenerateMode::Daily { date } => {
                        let date_str = date.as_deref().unwrap_or("today");
                        format!("Generating HTML report for {}...", date_str)
                    }
                    GenerateMode::All => "Generating HTML reports for all dates...".to_string(),
                };
                self.state = AppState::Loading {
                    message,
                    progress: None,
                };
                UpdateResult::Action(Box::new(Action::GenerateHtmlReport { mode }))
            }

            Message::ReportComplete {
                mode: _,
                count,
                path,
            } => {
                let mut cmd_bar = crate::models::state::CommandBar::new();
                cmd_bar.error_message =
                    Some(format!("✓ Generated {} HTML report(s) in {}", count, path));
                self.state = AppState::CommandBar(cmd_bar);
                UpdateResult::Continue
            }

            Message::ExecuteMigrateCommand => {
                self.state = AppState::Loading {
                    message: "Migrating old date formats to ISO 8601...".to_string(),
                    progress: None,
                };
                UpdateResult::Action(Box::new(Action::MigrateDates))
            }

            Message::MigrationComplete { updated_count } => {
                let message = if updated_count > 0 {
                    format!(
                        "✓ Migration complete: updated {} video(s) with correct timestamps",
                        updated_count
                    )
                } else {
                    "✓ Migration complete: all dates already in correct format".to_string()
                };
                let mut cmd_bar = crate::models::state::CommandBar::new();
                cmd_bar.error_message = Some(message);
                self.state = AppState::CommandBar(cmd_bar);
                UpdateResult::Continue
            }

            Message::ExecuteExportCommand(mode) => {
                let message = match &mode {
                    ExportMode::Daily { date } => {
                        let date_str = date.as_deref().unwrap_or("today");
                        format!("Exporting digests for {}...", date_str)
                    }
                    ExportMode::Weekly { date } => {
                        let date_str = date.as_deref().unwrap_or("this week");
                        format!("Exporting digests for week of {}...", date_str)
                    }
                    ExportMode::Monthly { date } => {
                        let date_str = date.as_deref().unwrap_or("this month");
                        format!("Exporting digests for {}...", date_str)
                    }
                    ExportMode::All => "Exporting all digests...".to_string(),
                };
                self.state = AppState::Loading {
                    message,
                    progress: None,
                };
                UpdateResult::Action(Box::new(Action::ExportDigests { mode }))
            }

            Message::ExportComplete { filename } => {
                let mut cmd_bar = crate::models::state::CommandBar::new();
                cmd_bar.error_message = Some(format!("✓ Exported to {}", filename));
                self.state = AppState::CommandBar(cmd_bar);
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
                    UpdateResult::Action(Box::new(Action::Search(self.search_query.clone())))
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
                        self.state = AppState::CommandBar(crate::models::state::CommandBar::new());
                    }
                    AppState::BatchCompleted {
                        total_transcripts, ..
                    } => {
                        let mut cmd_bar = crate::models::state::CommandBar::new();
                        cmd_bar.error_message = Some(format!(
                            "✓ Batch complete: {} transcript(s) cached. Use /list to view.",
                            total_transcripts
                        ));
                        self.state = AppState::CommandBar(cmd_bar);
                    }
                    AppState::ChannelInput { .. } => {
                        self.state = AppState::CommandBar(crate::models::state::CommandBar::new());
                    }
                    AppState::VideoLimitSelection { .. } => {
                        self.state = AppState::ChannelInput {
                            input: String::new(),
                        };
                    }
                    _ => {
                        self.state = AppState::CommandBar(crate::models::state::CommandBar::new());
                    }
                }
                UpdateResult::Continue
            }

            Message::NavigateUp => {
                match &mut self.state {
                    AppState::SearchResults { list_state, .. } => {
                        let current = list_state.selected().unwrap_or(0);
                        if current > 0 {
                            list_state.select(Some(current - 1));
                        }
                    }
                    AppState::DigestSelection { list_state, .. } => {
                        let current = list_state.selected().unwrap_or(0);
                        if current > 0 {
                            list_state.select(Some(current - 1));
                        }
                    }
                    _ => {}
                }
                UpdateResult::Continue
            }

            Message::NavigateDown => {
                match &mut self.state {
                    AppState::SearchResults {
                        results,
                        list_state,
                        ..
                    } => {
                        let current = list_state.selected().unwrap_or(0);
                        if current + 1 < results.len() {
                            list_state.select(Some(current + 1));
                        }
                    }
                    AppState::DigestSelection {
                        items, list_state, ..
                    } => {
                        let current = list_state.selected().unwrap_or(0);
                        if current + 1 < items.len() {
                            list_state.select(Some(current + 1));
                        }
                    }
                    _ => {}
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

            Message::ToggleDigestSelection(index) => {
                if let AppState::DigestSelection {
                    selected, items, ..
                } = &mut self.state
                {
                    if index < items.len() {
                        if selected.contains(&index) {
                            selected.remove(&index);
                        } else {
                            selected.insert(index);
                        }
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

                        return UpdateResult::Action(Box::new(Action::FetchTranscripts(video_ids)));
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
                        return UpdateResult::Action(Box::new(Action::ResolveChannel(input_clone)));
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

                UpdateResult::Action(Box::new(Action::FetchChannelVideos {
                    channel_id,
                    max_results,
                }))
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

                    return UpdateResult::Action(Box::new(Action::FetchChannelVideos {
                        channel_id: channel_id_clone,
                        max_results,
                    }));
                }
                UpdateResult::Continue
            }

            Message::ChannelVideosFound(results) => {
                if results.is_empty() {
                    self.state = AppState::Error {
                        message: "No videos found in this channel.".to_string(),
                        previous_state: Box::new(AppState::CommandBar(
                            crate::models::state::CommandBar::new(),
                        )),
                    };
                } else {
                    let video_items: Vec<(String, Option<String>)> = results
                        .iter()
                        .map(|r| (r.video_id.clone(), Some(r.published_date.clone())))
                        .collect();

                    self.state = AppState::Loading {
                        message: format!("Fetching {} transcript(s)...", video_items.len()),
                        progress: Some((0, video_items.len())),
                    };

                    return UpdateResult::Action(Box::new(Action::FetchAllTranscripts(
                        video_items,
                    )));
                }
                UpdateResult::Continue
            }

            Message::AllTranscriptsFetched(transcripts) => {
                // Clear the channel video limit now that we're done
                self.channel_video_limit = None;

                if transcripts.is_empty() {
                    self.state = AppState::Error {
                        message: "Failed to fetch any transcripts. Videos may not have transcripts available.".to_string(),
                        previous_state: Box::new(AppState::CommandBar(
                            crate::models::state::CommandBar::new(),
                        )),
                    };
                } else {
                    // Successfully fetched transcripts - they're now cached
                    // Return to command bar with success message
                    let count = transcripts.len();
                    let mut cmd_bar = crate::models::state::CommandBar::new();
                    cmd_bar.error_message = Some(format!(
                        "✓ Successfully cached {} transcript(s). Use /list to view.",
                        count
                    ));
                    self.state = AppState::CommandBar(cmd_bar);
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
