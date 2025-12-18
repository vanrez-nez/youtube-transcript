// Batch processing view
// Displays individual progress bars for each channel

use crate::models::state::{ChannelProgress, ChannelStatus};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph},
    Frame,
};

pub fn render_batch_progress(
    f: &mut Frame,
    area: Rect,
    channels: &[ChannelProgress],
    is_completed: bool,
) {
    let title = if is_completed {
        " Batch Processing - Completed "
    } else {
        " Batch Processing "
    };

    let block = Block::default().title(title).borders(Borders::ALL);

    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut current_y = inner.y;

    // Show completion summary if completed
    if is_completed {
        let completed_count = channels
            .iter()
            .filter(|ch| matches!(ch.status, ChannelStatus::Completed { .. }))
            .count();
        let failed_count = channels
            .iter()
            .filter(|ch| matches!(ch.status, ChannelStatus::Failed { .. }))
            .count();
        let total_transcripts: usize = channels
            .iter()
            .filter_map(|ch| {
                if let ChannelStatus::Completed { count } = ch.status {
                    Some(count)
                } else {
                    None
                }
            })
            .sum();

        let summary = Line::from(vec![
            Span::styled("Summary: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("{} succeeded", completed_count),
                Style::default().fg(Color::Green),
            ),
            Span::raw(", "),
            Span::styled(
                format!("{} failed", failed_count),
                Style::default().fg(Color::Red),
            ),
            Span::raw(" | "),
            Span::styled(
                format!("{} transcripts cached", total_transcripts),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        ]);

        let summary_area = Rect {
            x: inner.x,
            y: current_y,
            width: inner.width,
            height: 1,
        };

        f.render_widget(Paragraph::new(summary), summary_area);
        current_y += 2; // Summary line + spacing
    }

    // Calculate how many channels we can display
    let available_height = (inner.height as usize).saturating_sub((current_y - inner.y) as usize);
    let lines_per_channel = 3; // Channel name + progress bar + spacing
    let max_channels = (available_height / lines_per_channel).min(channels.len());

    for channel_progress in channels.iter().take(max_channels) {
        if current_y + 2 >= inner.y + inner.height {
            break;
        }

        // Render channel identifier
        let (status_text, status_color) = match &channel_progress.status {
            ChannelStatus::Pending => ("⏳ Pending", Color::Gray),
            ChannelStatus::Resolving => ("🔍 Resolving...", Color::Yellow),
            ChannelStatus::FetchingVideos => ("📹 Fetching videos...", Color::Cyan),
            ChannelStatus::FetchingTranscripts { current, total } => (
                &format!("📝 Fetching transcripts ({}/{})", current, total) as &str,
                Color::Blue,
            ),
            ChannelStatus::Completed { count } => (
                &format!("✓ Completed ({} transcripts)", count) as &str,
                Color::Green,
            ),
            ChannelStatus::Failed { error } => {
                (&format!("✗ Failed: {}", error) as &str, Color::Red)
            }
        };

        // Channel name line
        let name_line = Line::from(vec![
            Span::styled(
                format!("{} ", channel_progress.identifier),
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::styled(status_text, Style::default().fg(status_color)),
        ]);

        let name_area = Rect {
            x: inner.x,
            y: current_y,
            width: inner.width,
            height: 1,
        };

        f.render_widget(Paragraph::new(name_line), name_area);
        current_y += 1;

        // Progress bar
        let (percent, gauge_style) = match &channel_progress.status {
            ChannelStatus::Pending => (0, Style::default().fg(Color::DarkGray)),
            ChannelStatus::Resolving => (20, Style::default().fg(Color::Yellow)),
            ChannelStatus::FetchingVideos => (40, Style::default().fg(Color::Cyan)),
            ChannelStatus::FetchingTranscripts { current, total } => {
                let pct = if *total > 0 {
                    ((40 + (60 * current / total)) as u16).min(100)
                } else {
                    40
                };
                (pct, Style::default().fg(Color::Blue))
            }
            ChannelStatus::Completed { .. } => (100, Style::default().fg(Color::Green)),
            ChannelStatus::Failed { .. } => (0, Style::default().fg(Color::Red)),
        };

        let gauge_area = Rect {
            x: inner.x,
            y: current_y,
            width: inner.width,
            height: 1,
        };

        let gauge = Gauge::default().gauge_style(gauge_style).percent(percent);

        f.render_widget(gauge, gauge_area);
        current_y += 2; // Skip a line for spacing
    }

    // If there are more channels than we can display, show indicator
    if channels.len() > max_channels {
        let remaining = channels.len() - max_channels;
        let indicator_area = Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };

        let indicator = Paragraph::new(format!("... and {} more channel(s)", remaining))
            .style(Style::default().fg(Color::DarkGray));

        f.render_widget(indicator, indicator_area);
    }
}
