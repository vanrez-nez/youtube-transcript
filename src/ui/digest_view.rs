use crate::models::state::{DigestCandidate, DigestStatus};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Gauge, List, ListItem, ListState, Paragraph},
    Frame,
};
use std::collections::HashSet;

pub fn render_confirm(f: &mut Frame, area: Rect, count: usize) {
    let block = Block::default()
        .title(" Digest Confirmation ")
        .borders(Borders::ALL);

    let lines = vec![
        Line::raw(format!(
            "Job ahead: {} transcript(s) will be digested.",
            count
        )),
        Line::raw(""),
        Line::raw("Press Enter to start, Esc to cancel."),
    ];

    let paragraph = Paragraph::new(lines).block(block);
    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);
}

pub fn render_selection(
    f: &mut Frame,
    area: Rect,
    items: &[DigestCandidate],
    list_state: &mut ListState,
    selected: &HashSet<usize>,
) {
    let list_items: Vec<ListItem> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let selected_marker = if selected.contains(&idx) {
                "[x]"
            } else {
                "[ ]"
            };

            // Status indicator
            let status_marker = match item.status {
                DigestStatus::NotAttempted => "",
                DigestStatus::Success => "✓",
                DigestStatus::Failed => "✗",
                DigestStatus::RateLimited => "⏳",
                DigestStatus::Processing => "⋯",
                DigestStatus::Pending => "○",
            };

            // Format with status and retry count if applicable
            let line = if item.retry_count > 0 {
                format!(
                    "{} {} {} – {} (retries: {})",
                    selected_marker, status_marker, item.title, item.channel, item.retry_count
                )
            } else if !status_marker.is_empty() {
                format!(
                    "{} {} {} – {}",
                    selected_marker, status_marker, item.title, item.channel
                )
            } else {
                format!(
                    "{} {} – {}",
                    selected_marker, item.title, item.channel
                )
            };

            ListItem::new(Line::raw(line))
        })
        .collect();

    let list = List::new(list_items)
        .block(
            Block::default()
                .title(" Select transcripts to digest (Space to toggle, Enter to start, Esc to cancel) ")
                .borders(Borders::ALL),
        )
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    f.render_widget(Clear, area);
    f.render_stateful_widget(list, area, list_state);
}

pub fn render_progress(
    f: &mut Frame,
    area: Rect,
    current: usize,
    total: usize,
    video_id: &str,
    title: &str,
) {
    let block = Block::default()
        .title(" Digesting Transcripts ")
        .borders(Borders::ALL);

    let inner = block.inner(area);
    f.render_widget(block, area);

    let percent = if total == 0 {
        0
    } else {
        ((current as f64 / total as f64) * 100.0) as u16
    };

    // Current transcript being processed
    let info_line = Line::from(vec![
        ratatui::text::Span::styled(
            format!("{} - ", video_id),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        ratatui::text::Span::raw(title),
    ]);

    let info_area = ratatui::layout::Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };

    f.render_widget(Paragraph::new(info_line), info_area);

    // Progress bar
    let gauge_area = ratatui::layout::Rect {
        x: inner.x,
        y: inner.y + 2,
        width: inner.width,
        height: 1,
    };

    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(Color::Cyan))
        .percent(percent)
        .label(format!("{}% ({}/{})", percent, current, total));

    f.render_widget(gauge, gauge_area);
}

fn parse_markdown_link(line: &str) -> Line<'_> {
    use ratatui::{
        style::{Color, Style},
        text::Span,
    };

    // Format: - [Title](URL) - Channel
    // Extract the parts
    if let Some(link_start) = line.find('[') {
        if let Some(link_mid) = line.find("](") {
            // Search for ')' AFTER the "](" to avoid matching ')' in the title
            if let Some(link_end_offset) = line[link_mid..].find(')') {
                let link_end = link_mid + link_end_offset;
                let prefix = &line[..link_start]; // "- "
                let title = &line[link_start + 1..link_mid]; // Video title
                let url = &line[link_mid + 2..link_end]; // YouTube URL
                let suffix = &line[link_end + 1..]; // " - Channel Name"

                return Line::from(vec![
                    Span::styled(prefix, Style::default().fg(Color::Gray)),
                    Span::styled(title, Style::default().fg(Color::Cyan)),
                    Span::styled(suffix, Style::default().fg(Color::DarkGray)),
                    Span::styled(
                        format!(" [{}]", url),
                        Style::default().fg(Color::Blue),
                    ),
                ]);
            }
        }
    }

    // Fallback if parsing fails
    Line::from(Span::styled(line, Style::default().fg(Color::Gray)))
}

pub fn render_summary(f: &mut Frame, area: Rect, date: &str, summary: &str) {
    use ratatui::{
        layout::Alignment,
        style::{Color, Modifier, Style},
        text::{Line, Span},
        widgets::{Block, Borders, Paragraph, Wrap},
    };

    // Parse markdown and render with basic styling
    let lines: Vec<Line> = summary
        .lines()
        .map(|line| {
            if line.starts_with("# ") {
                // H1 - main title
                Line::from(Span::styled(
                    line.trim_start_matches("# "),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ))
            } else if line.starts_with("## ") {
                // H2 - section title
                Line::from(Span::styled(
                    line.trim_start_matches("## "),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ))
            } else if line.starts_with("### ") {
                // H3 - entity name
                Line::from(Span::styled(
                    line.trim_start_matches("### "),
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                ))
            } else if line.starts_with("**") && line.ends_with("**") {
                // Bold text
                Line::from(Span::styled(
                    line.trim_matches('*'),
                    Style::default().add_modifier(Modifier::BOLD),
                ))
            } else if line.starts_with("**") {
                // Bold prefix (like "Sentiment:")
                let parts: Vec<&str> = line.splitn(2, "**").collect();
                if parts.len() == 2 {
                    Line::from(vec![
                        Span::styled(parts[0], Style::default().add_modifier(Modifier::BOLD)),
                        Span::raw(parts[1]),
                    ])
                } else {
                    Line::raw(line)
                }
            } else if line.starts_with("- ") {
                // Bullet point - check if it contains a markdown link
                if line.contains("](") {
                    // Parse markdown link: - [Title](URL) - Channel
                    parse_markdown_link(line)
                } else {
                    // Regular bullet point
                    Line::from(Span::styled(
                        line,
                        Style::default().fg(Color::Gray),
                    ))
                }
            } else {
                Line::raw(line)
            }
        })
        .collect();

    let paragraph = Paragraph::new(lines)
        .block(
            Block::default()
                .title(format!(" Daily Summary: {} ", date))
                .borders(Borders::ALL),
        )
        .wrap(Wrap { trim: true })
        .alignment(Alignment::Left);

    f.render_widget(Clear, area);
    f.render_widget(paragraph, area);
}
