# YouTube Transcript TUI

An interactive terminal user interface (TUI) for searching YouTube videos and fetching their transcripts. Built with Rust using Ratatui and the Elm Architecture pattern.

## Features

- 🔍 **Search YouTube** - Search for videos directly from the terminal
- 📋 **Multi-select videos** - Select multiple videos from search results
- 📝 **View transcripts** - Read transcripts with smooth scrolling
- 💾 **Auto-save with smart filenames** - Transcripts saved with video titles
- 🎯 **Keyboard-driven** - Fast navigation with vim-style keybindings
- 🔑 **YouTube Data API v3** - Uses official YouTube API with your API key

## Installation

### From Source

```bash
git clone <repository-url>
cd youtube-transcript
cargo build --release
```

The binary will be available at `target/release/youtube-transcript`.

You can also install it directly:

```bash
cargo install --path .
```

## Setup

### Get a YouTube API Key

1. Go to [Google Cloud Console](https://console.cloud.google.com/)
2. Create a new project (or select an existing one)
3. Enable "YouTube Data API v3"
4. Create credentials (API key)
5. Create a `.env` file in the project root (copy from `.env.example`):

```bash
cp .env.example .env
```

6. Add your API key to the `.env` file:

```
YOUTUBE_DATA_API_KEY=your-api-key-here
```

**Note**: The free tier provides 10,000 units/day. Each search costs 100 units, so you get approximately 100 searches per day.

## Usage

Run the application:

```bash
youtube-transcript
```

The TUI will launch with a command bar interface at the bottom.

### Commands

- `/search <query>` - Search for YouTube videos
- `/channel <identifier> [limit]` - Browse channel videos (default limit: 10)
  - Examples: `/channel @mkbhd`, `/channel @mkbhd 50`, `/channel UCxxxxxx 25`
- `/list` - Show cached transcripts
- `/batch` - Batch fetch from config.json (see Batch Processing section)
- `/help` - Show detailed help

### Batch Processing

Create a `config.json` file in the project root to configure batch operations:

```json
{
  "channels": [
    {
      "identifier": "@mkbhd",
      "limit": 10
    },
    {
      "identifier": "@ThePrimeagen",
      "limit": 25
    }
  ]
}
```

Then run `/batch` to fetch transcripts from all configured channels automatically. The application will:
- Process each channel sequentially
- Show progress for each channel
- Cache all transcripts to the database
- Return to the command bar when complete

Use `/list` after batch processing to view all cached transcripts.

## Workflow

### 1. Search for Videos

```
┌─ Search YouTube ────────────────────────────────────┐
│ Query: rust programming_                            │
└─────────────────────────────────────────────────────┘
[Enter: Search] [q: Quit]
```

- Type your search query
- Press **Enter** to search
- Press **Esc** to clear the query
- Press **q** to quit

### 2. Select Videos

```
┌─ Results (2 selected) ──────────────────────────────┐
│ [✓] Rust Tutorial for Beginners                    │
│     Programming with Mosh • 37:45 • 2.3M views     │
│ [ ] The Rust Programming Language                  │
│     MIT OpenCourseWare • 1:23:15 • 456K views      │
│ [✓] Learn Rust in One Video                        │
│     Derek Banas • 45:32 • 1.1M views               │
└─────────────────────────────────────────────────────┘
[Space: Select] [Enter: Fetch] [Esc: Back] [q: Quit]
```

- Use **↑/↓** or **j/k** to navigate
- Press **Space** to toggle video selection (checkbox)
- Press **Enter** to fetch selected transcripts
- Press **Esc** to go back to search

### 3. Loading Progress

```
┌─ Loading ───────────────────────────────────────────┐
│                                                     │
│     Fetching 2 transcript(s)... (1/2)              │
│     ████████████████████░░░░░░░░                   │
│                                                     │
└─────────────────────────────────────────────────────┘
```

Watch the progress as transcripts are fetched.

### 4. View Transcript

```
┌─ Rust Tutorial for Beginners ──────────────────────┐
│ Programming with Mosh • 37:45                      │
│────────────────────────────────────────────────────│
│                                                     │
│ In this tutorial, we'll cover the basics of        │
│ Rust programming. Let's start with variables       │
│ and data types...                                  │
│                                                     │
│ [Line 1 of 892]                                    │
└─────────────────────────────────────────────────────┘
[↑/↓: Scroll] [e: Export] [Esc: Back] [q: Quit]
```

- Use **↑/↓** or **j/k** to scroll line by line
- Use **PageUp/PageDown** to scroll by pages
- Press **g** to jump to top
- Press **G** to jump to bottom
- Press **e** to export to file
- Press **Esc** to go back to search results

## Keyboard Controls

### Global
- **q** - Quit application
- **Esc** - Go back / Clear input
- **Ctrl+C** - Force quit

### Search Input
- **Type** - Enter search query
- **Enter** - Submit search
- **Backspace** - Delete character

### Search Results
- **↑/↓** or **j/k** - Navigate list
- **Space** - Toggle video selection
- **Enter** - Fetch selected transcripts

### Transcript View
- **↑/↓** or **j/k** - Scroll line by line
- **PageUp/PageDown** - Scroll by page
- **g** - Jump to top
- **G** - Jump to bottom
- **e** - Export transcript (coming soon)

## Transcripts Directory

Transcripts are automatically saved to the `transcripts/` directory with filenames based on video titles:

```
transcripts/
├── Rust_Tutorial_for_Beginners.txt
├── The_Rust_Programming_Language.txt
└── Learn_Rust_in_One_Video.txt
```

Filenames are sanitized for cross-platform compatibility:
- Spaces → underscores
- Special characters removed
- Limited to 200 characters
- Falls back to video ID if title unavailable

## How It Works

### Architecture

Built using **The Elm Architecture (TEA)** pattern:
- **Model** - AppState enum representing all UI states
- **Update** - Message-based state transitions
- **View** - Pure rendering functions with Ratatui

### APIs Used

- **YouTube Data API v3** - Official YouTube search API (requires API key)
- **yt-transcript-rs** - Transcript fetching

The YouTube Data API provides reliable and accurate search results directly from Google's official API.

## Dependencies

- **ratatui** (0.29) - Terminal UI framework
- **crossterm** (0.28) - Cross-platform terminal manipulation
- **reqwest** (0.11) - HTTP client for YouTube Data API
- **yt-transcript-rs** (0.1) - YouTube transcript fetching
- **tokio** (1.35) - Async runtime
- **anyhow** (1.0) - Error handling
- **serde** / **serde_json** - JSON parsing
- **url** / **urlencoding** - URL handling and encoding

## Development

The old CLI version is preserved in `src/main_cli_backup.rs` for reference.

### Project Structure

```
src/
├── main.rs                   # Event loop, terminal initialization
├── app.rs                    # State machine, message handling
├── events.rs                 # Keyboard event mapping
├── ui/
│   ├── mod.rs                # Main render coordinator
│   ├── search_view.rs        # Search UI components
│   ├── transcript_view.rs    # Transcript viewer
│   └── status_bar.rs         # Dynamic keybinding hints
├── models/
│   ├── state.rs              # AppState enum
│   ├── search.rs             # SearchResult struct
│   └── transcript.rs         # EnhancedTranscript with search
├── services/
│   ├── youtube.rs            # YouTube Data API v3 search client
│   └── transcript.rs         # Transcript fetching service
└── export.rs                 # File export with sanitization
```

### Build from Source

```bash
# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Run without installing
cargo run

# Run tests (when implemented)
cargo test
```

## Roadmap

### Completed ✅
- ✅ YouTube search with Invidious
- ✅ Multi-select video results
- ✅ Batch transcript fetching
- ✅ Loading state with progress
- ✅ Transcript viewer with scrolling
- ✅ Vim-style keybindings

### Planned 🚧
- 🚧 In-transcript search and highlighting
- 🚧 Export functionality (full and filtered)
- 🚧 Configuration file support
- 🚧 Language selection
- 🚧 Playlist support
- 🚧 Multiple transcript windows
- 🚧 Copy to clipboard
- 🚧 Theme customization

## Troubleshooting

### "YOUTUBE_DATA_API_KEY environment variable not set"
- You need to set up a YouTube Data API key (see Setup section above)
- Make sure you've created a `.env` file with: `YOUTUBE_DATA_API_KEY=your-key`
- Alternatively, export the environment variable: `export YOUTUBE_DATA_API_KEY='your-key'`

### "Search failed: Failed to search YouTube"
- Check that your API key is valid and hasn't been restricted
- You may have hit the daily quota limit (10,000 units/day)
- Verify the YouTube Data API v3 is enabled in your Google Cloud project

### "Failed to fetch transcript"
- Video may not have transcripts available
- Try searching for another video
- Some videos have transcripts disabled

### Terminal UI issues
- Ensure your terminal supports unicode and colors
- Try resizing your terminal window
- Update your terminal emulator if rendering is broken

## License

[Your License Here]

## Contributing

Contributions welcome! Areas that need help:
- Export functionality implementation
- In-transcript search and highlighting
- Error handling improvements
- Testing coverage
- UI/UX enhancements

Please submit issues or pull requests on GitHub.

## Acknowledgments

- Built with [Ratatui](https://ratatui.rs/) - Rust TUI framework
- Uses [YouTube Data API v3](https://developers.google.com/youtube/v3) - Official YouTube API
- Powered by [yt-transcript-rs](https://docs.rs/yt-transcript-rs/) - Transcript fetching

---

**Previous CLI Version**: The old command-line interface is preserved in `src/main_cli_backup.rs` for reference. The new default is the interactive TUI.
