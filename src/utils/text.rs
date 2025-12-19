// Text utility functions for cleaning and processing strings

use regex::Regex;
use std::sync::OnceLock;

/// Get a compiled regex for matching emoji/emoticons
fn emoji_regex() -> &'static Regex {
    static EMOJI_REGEX: OnceLock<Regex> = OnceLock::new();
    EMOJI_REGEX.get_or_init(|| {
        // Comprehensive emoji pattern covering most Unicode emoji ranges
        let pattern = r"[\u{1F600}-\u{1F64F}|\u{1F300}-\u{1F5FF}|\u{1F680}-\u{1F6FF}|\u{1F1E0}-\u{1F1FF}|\u{2600}-\u{26FF}|\u{2700}-\u{27BF}|\u{1F900}-\u{1F9FF}|\u{1F018}-\u{1F270}|\u{238C}-\u{2454}|\u{20D0}-\u{20FF}|\u{FE00}-\u{FE0F}|\u{1F004}|\u{1F0CF}|\u{1F170}-\u{1F251}]+";
        Regex::new(pattern).expect("Invalid emoji regex pattern")
    })
}

/// Remove all emoji/emoticons from a string and trim extra whitespace
pub fn strip_emoticons(text: &str) -> String {
    let regex = emoji_regex();
    let cleaned = regex.replace_all(text, "");

    // Trim and normalize whitespace (replace multiple spaces with single space)
    cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_emoticons() {
        assert_eq!(strip_emoticons("Hello 😀 World"), "Hello World");
        assert_eq!(strip_emoticons("😀😁😂 Test"), "Test");
        assert_eq!(strip_emoticons("Test 🚀 Channel 🎉"), "Test Channel");
        assert_eq!(strip_emoticons("Normal Text"), "Normal Text");
        assert_eq!(strip_emoticons("  Extra   Spaces  "), "Extra Spaces");
        assert_eq!(strip_emoticons("🔥 Hot 🔥 Content 🔥"), "Hot Content");
    }

    #[test]
    fn test_various_emoji_ranges() {
        // Emoticons
        assert_eq!(strip_emoticons("Happy 😊 Face"), "Happy Face");

        // Symbols
        assert_eq!(strip_emoticons("Fire 🔥 Symbol"), "Fire Symbol");

        // Transport
        assert_eq!(strip_emoticons("Rocket 🚀 Ship"), "Rocket Ship");

        // Flags (regional indicators)
        assert_eq!(strip_emoticons("USA 🇺🇸 Flag"), "USA Flag");

        // Food & drink
        assert_eq!(strip_emoticons("Pizza 🍕 Time"), "Pizza Time");
    }
}
