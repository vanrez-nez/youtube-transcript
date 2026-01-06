// Dynamic status bar showing keybindings based on current state

use crate::models::state::AppState;
use ratatui::{
    layout::Rect,
    style::{Color, Style},
    widgets::Paragraph,
    Frame,
};

pub fn render(f: &mut Frame, area: Rect, state: &AppState) {
    let keybindings = match state {
        AppState::CommandBar(_) => "[Enter: Submit] [↑/↓: Navigate suggestions] [q: Quit]",
        // AppState::MainMenu { .. } => "[↑/↓: Navigate] [Enter: Select] [q: Quit]",
        AppState::SearchInput => "[Enter: Search] [Esc: Back] [q: Quit]",
        AppState::SearchResults { .. } => "[Space: Select] [Enter: Fetch] [Esc: Back] [q: Quit]",
        AppState::ChannelInput { .. } => "[Enter: Submit] [Esc: Back] [q: Quit]",
        AppState::VideoLimitSelection { .. } => {
            "[↑/↓: Navigate] [Enter: Fetch] [Esc: Back] [q: Quit]"
        }
        AppState::Loading { .. } => "[Please wait...]",
        AppState::TranscriptView { .. } => {
            "[↑/↓: Scroll] [/: Search] [e: Export] [Esc: Back] [q: Quit]"
        }
        AppState::MultiTranscriptView { .. } => {
            "[↑/↓: Scroll] [[/]: Switch] [e: Export] [Esc: Back] [q: Quit]"
        }
        AppState::Export { .. } => "[Enter: Confirm] [Esc: Cancel]",
        AppState::Error { .. } => "[Enter/Esc: Back]",
        AppState::Help => "[Esc: Back] [q: Quit]",
        AppState::ListCache { .. } => "[↑/↓: Navigate] [Esc: Back] [q: Quit]",
        AppState::BatchProcessing { .. } => "[Processing... Please wait] [q: Quit]",
        AppState::BatchCompleted { .. } => "[Enter/Esc: Continue] [q: Quit]",
        AppState::DigestConfirm { .. } => "[Enter: Start] [Esc: Cancel] [q: Quit]",
        AppState::DigestSelection { .. } => {
            "[↑/↓: Navigate] [Space: Toggle] [Enter: Start] [Esc: Cancel] [q: Quit]"
        }
        AppState::DigestProcessing { .. } => "[Processing digests... Please wait] [q: Quit]",
        AppState::SummaryView { .. } => "[Esc: Back] [q: Quit]",
    };

    let paragraph =
        Paragraph::new(keybindings).style(Style::default().bg(Color::DarkGray).fg(Color::White));

    f.render_widget(paragraph, area);
}
