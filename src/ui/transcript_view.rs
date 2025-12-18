// Transcript viewer with scrolling and search

use crate::models::transcript::EnhancedTranscript;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    text::Line,
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn render(
    f: &mut Frame,
    area: Rect,
    transcript: &EnhancedTranscript,
    scroll_offset: usize,
    search_query: Option<&str>,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),                                          // Header
            Constraint::Length(if search_query.is_some() { 3 } else { 0 }), // Search box
            Constraint::Min(0),                                             // Content
            Constraint::Length(1),                                          // Footer
        ])
        .split(area);

    // Header
    let header = Paragraph::new(format!("{} • {}", transcript.title, transcript.channel))
        .block(Block::default().borders(Borders::TOP | Borders::LEFT | Borders::RIGHT));
    f.render_widget(header, chunks[0]);

    // Search box (if active)
    let content_area = if let Some(query) = search_query {
        let search_text = format!("Search: {} ({} matches)", query, transcript.match_count());
        let search_box = Paragraph::new(search_text)
            .block(Block::default().borders(Borders::LEFT | Borders::RIGHT));
        f.render_widget(search_box, chunks[1]);
        chunks[2]
    } else {
        chunks[1]
    };

    // Content
    let visible_lines: Vec<Line> = transcript
        .lines
        .iter()
        .skip(scroll_offset)
        .take(content_area.height as usize)
        .map(|line| Line::from(line.as_str()))
        .collect();

    let content = Paragraph::new(visible_lines)
        .block(Block::default().borders(Borders::LEFT | Borders::RIGHT));
    f.render_widget(content, content_area);

    // Footer
    let footer_area = if search_query.is_some() {
        chunks[3]
    } else {
        chunks[2]
    };
    let footer = Paragraph::new(format!(
        "[Line {} of {}]",
        scroll_offset + 1,
        transcript.lines.len()
    ))
    .block(Block::default().borders(Borders::BOTTOM | Borders::LEFT | Borders::RIGHT));
    f.render_widget(footer, footer_area);
}

pub fn render_multi_transcript(
    f: &mut Frame,
    area: Rect,
    transcripts: &[EnhancedTranscript],
    current_index: usize,
    scroll_offset: usize,
    search_query: Option<&str>,
) {
    use ratatui::style::{Color, Style};

    if transcripts.is_empty() {
        let error = Paragraph::new("No transcripts available")
            .block(Block::default().title(" Error ").borders(Borders::ALL))
            .style(Style::default().fg(Color::Red));
        f.render_widget(error, area);
        return;
    }

    let transcript = &transcripts[current_index];

    // Split area for navigation info and transcript
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Navigation header
            Constraint::Min(0),    // Transcript content
        ])
        .split(area);

    // Navigation header
    let nav_info = format!(
        "Transcript {}/{} - Use [ and ] to navigate",
        current_index + 1,
        transcripts.len()
    );
    let nav_paragraph = Paragraph::new(nav_info)
        .block(Block::default().borders(Borders::ALL))
        .style(Style::default().fg(Color::Yellow));
    f.render_widget(nav_paragraph, chunks[0]);

    // Render the actual transcript (reuse existing logic)
    render(f, chunks[1], transcript, scroll_offset, search_query);
}
