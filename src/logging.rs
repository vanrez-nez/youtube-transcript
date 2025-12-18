// Logging configuration
// Outputs logs to ./logs directory with daily rotation

use anyhow::Result;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Guard that must be kept alive for the logging thread to continue working
pub struct LogGuard {
    _guard: tracing_appender::non_blocking::WorkerGuard,
}

pub fn init() -> Result<LogGuard> {
    // Create logs directory if it doesn't exist
    std::fs::create_dir_all("./logs")?;

    // File appender with daily rotation
    let file_appender = tracing_appender::rolling::daily("./logs", "youtube-transcript.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    // Build the subscriber with both file and stdout
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(
            fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false) // No ANSI codes in log files
                .with_target(true)
                .with_thread_ids(true)
                .with_line_number(true),
        )
        .init();

    tracing::info!("Logging initialized - writing to ./logs/youtube-transcript.log");

    Ok(LogGuard { _guard: guard })
}
