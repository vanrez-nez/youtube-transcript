// Enhanced transcript with search capabilities

use std::collections::HashSet;

#[derive(Debug, Clone)]
#[allow(dead_code)] // Some fields will be used in search/export phases
pub struct EnhancedTranscript {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub upload_date: Option<String>,
    pub cached_at: Option<i64>,
    pub text: String,
    pub lines: Vec<String>,
    pub search_matches: Vec<LineMatch>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // Will be used in search phase
pub struct LineMatch {
    pub line_index: usize,
    pub char_start: usize,
    pub char_end: usize,
}

#[allow(dead_code)] // Some methods planned for search phase
impl EnhancedTranscript {
    pub fn new(
        video_id: String,
        title: String,
        channel: String,
        text: String,
        upload_date: Option<String>,
    ) -> Self {
        let lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();

        Self {
            video_id,
            title,
            channel,
            upload_date,
            cached_at: None,
            text,
            lines,
            search_matches: Vec::new(),
        }
    }

    pub fn search(&mut self, query: &str) {
        self.search_matches.clear();

        if query.is_empty() {
            return;
        }

        let query_lower = query.to_lowercase();

        for (line_index, line) in self.lines.iter().enumerate() {
            let line_lower = line.to_lowercase();
            let mut start = 0;

            while let Some(pos) = line_lower[start..].find(&query_lower) {
                let actual_pos = start + pos;
                self.search_matches.push(LineMatch {
                    line_index,
                    char_start: actual_pos,
                    char_end: actual_pos + query.len(),
                });
                start = actual_pos + 1;
            }
        }
    }

    pub fn get_filtered_lines(&self) -> Vec<usize> {
        self.search_matches
            .iter()
            .map(|m| m.line_index)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn match_count(&self) -> usize {
        self.search_matches.len()
    }
}
