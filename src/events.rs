// Keyboard event handling
// Maps KeyEvent to Message based on current AppState

use crate::app::Message;
use crate::models::state::AppState;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub fn handle_key(state: &AppState, key: KeyEvent) -> Message {
    // Global quit handlers
    if key.code == KeyCode::Char('q')
        || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
    {
        return Message::Quit;
    }

    match state {
        AppState::CommandBar(_) => handle_command_bar_keys(key),
        // AppState::MainMenu { .. } => handle_main_menu_keys(key),
        AppState::SearchInput => handle_search_input_keys(key),
        AppState::SearchResults { .. } => handle_search_results_keys(key),
        AppState::ChannelInput { .. } => handle_channel_input_keys(key),
        AppState::VideoLimitSelection { .. } => handle_video_limit_keys(key),
        AppState::Loading { .. } => Message::KeyPress(key), // No action during loading
        AppState::BatchProcessing { .. } => Message::KeyPress(key), // No action during batch processing
        AppState::BatchCompleted { .. } => handle_batch_completed_keys(key),
        AppState::DigestConfirm { .. } => handle_digest_confirm_keys(key),
        AppState::DigestSelection { .. } => handle_digest_selection_keys(state, key),
        AppState::DigestProcessing { .. } => Message::KeyPress(key), // No action during processing
        AppState::TranscriptView { .. } => handle_transcript_view_keys(key),
        AppState::MultiTranscriptView { .. } => handle_multi_transcript_keys(key),
        AppState::Export { .. } => handle_export_keys(key),
        AppState::Error { .. } => handle_error_keys(key),
        AppState::Help => handle_help_keys(key),
        AppState::ListCache { .. } => handle_list_cache_keys(key),
        AppState::SummaryView { .. } => handle_summary_view_keys(key),
    }
}

fn handle_command_bar_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Enter => Message::SubmitCommand,
        KeyCode::Down => Message::SelectNextSuggestion,
        KeyCode::Up => Message::SelectPrevSuggestion,
        KeyCode::Tab => Message::AcceptSuggestion,
        KeyCode::Backspace => Message::KeyPress(key), // Handled in app.rs update
        KeyCode::Char(_) => Message::KeyPress(key),
        _ => Message::KeyPress(key),
    }
}

fn handle_help_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_list_cache_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Message::CacheListNavigateUp,
        KeyCode::Down | KeyCode::Char('j') => Message::CacheListNavigateDown,
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_batch_completed_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Enter | KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_search_input_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Enter => Message::SubmitSearch,
        KeyCode::Backspace => Message::KeyPress(key), // Will be handled by text input widget
        KeyCode::Char(_) => Message::KeyPress(key),
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_channel_input_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Enter => Message::SubmitChannelInput,
        KeyCode::Backspace => Message::KeyPress(key),
        KeyCode::Char(_) => Message::KeyPress(key),
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_video_limit_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Message::NavigateUp,
        KeyCode::Down | KeyCode::Char('j') => Message::NavigateDown,
        KeyCode::Enter => Message::SubmitVideoLimit,
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_search_results_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Message::NavigateUp,
        KeyCode::Down | KeyCode::Char('j') => Message::NavigateDown,
        KeyCode::Char(' ') => Message::ToggleVideoSelection(0), // Placeholder, will be replaced with actual index
        KeyCode::Enter | KeyCode::Right => Message::FetchSelectedTranscripts,
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_transcript_view_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Message::ScrollTranscript(-1),
        KeyCode::Down | KeyCode::Char('j') => Message::ScrollTranscript(1),
        KeyCode::PageUp => Message::ScrollTranscript(-10),
        KeyCode::PageDown => Message::ScrollTranscript(10),
        KeyCode::Char('g') => Message::ScrollTranscript(isize::MIN), // Jump to top
        KeyCode::Char('G') => Message::ScrollTranscript(isize::MAX), // Jump to bottom
        KeyCode::Char('/') => Message::KeyPress(key),                // Enter search mode
        KeyCode::Char('n') => Message::KeyPress(key),                // Next match
        KeyCode::Char('N') => Message::KeyPress(key),                // Previous match
        KeyCode::Char('e') => Message::InitiateExport,
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_multi_transcript_keys(key: KeyEvent) -> Message {
    match key.code {
        // Transcript scrolling
        KeyCode::Up | KeyCode::Char('k') => Message::ScrollTranscript(-1),
        KeyCode::Down | KeyCode::Char('j') => Message::ScrollTranscript(1),
        KeyCode::PageUp => Message::ScrollTranscript(-10),
        KeyCode::PageDown => Message::ScrollTranscript(10),
        KeyCode::Char('g') => Message::ScrollTranscript(isize::MIN),
        KeyCode::Char('G') => Message::ScrollTranscript(isize::MAX),

        // Multi-transcript navigation
        KeyCode::Char('[') => Message::PreviousTranscript,
        KeyCode::Char(']') => Message::NextTranscript,

        KeyCode::Char('e') => Message::InitiateExport,
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_export_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Enter => Message::KeyPress(key), // Confirm export
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_error_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Esc | KeyCode::Enter => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_digest_confirm_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Enter => Message::ConfirmDigest,
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_digest_selection_keys(state: &AppState, key: KeyEvent) -> Message {
    use crossterm::event::KeyCode;

    let current_index = if let AppState::DigestSelection { list_state, .. } = state {
        list_state.selected().unwrap_or(0)
    } else {
        0
    };

    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Message::NavigateUp,
        KeyCode::Down | KeyCode::Char('j') => Message::NavigateDown,
        KeyCode::Char(' ') => Message::ToggleDigestSelection(current_index),
        KeyCode::Enter => Message::DigestSelectionConfirmed(Vec::new()), // actual selection handled in app state
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}

fn handle_summary_view_keys(key: KeyEvent) -> Message {
    match key.code {
        KeyCode::Esc => Message::GoBack,
        _ => Message::KeyPress(key),
    }
}
