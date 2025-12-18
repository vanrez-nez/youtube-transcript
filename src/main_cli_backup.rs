use anyhow::{Context, Result};
use clap::Parser;
use regex::Regex;
use std::path::PathBuf;
use yt_transcript_rs::YouTubeTranscriptApi;

#[derive(Parser, Debug)]
#[command(name = "youtube-transcript")]
#[command(about = "Fetch transcripts from YouTube videos", long_about = None)]
struct Args {
    /// YouTube video URLs or video IDs
    #[arg(required = true)]
    videos: Vec<String>,

    /// Preferred transcript language codes (can specify multiple)
    #[arg(short, long, default_values_t = vec!["en".to_string()])]
    lang: Vec<String>,

    /// Print to stdout instead of saving to file
    #[arg(short = 's', long)]
    stdout: bool,

    /// Output file path (for single video)
    #[arg(short, long, conflicts_with = "output_dir", conflicts_with = "stdout")]
    output: Option<PathBuf>,

    /// Output directory (creates separate files for each video)
    #[arg(short = 'd', long, conflicts_with = "stdout")]
    output_dir: Option<PathBuf>,

    /// List available languages for the video(s)
    #[arg(short = 'L', long)]
    list_languages: bool,

    /// Enable verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Debug)]
struct VideoTranscript {
    video_id: String,
    title: Option<String>,
    text: String,
}

#[derive(Debug)]
enum OutputMode {
    Stdout,
    SingleFile(PathBuf),
    Directory(PathBuf),
}

fn extract_video_id(input: &str) -> Result<String> {
    // If it's already just a video ID (11 characters, alphanumeric + - and _)
    if input.len() == 11 && input.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
        return Ok(input.to_string());
    }

    // Regex patterns for different URL formats
    let patterns = vec![
        r"(?:youtube\.com/watch\?v=)([a-zA-Z0-9_-]{11})",
        r"(?:youtu.be/)([a-zA-Z0-9_-]{11})",
        r"(?:youtube\.com/embed/)([a-zA-Z0-9_-]{11})",
        r"(?:youtube\.com/v/)([a-zA-Z0-9_-]{11})",
    ];

    for pattern in patterns {
        let re = Regex::new(pattern).unwrap();
        if let Some(caps) = re.captures(input) {
            return Ok(caps[1].to_string());
        }
    }

    anyhow::bail!("Could not extract video ID from: {}", input)
}

fn sanitize_filename(title: &str) -> String {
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

fn generate_filename(video_id: &str, title: Option<&str>) -> String {
    match title {
        Some(t) if !t.is_empty() => {
            let sanitized = sanitize_filename(t);
            if sanitized.is_empty() {
                format!("{}_transcript.txt", video_id)
            } else {
                format!("{}.txt", sanitized)
            }
        }
        _ => format!("{}_transcript.txt", video_id),
    }
}

fn determine_output_mode(args: &Args) -> OutputMode {
    if args.stdout {
        OutputMode::Stdout
    } else if let Some(file) = &args.output {
        OutputMode::SingleFile(file.clone())
    } else if let Some(dir) = &args.output_dir {
        OutputMode::Directory(dir.clone())
    } else {
        // Default: save to transcripts/ directory
        OutputMode::Directory(PathBuf::from("transcripts"))
    }
}

async fn fetch_video_metadata(api: &YouTubeTranscriptApi, video_id: &str) -> Option<String> {
    match api.fetch_video_details(video_id).await {
        Ok(details) => Some(details.title),
        Err(_) => None,
    }
}

async fn list_languages(api: &YouTubeTranscriptApi, video_id: &str, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("Fetching available languages for {}...", video_id);
    }

    let transcript_list = api
        .list_transcripts(video_id)
        .await
        .context(format!("Failed to list transcripts for {}", video_id))?;

    println!("Available languages for {}:", video_id);
    for transcript in transcript_list.transcripts() {
        let auto_tag = if transcript.is_generated() {
            " (auto-generated)"
        } else {
            ""
        };
        println!("  - {} ({}){}", transcript.language(), transcript.language_code(), auto_tag);
    }

    Ok(())
}

async fn fetch_transcript_for_video(
    api: &YouTubeTranscriptApi,
    video_id: &str,
    lang: &[String],
    verbose: bool,
) -> Result<VideoTranscript> {
    // Fetch metadata first to get title
    if verbose {
        eprintln!("Fetching metadata for {}...", video_id);
    }

    let title = fetch_video_metadata(api, video_id).await;

    if verbose {
        match &title {
            Some(t) => eprintln!("Video title: {}", t),
            None => eprintln!("Could not fetch title, will use video ID"),
        }
    }

    // Fetch transcript
    if verbose {
        eprintln!("Fetching transcript for {} in languages: {:?}...", video_id, lang);
    }

    let lang_refs: Vec<&str> = lang.iter().map(|s| s.as_str()).collect();
    let transcript = api
        .fetch_transcript(video_id, &lang_refs, false)
        .await
        .context(format!("Failed to fetch transcript for {}", video_id))?;

    let text = transcript.text();

    if verbose {
        eprintln!("Successfully fetched transcript ({} characters)", text.len());
    }

    Ok(VideoTranscript {
        video_id: video_id.to_string(),
        title,
        text,
    })
}

fn write_to_file(content: &str, path: &PathBuf) -> Result<()> {
    std::fs::write(path, content)
        .context(format!("Failed to write to file: {}", path.display()))?;
    Ok(())
}

fn handle_output(transcripts: &[VideoTranscript], mode: &OutputMode, verbose: bool) -> Result<()> {
    match mode {
        OutputMode::Stdout => {
            // Print to stdout
            for (i, vt) in transcripts.iter().enumerate() {
                if transcripts.len() > 1 && verbose {
                    println!("=== {} ===\n", vt.title.as_deref().unwrap_or(&vt.video_id));
                }
                println!("{}", vt.text);
                if i < transcripts.len() - 1 {
                    println!("\n---\n");
                }
            }
        }
        OutputMode::SingleFile(path) => {
            // Single file output
            if transcripts.len() == 1 {
                write_to_file(&transcripts[0].text, path)?;
                if verbose {
                    eprintln!("Wrote transcript to: {}", path.display());
                }
            } else {
                // Concatenate all transcripts
                let combined = transcripts
                    .iter()
                    .map(|vt| {
                        let title = vt.title.as_deref().unwrap_or(&vt.video_id);
                        format!("=== {} ===\n\n{}", title, vt.text)
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                write_to_file(&combined, path)?;
                if verbose {
                    eprintln!("Wrote {} transcripts to: {}", transcripts.len(), path.display());
                }
            }
        }
        OutputMode::Directory(dir) => {
            // Directory output
            std::fs::create_dir_all(dir)
                .context(format!("Failed to create directory: {}", dir.display()))?;

            if verbose && dir.to_str() == Some("transcripts") && transcripts.len() > 0 {
                eprintln!("Saving transcripts to: {}/", dir.display());
            }

            for vt in transcripts {
                let filename = generate_filename(&vt.video_id, vt.title.as_deref());
                let path = dir.join(&filename);
                write_to_file(&vt.text, &path)?;

                if verbose {
                    eprintln!("Wrote: {}", path.display());
                } else {
                    println!("Saved: {}", filename);
                }
            }
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    if args.verbose {
        eprintln!("Initializing YouTube Transcript API...");
    }

    // Initialize API
    let api = YouTubeTranscriptApi::new(None, None, None)?;

    // Extract video IDs
    let mut video_ids = Vec::new();
    for input in &args.videos {
        match extract_video_id(input) {
            Ok(id) => video_ids.push(id),
            Err(e) => {
                eprintln!("Error extracting video ID from '{}': {}", input, e);
                if !args.verbose {
                    continue;
                } else {
                    return Err(e);
                }
            }
        }
    }

    if video_ids.is_empty() {
        anyhow::bail!("No valid video IDs found");
    }

    // Handle --list-languages flag
    if args.list_languages {
        let num_videos = video_ids.len();
        for video_id in &video_ids {
            if let Err(e) = list_languages(&api, video_id, args.verbose).await {
                eprintln!("Error: {}", e);
            }
            if num_videos > 1 {
                println!();
            }
        }
        return Ok(());
    }

    // Fetch transcripts with metadata
    let mut transcripts: Vec<VideoTranscript> = Vec::new();
    for video_id in &video_ids {
        match fetch_transcript_for_video(&api, video_id, &args.lang, args.verbose).await {
            Ok(vt) => {
                transcripts.push(vt);
            }
            Err(e) => {
                eprintln!("Error fetching {}: {}", video_id, e);
                if args.verbose {
                    eprintln!("  Details: {:?}", e);
                }
            }
        }
    }

    if transcripts.is_empty() {
        anyhow::bail!("Failed to fetch any transcripts");
    }

    // Determine output mode and handle output
    let output_mode = determine_output_mode(&args);
    handle_output(&transcripts, &output_mode, args.verbose)?;

    Ok(())
}
