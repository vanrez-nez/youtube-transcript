// Command parser for command bar interface
// Parses commands like /search, /channel, /list, /help

use anyhow::{anyhow, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Search { query: String },
    Channel { identifier: String, limit: usize },
    List,
    Help,
    Batch,
    Digest { mode: DigestMode },
    Summary { date: Option<String> },
    Report { mode: GenerateMode },
    Migrate,
    Export { mode: ExportMode },
}

#[derive(Debug, Clone, PartialEq)]
pub enum DigestMode {
    All,
    Interactive,
    Force,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GenerateMode {
    Daily { date: Option<String> },
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportMode {
    Daily { date: Option<String> },
    Weekly { date: Option<String> },  // Week containing this date
    Monthly { date: Option<String> }, // Month containing this date
    All,
}

pub struct CommandParser;

impl CommandParser {
    /// Returns all available commands with their syntax
    pub fn all_commands() -> Vec<(&'static str, &'static str)> {
        vec![
            ("/search <query>", "Search for videos"),
            ("/channel <identifier> [limit]", "Fetch videos from channel"),
            ("/list", "List cached videos"),
            ("/help", "Show help"),
            ("/batch", "Batch process videos"),
            ("/digest <all|interactive|force>", "Generate digests"),
            ("/summary [date]", "View daily summary"),
            ("/report <daily|all> [date]", "Generate reports"),
            ("/migrate", "Migrate date formats"),
            (
                "/export [daily|weekly|monthly|all] [date]",
                "Export digests",
            ),
        ]
    }

    /// Filter commands based on partial input
    pub fn suggest_commands(input: &str) -> Vec<String> {
        if !input.starts_with('/') {
            return vec![];
        }

        let query = input[1..].to_lowercase();
        Self::all_commands()
            .into_iter()
            .filter(|(cmd, _)| cmd[1..].starts_with(&query))
            .map(|(cmd, desc)| format!("{} - {}", cmd, desc))
            .collect()
    }

    pub fn parse(input: &str) -> Result<Command> {
        let input = input.trim();

        // Must start with /
        if !input.starts_with('/') && !input.starts_with('\\') {
            return Err(anyhow!("Commands must start with /"));
        }

        let parts: Vec<&str> = input[1..].split_whitespace().collect();

        if parts.is_empty() {
            return Err(anyhow!("Empty command"));
        }

        match parts[0] {
            "search" => {
                if parts.len() < 2 {
                    return Err(anyhow!("Usage: /search <query>"));
                }
                let query = parts[1..].join(" ");
                Ok(Command::Search { query })
            }
            "channel" => {
                if parts.len() < 2 {
                    return Err(anyhow!("Usage: /channel <identifier> [limit]"));
                }
                let identifier = parts[1].to_string();
                let limit = if parts.len() > 2 {
                    parts[2]
                        .parse::<usize>()
                        .map_err(|_| anyhow!("Invalid limit: must be a number"))?
                } else {
                    10 // Default limit
                };

                // Validate limit range
                if limit == 0 || limit > 100 {
                    return Err(anyhow!("Limit must be between 1 and 100"));
                }

                Ok(Command::Channel { identifier, limit })
            }
            "list" => {
                if parts.len() > 1 {
                    return Err(anyhow!("Usage: /list (no arguments)"));
                }
                Ok(Command::List)
            }
            "help" => {
                if parts.len() > 1 {
                    return Err(anyhow!("Usage: /help (no arguments)"));
                }
                Ok(Command::Help)
            }
            "batch" => {
                if parts.len() > 1 {
                    return Err(anyhow!("Usage: /batch (no arguments)"));
                }
                Ok(Command::Batch)
            }
            "digest" => {
                if parts.len() != 2 {
                    return Err(anyhow!("Usage: /digest <all|interactive|force>"));
                }
                let mode = match parts[1] {
                    "all" => DigestMode::All,
                    "interactive" => DigestMode::Interactive,
                    "force" => DigestMode::Force,
                    _ => return Err(anyhow!("Usage: /digest <all|interactive|force>")),
                };
                Ok(Command::Digest { mode })
            }
            "summary" => {
                // /summary [YYYY-MM-DD]
                // If no date provided, use today
                let date = if parts.len() > 1 {
                    Some(parts[1].to_string())
                } else {
                    None
                };
                Ok(Command::Summary { date })
            }
            "report" => {
                if parts.len() < 2 {
                    return Err(anyhow!("Usage: /report <daily|all> [date]"));
                }
                let mode = match parts[1] {
                    "daily" => {
                        let date = if parts.len() > 2 {
                            Some(parts[2].to_string())
                        } else {
                            None
                        };
                        GenerateMode::Daily { date }
                    }
                    "all" => {
                        if parts.len() > 2 {
                            return Err(anyhow!("Usage: /report all (no date argument)"));
                        }
                        GenerateMode::All
                    }
                    _ => return Err(anyhow!("Usage: /report <daily|all> [date]")),
                };
                Ok(Command::Report { mode })
            }
            "migrate" => {
                if parts.len() > 1 {
                    return Err(anyhow!("Usage: /migrate (no arguments)"));
                }
                Ok(Command::Migrate)
            }
            "export" => {
                // /export [daily|weekly|monthly|all] [date]
                // Default to 'all' if no mode specified
                let mode = if parts.len() < 2 {
                    ExportMode::All
                } else {
                    match parts[1] {
                        "daily" => {
                            let date = if parts.len() > 2 {
                                Some(parts[2].to_string())
                            } else {
                                None
                            };
                            ExportMode::Daily { date }
                        }
                        "weekly" => {
                            let date = if parts.len() > 2 {
                                Some(parts[2].to_string())
                            } else {
                                None
                            };
                            ExportMode::Weekly { date }
                        }
                        "monthly" => {
                            let date = if parts.len() > 2 {
                                Some(parts[2].to_string())
                            } else {
                                None
                            };
                            ExportMode::Monthly { date }
                        }
                        "all" => {
                            if parts.len() > 2 {
                                return Err(anyhow!("Usage: /export all (no date argument)"));
                            }
                            ExportMode::All
                        }
                        _ => {
                            return Err(anyhow!("Usage: /export [daily|weekly|monthly|all] [date]"))
                        }
                    }
                };
                Ok(Command::Export { mode })
            }
            cmd => Err(anyhow!(
                "Unknown command: /{}. Type /help for available commands.",
                cmd
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_command() {
        let result = CommandParser::parse("/search rust tutorial");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Search {
                query: "rust tutorial".to_string()
            }
        );
    }

    #[test]
    fn test_search_command_multiword() {
        let result = CommandParser::parse("/search advanced rust programming patterns");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Search {
                query: "advanced rust programming patterns".to_string()
            }
        );
    }

    #[test]
    fn test_search_no_query() {
        let result = CommandParser::parse("/search");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Usage: /search <query>");
    }

    #[test]
    fn test_channel_with_default_limit() {
        let result = CommandParser::parse("/channel @mkbhd");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Channel {
                identifier: "@mkbhd".to_string(),
                limit: 10
            }
        );
    }

    #[test]
    fn test_channel_with_custom_limit() {
        let result = CommandParser::parse("/channel @mkbhd 25");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Channel {
                identifier: "@mkbhd".to_string(),
                limit: 25
            }
        );
    }

    #[test]
    fn test_channel_with_url() {
        let result = CommandParser::parse("/channel youtube.com/@mkbhd 50");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Channel {
                identifier: "youtube.com/@mkbhd".to_string(),
                limit: 50
            }
        );
    }

    #[test]
    fn test_channel_no_identifier() {
        let result = CommandParser::parse("/channel");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Usage: /channel <identifier> [limit]"
        );
    }

    #[test]
    fn test_channel_invalid_limit() {
        let result = CommandParser::parse("/channel @mkbhd abc");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Invalid limit: must be a number"
        );
    }

    #[test]
    fn test_channel_limit_too_low() {
        let result = CommandParser::parse("/channel @mkbhd 0");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Limit must be between 1 and 100"
        );
    }

    #[test]
    fn test_channel_limit_too_high() {
        let result = CommandParser::parse("/channel @mkbhd 101");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Limit must be between 1 and 100"
        );
    }

    #[test]
    fn test_list_command() {
        let result = CommandParser::parse("/list");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Command::List);
    }

    #[test]
    fn test_list_with_args() {
        let result = CommandParser::parse("/list something");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Usage: /list (no arguments)"
        );
    }

    #[test]
    fn test_help_command() {
        let result = CommandParser::parse("/help");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Command::Help);
    }

    #[test]
    fn test_help_with_args() {
        let result = CommandParser::parse("/help me");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Usage: /help (no arguments)"
        );
    }

    #[test]
    fn test_unknown_command() {
        let result = CommandParser::parse("/unknown");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Unknown command: /unknown. Type /help for available commands."
        );
    }

    #[test]
    fn test_no_slash_prefix() {
        let result = CommandParser::parse("search rust");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Commands must start with /"
        );
    }

    #[test]
    fn test_empty_command() {
        let result = CommandParser::parse("/");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Empty command");
    }

    #[test]
    fn test_whitespace_handling() {
        let result = CommandParser::parse("  /search   rust   tutorial  ");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Search {
                query: "rust tutorial".to_string()
            }
        );
    }

    #[test]
    fn test_batch_command() {
        let result = CommandParser::parse("/batch");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Command::Batch);
    }

    #[test]
    fn test_batch_with_args() {
        let result = CommandParser::parse("/batch something");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Usage: /batch (no arguments)"
        );
    }

    #[test]
    fn test_digest_all() {
        let result = CommandParser::parse("/digest all");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Digest {
                mode: DigestMode::All
            }
        );
    }

    #[test]
    fn test_digest_interactive() {
        let result = CommandParser::parse("/digest interactive");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Digest {
                mode: DigestMode::Interactive
            }
        );
    }

    #[test]
    fn test_digest_usage_error() {
        let result = CommandParser::parse("/digest");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Usage: /digest <all|interactive|force>"
        );
    }

    #[test]
    fn test_digest_force() {
        let result = CommandParser::parse("/digest force");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Digest {
                mode: DigestMode::Force
            }
        );
    }

    #[test]
    fn test_summary_default() {
        let result = CommandParser::parse("/summary");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Command::Summary { date: None });
    }

    #[test]
    fn test_summary_with_date() {
        let result = CommandParser::parse("/summary 2025-01-15");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Summary {
                date: Some("2025-01-15".to_string())
            }
        );
    }

    #[test]
    fn test_report_daily_default() {
        let result = CommandParser::parse("/report daily");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Report {
                mode: GenerateMode::Daily { date: None }
            }
        );
    }

    #[test]
    fn test_report_daily_with_date() {
        let result = CommandParser::parse("/report daily 2025-12-18");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Report {
                mode: GenerateMode::Daily {
                    date: Some("2025-12-18".to_string())
                }
            }
        );
    }

    #[test]
    fn test_report_all() {
        let result = CommandParser::parse("/report all");
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            Command::Report {
                mode: GenerateMode::All
            }
        );
    }

    #[test]
    fn test_report_usage_error() {
        let result = CommandParser::parse("/report");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "Usage: /report <daily|all> [date]"
        );
    }
}
