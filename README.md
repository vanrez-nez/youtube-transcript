# YouTube Transcript TUI

Terminal interface for fetching YouTube transcripts, generating AI digests, and tracking content insights.

## Quick Start

```bash
# 1. Clone and build
git clone <repo-url>
cd youtube-transcript
cargo build --release

# 2. Setup YouTube API key
cp .env.example .env
# Add your key to .env: YOUTUBE_DATA_API_KEY=your-key-here

# 3. Run
cargo run --release
```

Get API key: [Google Cloud Console](https://console.cloud.google.com/) → Enable "YouTube Data API v3" → Create credentials

## Commands

```
/search <query>                    Search YouTube videos
/channel <@handle|URL|ID> [limit]  Fetch channel videos (limit: 1-100)
/list                              Show cached transcripts
/batch                             Process channels from config.json
/digest <all|interactive|force>    Generate AI digests with LLM
/summary [YYYY-MM-DD]              View daily entity summary
/report <daily|all> [date]         Generate HTML reports
/export [daily|weekly|monthly|all] Export digests as markdown
/migrate                           Update transcript date formats
/help                              Show help
```

## Config

Edit `config.json` for batch processing and LLM settings:

```json
{
  "channels": [
    {"identifier": "@channel", "limit": 50}
  ],
  "llm": {
    "default_provider": "groq",
    "groq": {
      "model": "llama-3.3-70b-versatile",
      "max_tokens": 2000,
      "temperature": 0.3,
      "template": "digest.md"
    }
  }
}
```

## Features

- Search & fetch YouTube transcripts (cached in SQLite)
- Batch process multiple channels
- Generate AI-powered digests (OpenAI, Anthropic, Groq)
- Extract entities with sentiment analysis
- Create daily HTML reports with entity tracking
- Export digests in multiple formats

## Storage

- Transcripts: SQLite database in `~/.local/share/youtube-transcript/cache.db`
- Reports: `./reports/` directory
- Exports: `./exports/` directory
- Logs: `./logs/` directory
