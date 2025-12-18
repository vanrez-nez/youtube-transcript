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
}

pub struct CommandParser;

impl CommandParser {
    pub fn parse(input: &str) -> Result<Command> {
        let input = input.trim();

        // Must start with /
        if !input.starts_with('/') {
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
}
