pub mod batch_view;
pub mod channel_view;
pub mod command_bar;
pub mod digest_view;
pub mod search_view;
pub mod status_bar;
pub mod transcript_view;

use crate::app::App;
use crate::models::state::AppState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    Frame,
};

pub fn render(app: &mut App, f: &mut Frame) {
    // Determine if we should show command bar or keybindings
    let show_command_bar = matches!(app.state, AppState::CommandBar(_));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),    // Main content
            Constraint::Length(1), // Command bar / Status bar
        ])
        .split(f.area());

    // Render main content based on current state
    match &mut app.state {
        AppState::CommandBar(command_bar) => {
            command_bar::render_main_content(f, chunks[0], command_bar.error_message.as_deref());
        }
        // AppState::MainMenu { selected_index } => {
        //     menu_view::render_main_menu(f, chunks[0], *selected_index);
        // }
        AppState::SearchInput => {
            search_view::render_search_input(f, chunks[0], &app.search_query);
        }
        AppState::SearchResults {
            results,
            selected_indices,
            list_state,
        } => {
            search_view::render_search_results(f, chunks[0], results, selected_indices, list_state);
        }
        AppState::ChannelInput { input } => {
            channel_view::render_channel_input(f, chunks[0], input);
        }
        AppState::VideoLimitSelection {
            channel_title,
            selected_index,
            ..
        } => {
            channel_view::render_video_limit_selection(
                f,
                chunks[0],
                channel_title,
                *selected_index,
            );
        }
        AppState::Loading { message, progress } => {
            render_loading(f, chunks[0], message, *progress);
        }
        AppState::TranscriptView {
            transcript,
            scroll_offset,
            search_query,
            ..
        } => {
            transcript_view::render(
                f,
                chunks[0],
                transcript,
                *scroll_offset,
                search_query.as_deref(),
            );
        }
        AppState::MultiTranscriptView {
            transcripts,
            current_index,
            scroll_offset,
            search_query,
            ..
        } => {
            transcript_view::render_multi_transcript(
                f,
                chunks[0],
                transcripts,
                *current_index,
                *scroll_offset,
                search_query.as_deref(),
            );
        }
        AppState::Export {
            transcript: _,
            filename,
        } => {
            render_export_dialog(f, chunks[0], filename);
        }
        AppState::Error { message, .. } => {
            render_error(f, chunks[0], message);
        }
        AppState::Help => {
            command_bar::render_help(f, chunks[0]);
        }
        AppState::ListCache { items, table_state } => {
            command_bar::render_list_cache(f, chunks[0], items, table_state);
        }
        AppState::BatchProcessing { channels } => {
            batch_view::render_batch_progress(f, chunks[0], channels, false);
        }
        AppState::BatchCompleted { channels, .. } => {
            batch_view::render_batch_progress(f, chunks[0], channels, true);
        }
        AppState::DigestConfirm { count, .. } => {
            digest_view::render_confirm(f, chunks[0], *count);
        }
        AppState::DigestSelection {
            items,
            list_state,
            selected,
        } => {
            digest_view::render_selection(f, chunks[0], items, list_state, selected);
        }
        AppState::DigestProcessing {
            total,
            current,
            current_video_id,
            current_title,
        } => {
            digest_view::render_progress(
                f,
                chunks[0],
                *current,
                *total,
                current_video_id,
                current_title,
            );
        }
        AppState::SummaryView { date, summary } => {
            digest_view::render_summary(f, chunks[0], date, summary);
        }
    }

    // Render bottom bar
    if show_command_bar {
        if let AppState::CommandBar(command_bar) = &app.state {
            command_bar::render_command_bar(
                f,
                chunks[1],
                &command_bar.input,
                command_bar.error_message.as_deref(),
                command_bar,
            );
        }
    } else {
        status_bar::render(f, chunks[1], &app.state);
    }
}

fn render_loading(f: &mut Frame, area: Rect, message: &str, progress: Option<(usize, usize)>) {
    use ratatui::{
        style::{Color, Style},
        widgets::{Block, Borders, Gauge, Paragraph},
    };

    let block = Block::default().title(" Loading ").borders(Borders::ALL);

    if let Some((current, total)) = progress {
        let percent = if total > 0 {
            (current as f64 / total as f64 * 100.0) as u16
        } else {
            0
        };

        let gauge = Gauge::default()
            .block(block)
            .gauge_style(Style::default().fg(Color::Cyan))
            .percent(percent)
            .label(format!("{} ({}/{})", message, current, total));

        f.render_widget(gauge, area);
    } else {
        let paragraph = Paragraph::new(message).block(block).style(Style::default());

        f.render_widget(paragraph, area);
    }
}

fn render_export_dialog(f: &mut Frame, area: Rect, filename: &str) {
    use ratatui::widgets::{Block, Borders, Paragraph};

    let text = format!("Export to: {}\n\n[Enter] Confirm  [Esc] Cancel", filename);
    let paragraph =
        Paragraph::new(text).block(Block::default().title(" Export ").borders(Borders::ALL));

    f.render_widget(paragraph, area);
}

fn render_error(f: &mut Frame, area: Rect, message: &str) {
    use ratatui::{
        style::{Color, Style},
        widgets::{Block, Borders, Paragraph},
    };

    let paragraph = Paragraph::new(message)
        .block(Block::default().title(" Error ").borders(Borders::ALL))
        .style(Style::default().fg(Color::Red));

    f.render_widget(paragraph, area);
}
