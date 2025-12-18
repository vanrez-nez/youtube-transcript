// Search input and results display

use crate::models::search::SearchResult;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};
use std::collections::HashSet;

pub fn render_search_input(f: &mut Frame, area: Rect, query: &str) {
    let block = Block::default()
        .title(" Search YouTube ")
        .borders(Borders::ALL);

    let text = format!("Query: {}_", query);
    let paragraph = Paragraph::new(text).block(block);

    f.render_widget(paragraph, area);
}

pub fn render_search_results(
    f: &mut Frame,
    area: Rect,
    results: &[SearchResult],
    selected_indices: &HashSet<usize>,
    list_state: &ListState,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Min(0),    // Results list
        ])
        .split(area);

    // Header
    let header = Paragraph::new(format!("Results ({} selected)", selected_indices.len()))
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, chunks[0]);

    // Results list
    let items: Vec<ListItem> = results
        .iter()
        .enumerate()
        .map(|(i, result)| {
            let checkbox = if selected_indices.contains(&i) {
                "[✓]"
            } else {
                "[ ]"
            };
            let duration = result.format_duration();
            let views = result.format_views();

            let content = vec![
                Line::from(vec![
                    Span::raw(checkbox),
                    Span::raw(" "),
                    Span::styled(&result.title, Style::default().fg(Color::Cyan)),
                ]),
                Line::from(vec![
                    Span::raw("    "),
                    Span::raw(&result.channel),
                    Span::raw(" • "),
                    Span::raw(duration),
                    Span::raw(" • "),
                    Span::raw(views),
                ]),
            ];

            ListItem::new(content)
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol(">> ");

    f.render_stateful_widget(list, chunks[1], &mut list_state.clone());
}
