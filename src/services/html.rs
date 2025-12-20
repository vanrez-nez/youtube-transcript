// HTML Generation Service
// Generates self-contained HTML reports from daily summaries and digests

use anyhow::Result;
use pulldown_cmark::{html, Parser};
use std::collections::{HashMap, HashSet};

// Type aliases for complex tuples
type EntityRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);
type EntityMention = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);

pub struct HtmlGenerator {
    templates: HashMap<String, String>,
}

impl HtmlGenerator {
    pub fn new() -> Result<Self> {
        let mut templates = HashMap::new();

        templates.insert(
            "daily_report".to_string(),
            std::fs::read_to_string("templates/daily_report.html")?,
        );
        templates.insert(
            "entity_item".to_string(),
            std::fs::read_to_string("templates/entity_item.html")?,
        );
        templates.insert(
            "digest_item".to_string(),
            std::fs::read_to_string("templates/digest_item.html")?,
        );

        Ok(Self { templates })
    }

    /// Generate HTML for a single date
    pub fn generate_daily_report(
        &self,
        date: &str,
        entities: Vec<EntityRow>,
        digests: Vec<(String, String, String, String, Option<String>)>,
    ) -> Result<String> {
        // Create a digest lookup map by video_id (with upload_date)
        let mut digest_map: HashMap<String, (String, String, String, Option<String>)> =
            HashMap::new();
        for (video_id, title, channel, response, upload_date) in digests {
            digest_map.insert(video_id, (title, channel, response, upload_date));
        }

        // Group entities by normalized name (same as main.rs summary generation)
        let mut entity_groups: HashMap<String, Vec<EntityMention>> = HashMap::new();

        for (
            _entity_norm,
            entity_type,
            sentiment,
            context,
            title,
            video_id,
            channel,
            upload_date,
        ) in &entities
        {
            entity_groups
                .entry(
                    entities
                        .iter()
                        .find(|e| e.1 == *entity_type)
                        .unwrap()
                        .0
                        .clone(),
                )
                .or_default()
                .push((
                    entity_type.clone(),
                    sentiment.clone(),
                    context.clone(),
                    title.clone(),
                    video_id.clone(),
                    channel.clone(),
                    upload_date.clone(),
                ));
        }

        // Actually group by entity_normalized properly
        entity_groups.clear();
        for (entity_norm, entity_type, sentiment, context, title, video_id, channel, upload_date) in
            entities
        {
            entity_groups.entry(entity_norm).or_default().push((
                entity_type,
                sentiment,
                context,
                title,
                video_id,
                channel,
                upload_date,
            ));
        }

        // Sort entities by mention count (descending)
        let mut sorted_entities: Vec<_> = entity_groups.iter().collect();
        sorted_entities.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        // Generate entities HTML with digests
        let mut entities_html = String::new();
        for (entity, mentions) in sorted_entities.iter().take(20) {
            entities_html.push_str(&self.generate_entity_card(entity, mentions, &digest_map)?);
        }

        // Count unique videos
        let video_count = self.count_unique_videos(&entity_groups);

        // Fill main template
        let template = self.templates.get("daily_report").unwrap();
        let replacements = HashMap::from([
            ("DATE", date.to_string()),
            (
                "GENERATED_AT",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            ),
            ("ENTITY_COUNT", entity_groups.len().to_string()),
            ("VIDEO_COUNT", video_count.to_string()),
            ("ENTITIES_HTML", entities_html),
        ]);

        Ok(self.replace_placeholders(template, replacements))
    }

    fn generate_entity_card(
        &self,
        entity: &str,
        mentions: &[EntityMention],
        digest_map: &HashMap<String, (String, String, String, Option<String>)>,
    ) -> Result<String> {
        // Build sentiment counts
        let mut sentiment_counts: HashMap<&str, usize> = HashMap::new();
        for (_, sentiment, _, _, _, _, _) in mentions.iter() {
            *sentiment_counts.entry(sentiment.as_str()).or_insert(0) += 1;
        }

        // Generate sentiment badges
        let sentiment_badges = self.generate_sentiment_badges(&sentiment_counts);

        // Generate video items with deduplication and expandable digests
        let mut seen_videos = HashSet::new();
        let mut video_items = String::new();
        for (_, _, _, title, video_id, channel, upload_date) in mentions.iter() {
            if seen_videos.insert(video_id.clone()) {
                // Use upload_date from mentions if available, otherwise try digest_map
                let final_upload_date = upload_date
                    .as_ref()
                    .or_else(|| digest_map.get(video_id).and_then(|(_, _, _, d)| d.as_ref()));

                // Format date for time tag
                let time_tag = if let Some(date) = final_upload_date {
                    format!(
                        r#"<time class="video-date" datetime="{}">{}</time>"#,
                        date, date
                    )
                } else {
                    String::new()
                };

                // Check if we have a digest for this video
                if let Some((_, _, digest_markdown, _)) = digest_map.get(video_id) {
                    let digest_html = self.markdown_to_html(digest_markdown);
                    video_items.push_str(&format!(
                        r#"<div class="video-item">
    <details class="video-digest">
        <summary>
            <span class="video-info">
                <a href="https://youtube.com/watch?v={}" target="_blank">{}</a>
                <span class="channel">{}</span>
            </span>
            {}
        </summary>
        <div class="digest-content">
            {}
        </div>
    </details>
</div>"#,
                        video_id,
                        Self::html_escape(title),
                        Self::html_escape(channel),
                        time_tag,
                        digest_html
                    ));
                } else {
                    // No digest available, just show the link
                    video_items.push_str(&format!(
                        r#"<div class="video-item">
    <span class="video-info">
        <a href="https://youtube.com/watch?v={}" target="_blank">{}</a>
        <span class="channel">{}</span>
    </span>
    {}
</div>"#,
                        video_id,
                        Self::html_escape(title),
                        Self::html_escape(channel),
                        time_tag
                    ));
                }
            }
        }

        let template = self.templates.get("entity_item").unwrap();
        let replacements = HashMap::from([
            ("ENTITY_NAME", entity.to_string()),
            ("MENTION_COUNT", mentions.len().to_string()),
            ("SENTIMENT_BADGES", sentiment_badges),
            ("VIDEO_ITEMS", video_items),
        ]);

        Ok(self.replace_placeholders(template, replacements))
    }

    #[allow(dead_code)]
    fn generate_digest_card(
        &self,
        video_id: &str,
        title: &str,
        channel: &str,
        markdown: &str,
    ) -> Result<String> {
        let html_content = self.markdown_to_html(markdown);

        let template = self.templates.get("digest_item").unwrap();
        let replacements = HashMap::from([
            ("VIDEO_ID", video_id.to_string()),
            ("TITLE", Self::html_escape(title)),
            ("CHANNEL", Self::html_escape(channel)),
            ("DIGEST_MARKDOWN_AS_HTML", html_content),
        ]);

        Ok(self.replace_placeholders(template, replacements))
    }

    /// Convert markdown to HTML using pulldown-cmark
    fn markdown_to_html(&self, markdown: &str) -> String {
        let parser = Parser::new(markdown);
        let mut html_output = String::new();
        html::push_html(&mut html_output, parser);
        html_output
    }

    /// Generate sentiment badge HTML
    fn generate_sentiment_badges(&self, sentiment_counts: &HashMap<&str, usize>) -> String {
        let mut badges = Vec::new();

        for (sentiment, count) in sentiment_counts.iter() {
            let class = match sentiment.to_lowercase().as_str() {
                "bullish" => "bullish",
                "bearish" => "bearish",
                "neutral" => "neutral",
                "mixed" => "mixed",
                _ => "neutral",
            };

            badges.push(format!(
                r#"<span class="badge {}">{}: {}</span>"#,
                class, sentiment, count
            ));
        }

        badges.join("\n        ")
    }

    /// Simple template placeholder replacement
    fn replace_placeholders(&self, template: &str, replacements: HashMap<&str, String>) -> String {
        let mut result = template.to_string();
        for (key, value) in replacements {
            result = result.replace(&format!("{{{{{}}}}}", key), &value);
        }
        result
    }

    /// HTML escape to prevent XSS
    fn html_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
    }

    /// Count unique videos across all entity mentions
    fn count_unique_videos(&self, entity_groups: &HashMap<String, Vec<EntityMention>>) -> usize {
        let mut unique_videos = HashSet::new();
        for mentions in entity_groups.values() {
            for (_, _, _, _, video_id, _, _) in mentions {
                unique_videos.insert(video_id.clone());
            }
        }
        unique_videos.len()
    }
}
