use crate::models::search::SearchResult;
use crate::utils::text::strip_emoticons;
use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;
use tracing::{debug, error, info, warn};

/// Helper function to save API responses to JSON files for debugging
fn save_response_to_file(endpoint_type: &str, identifier: &str, json_text: &str) {
    use std::fs;
    use std::path::PathBuf;

    let output_dir = PathBuf::from("./req-outputs");
    if let Err(e) = fs::create_dir_all(&output_dir) {
        warn!("Failed to create req-outputs directory: {}", e);
        return;
    }

    let filename = format!("{}-{}.json", endpoint_type, identifier);
    let filepath = output_dir.join(filename);

    if let Err(e) = fs::write(&filepath, json_text) {
        warn!("Failed to write response to {}: {}", filepath.display(), e);
    } else {
        debug!("Saved API response to {}", filepath.display());
    }
}

pub struct YouTubeService {
    client: reqwest::Client,
    api_key: String,
}

#[derive(Debug, Deserialize)]
struct YouTubeSearchResponse {
    items: Vec<YouTubeSearchItem>,
}

#[derive(Debug, Deserialize)]
struct YouTubeSearchItem {
    id: VideoId,
    snippet: VideoSnippet,
}

#[derive(Debug, Deserialize)]
struct VideoId {
    #[serde(rename = "videoId")]
    video_id: String,
}

#[derive(Debug, Deserialize)]
struct VideoSnippet {
    title: String,
    #[serde(rename = "channelTitle")]
    channel_title: String,
    #[serde(rename = "publishedAt")]
    published_at: String,
}

// Additional API call to get video details (duration, views)
#[derive(Debug, Deserialize)]
struct VideoDetailsResponse {
    items: Vec<VideoDetailsItem>,
}

#[derive(Debug, Deserialize)]
struct VideoDetailsItem {
    id: String,
    #[serde(rename = "contentDetails")]
    content_details: ContentDetails,
    statistics: Statistics,
}

#[derive(Debug, Deserialize)]
struct ContentDetails {
    duration: String, // ISO 8601 format like "PT15M33S"
}

#[derive(Debug, Deserialize)]
struct Statistics {
    #[serde(rename = "viewCount")]
    view_count: String,
}

// Channel API response structures
#[derive(Debug, Deserialize)]
struct ChannelResponse {
    items: Vec<ChannelItem>,
}

#[derive(Debug, Deserialize)]
struct ChannelItem {
    #[allow(dead_code)]
    id: String,
    snippet: ChannelSnippet,
}

#[derive(Debug, Deserialize)]
struct ChannelSnippet {
    title: String,
}

// Channel ID-only response (when using part=id)
#[derive(Debug, Deserialize)]
struct ChannelIdResponse {
    items: Vec<ChannelIdItem>,
}

#[derive(Debug, Deserialize)]
struct ChannelIdItem {
    id: String,
}

// Channel uploads playlist response
#[derive(Debug, Deserialize)]
struct ChannelContentDetailsResponse {
    items: Vec<ChannelContentDetailsItem>,
}

#[derive(Debug, Deserialize)]
struct ChannelContentDetailsItem {
    #[serde(rename = "contentDetails")]
    content_details: ChannelContentDetails,
}

#[derive(Debug, Deserialize)]
struct ChannelContentDetails {
    #[serde(rename = "relatedPlaylists")]
    related_playlists: RelatedPlaylists,
}

#[derive(Debug, Deserialize)]
struct RelatedPlaylists {
    uploads: String,
}

// Playlist items response (used to reliably fetch uploads)
#[derive(Debug, Deserialize)]
struct PlaylistItemsResponse {
    items: Vec<PlaylistItem>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
    #[serde(rename = "pageInfo")]
    page_info: Option<PageInfo>,
}

#[derive(Debug, Deserialize)]
struct PlaylistItem {
    snippet: PlaylistItemSnippet,
}

#[derive(Debug, Deserialize)]
struct PlaylistItemSnippet {
    title: String,
    #[serde(rename = "channelTitle")]
    channel_title: String,
    #[serde(rename = "publishedAt")]
    published_at: String,
    #[serde(rename = "resourceId")]
    resource_id: PlaylistItemResourceId,
}

#[derive(Debug, Deserialize)]
struct PlaylistItemResourceId {
    #[serde(rename = "videoId")]
    video_id: String,
}

#[derive(Debug, Deserialize)]
struct PageInfo {
    #[serde(rename = "totalResults")]
    total_results: Option<u32>,
}

impl YouTubeService {
    pub fn new() -> Result<Self> {
        // Load .env file if it exists
        let _ = dotenv::dotenv();

        // Get API key from environment variable
        let api_key = std::env::var("YOUTUBE_DATA_API_KEY").map_err(|_| {
            anyhow::anyhow!(
                "YOUTUBE_DATA_API_KEY environment variable not set.\n\
                \n\
                To get an API key:\n\
                1. Go to https://console.cloud.google.com/\n\
                2. Create a new project (or select existing)\n\
                3. Enable 'YouTube Data API v3'\n\
                4. Create credentials (API key)\n\
                5. Add to .env file:\n\
                   YOUTUBE_DATA_API_KEY=your-api-key-here\n\
                \n\
                Free tier: 10,000 units/day (each search = 100 units = ~100 searches/day)"
            )
        })?;

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()?;

        Ok(Self { client, api_key })
    }

    pub async fn search(&self, query: &str) -> Result<Vec<SearchResult>> {
        debug!("Searching YouTube Data API for: {}", query);

        // Search for videos
        let search_url = format!(
            "https://www.googleapis.com/youtube/v3/search?part=snippet&type=video&maxResults=20&q={}&key={}",
            urlencoding::encode(query),
            self.api_key
        );

        let response_text = self
            .client
            .get(&search_url)
            .send()
            .await?
            .text()
            .await?;

        // Save response to file for debugging
        let safe_query = query.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        save_response_to_file("search", &safe_query, &response_text);

        let search_response: YouTubeSearchResponse = serde_json::from_str(&response_text)
            .map_err(|e| anyhow::anyhow!("Failed to parse search response: {}", e))?;

        if search_response.items.is_empty() {
            return Ok(Vec::new());
        }

        debug!("Found {} videos", search_response.items.len());

        // Get video IDs for details request
        let video_ids: Vec<String> = search_response
            .items
            .iter()
            .map(|item| item.id.video_id.clone())
            .collect();

        // Get video details (duration, views)
        let details_url = format!(
            "https://www.googleapis.com/youtube/v3/videos?part=contentDetails,statistics&id={}&key={}",
            video_ids.join(","),
            self.api_key
        );

        let response_text = self
            .client
            .get(&details_url)
            .send()
            .await?
            .text()
            .await?;

        // Save response to file for debugging
        let safe_query = query.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let identifier = format!("{}-details", safe_query);
        save_response_to_file("videos", &identifier, &response_text);

        let details_response: VideoDetailsResponse = serde_json::from_str(&response_text)
            .map_err(|e| anyhow::anyhow!("Failed to parse video details: {}", e))?;

        debug!("Got details for {} videos", details_response.items.len());

        // Combine search results with details
        let mut results = Vec::new();

        for (search_item, details_item) in search_response
            .items
            .iter()
            .zip(details_response.items.iter())
        {
            let duration = parse_iso8601_duration(&details_item.content_details.duration);
            let view_count = details_item
                .statistics
                .view_count
                .parse::<u64>()
                .unwrap_or(0);

            results.push(SearchResult {
                video_id: search_item.id.video_id.clone(),
                title: strip_emoticons(&search_item.snippet.title),
                channel: strip_emoticons(&search_item.snippet.channel_title),
                duration,
                view_count,
                published_date: format_published_date(&search_item.snippet.published_at),
            });
        }

        debug!("Successfully created {} SearchResults", results.len());

        Ok(results)
    }

    /// Resolve channel identifier (handle/URL/ID) to channel ID and title
    pub async fn resolve_channel(&self, input: &str) -> Result<(String, String)> {
        info!("Resolving channel from input: {}", input);
        let channel_id = self.extract_channel_id(input).await?;
        debug!("Extracted channel ID: {}", channel_id);

        // Get channel details
        let url = format!(
            "https://www.googleapis.com/youtube/v3/channels?part=snippet&id={}&key={}",
            channel_id, self.api_key
        );

        let response_text = self
            .client
            .get(&url)
            .send()
            .await?
            .text()
            .await?;

        // Save response to file for debugging
        save_response_to_file("channels", &channel_id, &response_text);

        let response: ChannelResponse = serde_json::from_str(&response_text)
            .map_err(|e| anyhow::anyhow!("Failed to parse channel response: {}", e))?;

        if response.items.is_empty() {
            return Err(anyhow::anyhow!("Channel not found"));
        }

        let item = &response.items[0];
        Ok((channel_id, strip_emoticons(&item.snippet.title)))
    }

    /// Extract channel ID from various input formats
    async fn extract_channel_id(&self, input: &str) -> Result<String> {
        let input = input.trim();
        debug!("Extracting channel ID from: {}", input);

        // Case 1: Already a channel ID (starts with UC and length 24)
        if input.starts_with("UC") && input.len() == 24 {
            debug!("Detected as channel ID");
            return Ok(input.to_string());
        }

        // Case 2: Handle (@username)
        if let Some(handle) = input.strip_prefix('@') {
            debug!("Detected as @handle");
            return self.lookup_channel_by_handle(handle).await;
        }

        // Case 3: URL parsing
        if input.contains("youtube.com") || input.contains("youtu.be") {
            debug!("Detected as URL, parsing...");
            return self.extract_channel_id_from_url(input).await;
        }

        // Case 4: Assume it's a username/handle without @
        debug!("Assuming plain handle");
        self.lookup_channel_by_handle(input).await
    }

    async fn extract_channel_id_from_url(&self, url_str: &str) -> Result<String> {
        use url::Url;

        debug!("Parsing URL: {}", url_str);
        let parsed =
            Url::parse(url_str).or_else(|_| Url::parse(&format!("https://{}", url_str)))?;

        let path = parsed.path();
        debug!("Extracted path: {}", path);

        // youtube.com/channel/UCxxxxxx
        if let Some(channel_id) = path.strip_prefix("/channel/") {
            debug!("Found channel ID in URL: {}", channel_id);
            return Ok(channel_id.trim_end_matches('/').to_string());
        }

        // youtube.com/@username
        if let Some(handle) = path.strip_prefix("/@") {
            debug!("Found @handle in URL: {}", handle);
            return self
                .lookup_channel_by_handle(handle.trim_end_matches('/'))
                .await;
        }

        // youtube.com/c/ChannelName
        if let Some(username) = path.strip_prefix("/c/") {
            return self
                .lookup_channel_by_username(username.trim_end_matches('/'))
                .await;
        }

        // youtube.com/user/Username
        if let Some(username) = path.strip_prefix("/user/") {
            return self
                .lookup_channel_by_username(username.trim_end_matches('/'))
                .await;
        }

        Err(anyhow::anyhow!("Could not extract channel ID from URL"))
    }

    async fn lookup_channel_by_handle(&self, handle: &str) -> Result<String> {
        info!("Looking up channel by handle: @{}", handle);
        let url = format!(
            "https://www.googleapis.com/youtube/v3/channels?part=id&forHandle={}&key={}",
            urlencoding::encode(handle),
            self.api_key
        );
        debug!("API URL: {}", url.replace(&self.api_key, "***"));

        debug!("Sending HTTP request to YouTube API...");
        let http_response = self.client.get(&url).send().await.map_err(|e| {
            error!("HTTP request failed: {}", e);
            anyhow::anyhow!("Failed to send request: {}", e)
        })?;

        let status = http_response.status();
        debug!("Got HTTP response, status: {}", status);

        let response_text = http_response.text().await?;
        debug!("Response body length: {} bytes", response_text.len());

        // Save response to file for debugging
        save_response_to_file("channels-handle", handle, &response_text);

        let response: ChannelIdResponse = serde_json::from_str(&response_text).map_err(|e| {
            error!(
                "Failed to parse channel ID response: {} | Body: {}",
                e, response_text
            );
            anyhow::anyhow!("Failed to parse channel ID response: {}", e)
        })?;

        info!(
            "Got {} channel(s) in response for handle @{}",
            response.items.len(),
            handle
        );

        response
            .items
            .first()
            .map(|item| item.id.clone())
            .ok_or_else(|| anyhow::anyhow!("Channel not found for handle: @{}", handle))
    }

    async fn lookup_channel_by_username(&self, username: &str) -> Result<String> {
        let url = format!(
            "https://www.googleapis.com/youtube/v3/channels?part=id&forUsername={}&key={}",
            urlencoding::encode(username),
            self.api_key
        );

        let response_text = self
            .client
            .get(&url)
            .send()
            .await?
            .text()
            .await?;

        // Save response to file for debugging
        save_response_to_file("channels-username", username, &response_text);

        let response: ChannelIdResponse = serde_json::from_str(&response_text)
            .map_err(|e| anyhow::anyhow!("Failed to parse channel ID response: {}", e))?;

        response
            .items
            .first()
            .map(|item| item.id.clone())
            .ok_or_else(|| anyhow::anyhow!("Channel not found for username: {}", username))
    }

    /// Fetch recent videos from a channel
    pub async fn fetch_channel_videos(
        &self,
        channel_id: &str,
        max_results: usize,
    ) -> Result<Vec<SearchResult>> {
        info!(
            "Fetching {} videos from channel {}",
            max_results, channel_id
        );

        // Get uploads playlist ID (reliable source of all uploads)
        let uploads_playlist_id = self.get_uploads_playlist_id(channel_id).await?;

        let mut playlist_items = Vec::new();
        let mut page_token: Option<String> = None;
        // Over-fetch so we can drop shorts but still satisfy requested video count
        let desired_fetch = (max_results * 3).max(max_results);

        while playlist_items.len() < desired_fetch {
            let batch_size = (desired_fetch - playlist_items.len()).min(50);
            let mut url = format!(
                "https://www.googleapis.com/youtube/v3/playlistItems?part=snippet&playlistId={}&maxResults={}&key={}",
                uploads_playlist_id, batch_size, self.api_key
            );

            if let Some(token) = &page_token {
                url.push_str("&pageToken=");
                url.push_str(token);
            }

            let response_text = self
                .client
                .get(&url)
                .send()
                .await?
                .text()
                .await?;

            // Save response to file for debugging
            let page_num = if page_token.is_some() { playlist_items.len() / 50 + 1 } else { 1 };
            let identifier = format!("{}-page{}", uploads_playlist_id, page_num);
            save_response_to_file("playlistItems", &identifier, &response_text);

            let response: PlaylistItemsResponse = serde_json::from_str(&response_text)
                .map_err(|e| anyhow::anyhow!("Failed to parse playlist items response: {}", e))?;

            if response.items.is_empty() {
                info!(
                    "No playlist items returned for channel {} (collected {})",
                    channel_id,
                    playlist_items.len()
                );
                break;
            }

            if let Some(page_info) = &response.page_info {
                if let Some(total) = page_info.total_results {
                    debug!(
                        "Playlist page returned {} items ({} total available)",
                        response.items.len(),
                        total
                    );
                }
            }

            playlist_items.extend(response.items);

            if let Some(next) = response.next_page_token {
                page_token = Some(next);
            } else {
                break;
            }
        }

        // If we still have fewer items than requested and more pages are available, keep pulling until we run out
        while playlist_items.len() < max_results {
            let batch_size = 50;
            let mut url = format!(
                "https://www.googleapis.com/youtube/v3/playlistItems?part=snippet&playlistId={}&maxResults={}&key={}",
                uploads_playlist_id, batch_size, self.api_key
            );

            if let Some(token) = &page_token {
                url.push_str("&pageToken=");
                url.push_str(token);
            } else {
                break;
            }

            let response_text = self
                .client
                .get(&url)
                .send()
                .await?
                .text()
                .await?;

            // Save response to file for debugging (continuation loop)
            let page_num = playlist_items.len() / 50 + 1;
            let identifier = format!("{}-page{}-cont", uploads_playlist_id, page_num);
            save_response_to_file("playlistItems", &identifier, &response_text);

            let response: PlaylistItemsResponse = serde_json::from_str(&response_text)
                .map_err(|e| anyhow::anyhow!("Failed to parse playlist items response: {}", e))?;

            if response.items.is_empty() {
                break;
            }

            playlist_items.extend(response.items);
            page_token = response.next_page_token;

            if page_token.is_none() {
                break;
            }
        }

        if playlist_items.len() > max_results {
            playlist_items.truncate(max_results);
        }

        if playlist_items.len() < max_results {
            warn!(
                "Only fetched {} of {} requested videos from channel {}",
                playlist_items.len(),
                max_results,
                channel_id
            );
        }

        // Collect video IDs in chronological order (newest first)
        let video_ids: Vec<String> = playlist_items
            .iter()
            .map(|item| item.snippet.resource_id.video_id.clone())
            .collect();

        // Fetch video details in chunks of 50 to respect API limits
        let mut details_map: HashMap<String, VideoDetailsItem> = HashMap::new();
        for (chunk_idx, chunk) in video_ids.chunks(50).enumerate() {
            let details_url = format!(
                "https://www.googleapis.com/youtube/v3/videos?part=contentDetails,statistics&id={}&key={}",
                chunk.join(","),
                self.api_key
            );

            let response_text = self
                .client
                .get(&details_url)
                .send()
                .await?
                .text()
                .await?;

            // Save response to file for debugging (use first video ID + chunk index)
            let identifier = format!("{}-chunk{}", chunk.first().unwrap_or(&String::from("unknown")), chunk_idx);
            save_response_to_file("videos", &identifier, &response_text);

            let details_response: VideoDetailsResponse = serde_json::from_str(&response_text)
                .map_err(|e| anyhow::anyhow!("Failed to parse video details: {}", e))?;

            for item in details_response.items {
                details_map.insert(item.id.clone(), item);
            }
        }

        info!(
            "Got video details for {} of {} playlist items",
            details_map.len(),
            playlist_items.len()
        );

        // Combine results, preserving playlist order
        let mut results = Vec::new();
        for item in playlist_items.iter() {
            let video_id = &item.snippet.resource_id.video_id;
            let (duration, view_count) = if let Some(details) = details_map.get(video_id) {
                (
                    parse_iso8601_duration(&details.content_details.duration),
                    details.statistics.view_count.parse::<u64>().unwrap_or(0),
                )
            } else {
                warn!("Missing video details for video {}", video_id);
                (0, 0)
            };

            // Skip shorts (heuristic: duration < 60s)
            if duration < 60 {
                debug!("Skipping short video {} (duration {}s)", video_id, duration);
                continue;
            }

            results.push(SearchResult {
                video_id: video_id.clone(),
                title: strip_emoticons(&item.snippet.title),
                channel: strip_emoticons(&item.snippet.channel_title),
                duration,
                view_count,
                published_date: format_published_date(&item.snippet.published_at),
            });
        }

        if results.len() > max_results {
            results.truncate(max_results);
        }

        info!(
            "Successfully created {} SearchResults from uploads playlist (shorts skipped)",
            results.len()
        );

        Ok(results)
    }

    async fn get_uploads_playlist_id(&self, channel_id: &str) -> Result<String> {
        let url = format!(
            "https://www.googleapis.com/youtube/v3/channels?part=contentDetails&id={}&key={}",
            channel_id, self.api_key
        );

        let response_text = self
            .client
            .get(&url)
            .send()
            .await?
            .text()
            .await?;

        // Save response to file for debugging
        save_response_to_file("channels-contentDetails", channel_id, &response_text);

        let response: ChannelContentDetailsResponse = serde_json::from_str(&response_text)
            .map_err(|e| anyhow::anyhow!("Failed to parse channel uploads response: {}", e))?;

        let uploads_id = response
            .items
            .first()
            .map(|item| item.content_details.related_playlists.uploads.clone())
            .ok_or_else(|| {
                anyhow::anyhow!("Uploads playlist not found for channel {}", channel_id)
            })?;

        debug!(
            "Uploads playlist for channel {} resolved to {}",
            channel_id, uploads_id
        );

        Ok(uploads_id)
    }
}

// Parse ISO 8601 duration like "PT15M33S" to seconds
fn parse_iso8601_duration(duration: &str) -> u32 {
    let mut total_seconds = 0u32;

    // Remove "PT" prefix
    let duration = duration.strip_prefix("PT").unwrap_or(duration);

    // Parse hours
    if let Some(h_pos) = duration.find('H') {
        if let Ok(hours) = duration[..h_pos].parse::<u32>() {
            total_seconds += hours * 3600;
        }
    }

    // Parse minutes
    if let Some(m_pos) = duration.find('M') {
        let start = duration.rfind('H').map(|p| p + 1).unwrap_or(0);
        if let Ok(minutes) = duration[start..m_pos].parse::<u32>() {
            total_seconds += minutes * 60;
        }
    }

    // Parse seconds
    if let Some(s_pos) = duration.find('S') {
        let start = duration
            .rfind('M')
            .or(duration.rfind('H'))
            .map(|p| p + 1)
            .unwrap_or(0);
        if let Ok(seconds) = duration[start..s_pos].parse::<u32>() {
            total_seconds += seconds;
        }
    }

    total_seconds
}

// Format published date from ISO 8601 to human readable
fn format_published_date(date: &str) -> String {
    // Simple formatting - could be improved
    if let Some(pos) = date.find('T') {
        date[..pos].to_string()
    } else {
        date.to_string()
    }
}
