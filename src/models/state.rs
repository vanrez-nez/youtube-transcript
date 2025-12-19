// Application state enum
// Each variant represents a different screen/mode in the TUI

use crate::models::{search::SearchResult, transcript::EnhancedTranscript};
use ratatui::widgets::{ListState, TableState};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub enum ChannelStatus {
    Pending,
    Resolving,
    FetchingVideos,
    FetchingTranscripts { current: usize, total: usize },
    Completed { count: usize },
    Failed { error: String },
}

#[derive(Debug, Clone)]
pub struct ChannelProgress {
    pub identifier: String,
    pub status: ChannelStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DigestStatus {
    NotAttempted,    // No digest record exists
    Pending,         // Digest created but not processed
    Processing,      // Currently being processed
    Success,         // Successfully completed
    Failed,          // Failed, can retry
    RateLimited,     // Hit rate limit, needs retry with delay
}

#[derive(Debug, Clone)]
pub struct DigestCandidate {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    #[allow(dead_code)]
    pub cached_at: i64,
    pub status: DigestStatus,
    #[allow(dead_code)]
    pub error_message: Option<String>,
    pub retry_count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigestMode {
    All,
    #[allow(dead_code)]
    Interactive,
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // Some variants/fields planned for future phases
pub enum AppState {
    // Command bar interface - default starting state
    CommandBar {
        input: String,
        error_message: Option<String>,
    },
    // MainMenu {
    //     selected_index: usize, // 0 = Search Videos, 1 = Browse Channel
    // },
    SearchInput,
    SearchResults {
        results: Vec<SearchResult>,
        selected_indices: HashSet<usize>,
        list_state: ListState,
    },
    ChannelInput {
        input: String,
    },
    VideoLimitSelection {
        channel_id: String,
        channel_title: String,
        selected_index: usize, // 0=10, 1=25, 2=50, 3=100
    },
    Loading {
        message: String,
        progress: Option<(usize, usize)>, // (current, total)
    },
    TranscriptView {
        transcript: EnhancedTranscript,
        scroll_offset: usize,
        search_query: Option<String>,
        filtered_lines: Option<Vec<usize>>,
        current_match_index: Option<usize>,
    },
    MultiTranscriptView {
        transcripts: Vec<EnhancedTranscript>,
        current_index: usize,
        scroll_offset: usize,
        search_query: Option<String>,
        filtered_lines: Option<Vec<usize>>,
        current_match_index: Option<usize>,
    },
    Export {
        transcript: EnhancedTranscript,
        filename: String,
    },
    Error {
        message: String,
        previous_state: Box<AppState>,
    },
    Help,
    ListCache {
        items: Vec<(String, String, String)>, // (video_id, title, channel)
        table_state: TableState,
    },
    BatchProcessing {
        channels: Vec<ChannelProgress>,
    },
    BatchCompleted {
        channels: Vec<ChannelProgress>,
        total_transcripts: usize,
    },
    DigestConfirm {
        count: usize,
        mode: DigestMode,
        ids: Vec<String>,
    },
    DigestSelection {
        items: Vec<DigestCandidate>,
        list_state: ListState,
        selected: HashSet<usize>,
    },
    DigestProcessing {
        total: usize,
        current: usize,
        current_video_id: String,
        current_title: String,
    },
    SummaryView {
        date: String,
        summary: String,
    },
}
