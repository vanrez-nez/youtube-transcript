// Search result data model from YouTube Data API v3

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub duration: u32, // in seconds
    pub view_count: u64,
    pub published_date: String,
}

impl SearchResult {
    pub fn format_duration(&self) -> String {
        let hours = self.duration / 3600;
        let minutes = (self.duration % 3600) / 60;
        let seconds = self.duration % 60;

        if hours > 0 {
            format!("{}:{:02}:{:02}", hours, minutes, seconds)
        } else {
            format!("{}:{:02}", minutes, seconds)
        }
    }

    pub fn format_views(&self) -> String {
        if self.view_count >= 1_000_000 {
            format!("{:.1}M views", self.view_count as f64 / 1_000_000.0)
        } else if self.view_count >= 1_000 {
            format!("{:.1}K views", self.view_count as f64 / 1_000.0)
        } else {
            format!("{} views", self.view_count)
        }
    }
}
