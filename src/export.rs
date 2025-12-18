// Export functionality with filename sanitization
// Reused from original main.rs

use crate::models::transcript::EnhancedTranscript;
use anyhow::{Context, Result};
use std::path::PathBuf;

#[allow(dead_code)] // Will be used in export phase
pub fn sanitize_filename(title: &str) -> String {
    // Replace spaces with underscores and filter out special characters
    let sanitized = title
        .replace(' ', "_")
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .collect::<String>();

    // Trim leading/trailing underscores and limit length
    let trimmed = sanitized.trim_matches('_');
    let max_len = 200;

    if trimmed.len() > max_len {
        trimmed[..max_len].trim_end_matches('_').to_string()
    } else {
        trimmed.to_string()
    }
}

#[allow(dead_code)] // Will be used in export phase
pub fn generate_filename(transcript: &EnhancedTranscript) -> String {
    let sanitized = sanitize_filename(&transcript.title);
    if sanitized.is_empty() {
        format!("{}_transcript.txt", transcript.video_id)
    } else {
        format!("{}.txt", sanitized)
    }
}

#[allow(dead_code)] // Will be used in export phase
pub fn export_transcript(
    transcript: &EnhancedTranscript,
    output_dir: &PathBuf,
    filtered_only: bool,
) -> Result<PathBuf> {
    std::fs::create_dir_all(output_dir)?;

    let filename = generate_filename(transcript);
    let path = output_dir.join(filename);

    let content = if filtered_only && !transcript.search_matches.is_empty() {
        let filtered_line_indices = transcript.get_filtered_lines();
        transcript
            .lines
            .iter()
            .enumerate()
            .filter(|(i, _)| filtered_line_indices.contains(i))
            .map(|(_, line)| line.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        transcript.text.clone()
    };

    std::fs::write(&path, content)
        .context(format!("Failed to write to file: {}", path.display()))?;

    Ok(path)
}
