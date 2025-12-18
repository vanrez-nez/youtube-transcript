// Channel browsing views
// Includes channel input and video limit selection

use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

pub fn render_channel_input(f: &mut Frame, area: Rect, input: &str) {
    let block = Block::default()
        .title(" Browse Channel ")
        .borders(Borders::ALL);

    let help_text = "Enter channel handle (@username), URL, or channel ID (UCxxxxxx)";
    let text = format!("{}\n\nInput: {}_", help_text, input);
    let paragraph = Paragraph::new(text).block(block);

    f.render_widget(paragraph, area);
}

pub fn render_video_limit_selection(
    f: &mut Frame,
    area: Rect,
    channel_title: &str,
    selected_index: usize,
) {
    let limits = [10, 25, 50, 100];

    let items: Vec<ListItem> = limits
        .iter()
        .map(|limit| {
            ListItem::new(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("{} videos", limit),
                    Style::default().fg(Color::Cyan),
                ),
            ]))
        })
        .collect();

    let mut list_state = ListState::default();
    list_state.select(Some(selected_index));

    let title = format!(" {} - Select Video Limit ", channel_title);
    let list = List::new(items)
        .block(Block::default().title(title).borders(Borders::ALL))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol(">> ");

    f.render_stateful_widget(list, area, &mut list_state);
}
