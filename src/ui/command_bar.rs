// Command bar UI rendering
// Renders the command bar, help screen, and cache list

use ratatui::{
    layout::{Alignment, Constraint, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
    Frame,
};

/// Render the command bar at the bottom of the screen
pub fn render_command_bar(f: &mut Frame, area: Rect, input: &str, error: Option<&str>) {
    let (style, text) = if let Some(msg) = error {
        // Check if it's a success message (starts with ✓)
        let is_success = msg.starts_with('✓');
        let bg_color = if is_success { Color::Green } else { Color::Red };
        let label = if is_success { "" } else { "Error: " };

        let style = Style::default().bg(bg_color).fg(Color::White);
        let text = format!("{} | {}{}", input, label, msg);
        (style, text)
    } else {
        let style = Style::default().bg(Color::DarkGray).fg(Color::White);
        let text = format!("{}_", input);
        (style, text)
    };

    let paragraph = Paragraph::new(text).style(style);
    f.render_widget(paragraph, area);
}

/// Render the main content area when in CommandBar state
pub fn render_main_content(f: &mut Frame, area: Rect, _error: Option<&str>) {
    let title = " YouTube Transcript TUI ";

    let help_text = vec![
        Line::from(""),
        Line::from("Available Commands:"),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "/search ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("<query>"),
            Span::raw("       Search YouTube videos"),
        ]),
        Line::from(vec![
            Span::styled(
                "/channel ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("<id> [limit]"),
            Span::raw("   Browse channel (default limit: 10)"),
        ]),
        Line::from(vec![
            Span::styled(
                "/list",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("                 Show cached transcripts"),
        ]),
        Line::from(vec![
            Span::styled(
                "/help",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("                 Show detailed help"),
        ]),
        Line::from(vec![
            Span::styled(
                "/batch",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("                Batch fetch from config.json"),
        ]),
        Line::from(vec![
            Span::styled(
                "/digest",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" all|interactive|force"),
            Span::raw("  Digest transcripts (uses llm config)"),
        ]),
        Line::from(vec![
            Span::styled(
                "/summary",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" [YYYY-MM-DD]"),
            Span::raw("    Generate daily entity summary"),
        ]),
        Line::from(vec![
            Span::styled(
                "/generate",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" daily|all [date]"),
            Span::raw("  Generate HTML reports"),
        ]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "Examples:",
            Style::default().add_modifier(Modifier::BOLD),
        )]),
        Line::from("  /search rust programming tutorial"),
        Line::from("  /channel @mkbhd 25"),
        Line::from("  /channel UCxxxxxx"),
        Line::from("  /list"),
        Line::from(""),
        Line::from(vec![
            Span::raw("Type a command in the bar below and press "),
            Span::styled("Enter", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(" to execute."),
        ]),
        Line::from(vec![
            Span::raw("Press "),
            Span::styled("q", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(" to quit."),
        ]),
    ];

    let block = Block::default().title(title).borders(Borders::ALL);

    let paragraph = Paragraph::new(help_text)
        .block(block)
        .alignment(Alignment::Left);

    f.render_widget(paragraph, area);
}

/// Render the help screen
pub fn render_help(f: &mut Frame, area: Rect) {
    let help_content = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "YouTube Transcript TUI - Help",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "COMMANDS",
            Style::default().add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/search <query>",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Search for YouTube videos by keyword"),
        Line::from("  Example: /search rust programming"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/channel <identifier> [limit]",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Browse videos from a channel"),
        Line::from("  - identifier: Channel handle (@username), URL, or ID (UCxxxxxx)"),
        Line::from("  - limit: Number of videos to fetch (1-100, default: 10)"),
        Line::from("  Examples:"),
        Line::from("    /channel @mkbhd"),
        Line::from("    /channel @mkbhd 50"),
        Line::from("    /channel UCxxxxxx 25"),
        Line::from("    /channel youtube.com/@mkbhd"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/list",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Show cached transcripts from previous sessions"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/help",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Show this help screen"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/batch",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Batch fetch transcripts from channels in config.json"),
        Line::from("  - Processes all channels sequentially"),
        Line::from("  - Shows progress for each channel"),
        Line::from("  Example config.json:"),
        Line::from("    { \"channels\": ["),
        Line::from("      { \"identifier\": \"@mkbhd\", \"limit\": 10 },"),
        Line::from("      { \"identifier\": \"@ThePrimeagen\", \"limit\": 25 }"),
        Line::from("    ] }"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/digest <all|interactive|force>",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Generate LLM digests for cached transcripts"),
        Line::from("  - all: Process all pending transcripts (not yet digested)"),
        Line::from("  - interactive: Select transcripts to digest (pending only)"),
        Line::from("  - force: Select ANY transcript to re-digest (including successful)"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/summary [YYYY-MM-DD]",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Generate daily entity summary from digests"),
        Line::from("  - If no date provided, uses today"),
        Line::from("  - Aggregates extracted entities by mention count"),
        Line::from("  - Shows sentiment analysis and context"),
        Line::from("  Examples:"),
        Line::from("    /summary"),
        Line::from("    /summary 2025-01-15"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "/generate <daily|all> [date]",
            Style::default().fg(Color::Green),
        )]),
        Line::from("  Generate HTML reports in ./reports/ directory"),
        Line::from("  - daily [YYYY-MM-DD]: Single day report (default: today)"),
        Line::from("  - all: Generate reports for all available dates"),
        Line::from("  Reports include entity summary and full digests"),
        Line::from("  Examples:"),
        Line::from("    /generate daily"),
        Line::from("    /generate daily 2025-12-18"),
        Line::from("    /generate all"),
        Line::from(""),
        Line::from(vec![Span::styled(
            "KEYBINDINGS",
            Style::default().add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from("  q         - Quit application"),
        Line::from("  Esc       - Return to command bar"),
        Line::from("  ↑/↓ (j/k) - Navigate lists/scroll content"),
        Line::from("  Space     - Toggle selection (in search results)"),
        Line::from("  Enter     - Confirm/Submit"),
        Line::from("  [/]       - Switch transcripts (in multi-transcript view)"),
        Line::from(""),
        Line::from(vec![
            Span::raw("Press "),
            Span::styled("Esc", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(" to return to command bar"),
        ]),
    ];

    let block = Block::default().title(" Help ").borders(Borders::ALL);

    let paragraph = Paragraph::new(help_content)
        .block(block)
        .wrap(Wrap { trim: false });

    f.render_widget(paragraph, area);
}

/// Render the cache list screen
pub fn render_list_cache(
    f: &mut Frame,
    area: Rect,
    items: &[(String, String, String)],
    table_state: &mut ratatui::widgets::TableState,
) {
    if items.is_empty() {
        let content = vec![
            Line::from(""),
            Line::from("No cached transcripts found."),
            Line::from(""),
            Line::from("Cached transcripts will appear here after you fetch them."),
            Line::from(""),
            Line::from(vec![
                Span::raw("Press "),
                Span::styled("Esc", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(" to return to command bar"),
            ]),
        ];

        let block = Block::default()
            .title(" Cached Transcripts ")
            .borders(Borders::ALL)
            .padding(ratatui::widgets::Padding::uniform(1));

        let paragraph = Paragraph::new(content)
            .block(block)
            .wrap(Wrap { trim: false });

        f.render_widget(paragraph, area);
    } else {
        // Calculate available width for dynamic column sizing
        let available_width = area.width.saturating_sub(4); // Subtract borders and spacing

        // Dynamic column widths based on available space
        let id_width = 13; // Fixed for video IDs (11 chars + spacing)
        let channel_width = (available_width / 5).min(25); // ~20% of width, max 25
        let title_width = available_width.saturating_sub(id_width + channel_width + 4); // Remaining space

        // Build table rows - items are (video_id, title, channel)
        let rows: Vec<Row> = items
            .iter()
            .map(|(video_id, title, channel)| {
                // Truncate columns dynamically
                let id_display = if video_id.len() > 11 {
                    video_id[..11].to_string()
                } else {
                    video_id.clone()
                };

                let channel_max = (channel_width as usize).saturating_sub(1);
                let channel_display = if channel.len() > channel_max {
                    format!("{}...", &channel[..channel_max.saturating_sub(3)])
                } else {
                    channel.clone()
                };

                let title_max = (title_width as usize).saturating_sub(1);
                let title_display = if title.len() > title_max {
                    format!("{}...", &title[..title_max.saturating_sub(3)])
                } else {
                    title.clone()
                };

                Row::new(vec![
                    Cell::from(id_display).style(Style::default().fg(Color::Yellow)),
                    Cell::from(title_display).style(Style::default().fg(Color::White)),
                    Cell::from(channel_display).style(Style::default().fg(Color::Green)),
                ])
                .height(1)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(id_width),      // ID column
                Constraint::Length(title_width),   // TITLE column (most space)
                Constraint::Length(channel_width), // CHANNEL column
            ],
        )
        .header(
            Row::new(vec![
                Cell::from("ID").style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Cell::from("TITLE").style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Cell::from("CHANNEL").style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
            ])
            .height(1)
            .bottom_margin(1),
        )
        .block(
            Block::default()
                .title(" Cached Transcripts ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::White))
                .padding(ratatui::widgets::Padding::uniform(1)),
        )
        .column_spacing(1)
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        );

        f.render_stateful_widget(table, area, table_state);
    }
}
