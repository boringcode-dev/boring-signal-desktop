use std::fmt;

use iced::Task;
use serde::Deserialize;
use url::Url;

use crate::navigation;

#[derive(Clone)]
pub struct Api {
    http: reqwest::Client,
    base: Url,
}

#[derive(Debug, Clone)]
pub struct ItemsQuery {
    pub source: Option<String>,
    pub sources: Vec<String>,
    pub q: Option<String>,
    pub limit: u16,
    pub offset: u32,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ItemsResponse {
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub query: Option<String>,
    pub offset: u32,
    pub limit: u16,
    pub has_next: bool,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct Item {
    pub source: String,
    pub index: u64,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub comments_url: Option<String>,
    pub brief: String,
    #[serde(default)]
    pub brief_prefix: Option<String>,
    #[serde(default)]
    pub brief_suffix: Option<String>,
    #[serde(default)]
    pub brief_date_iso: Option<String>,
    #[serde(default)]
    pub brief_date_kind: Option<String>,
    pub host: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PreviewResponse {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub site_name: Option<String>,
    #[serde(default)]
    pub byline: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub reading_minutes: Option<u32>,
    #[serde(default)]
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct PersonalizeResponse {
    #[serde(default)]
    pub generated_at: Option<String>,
    #[serde(default)]
    pub personalization: Option<String>,
    pub has_next: bool,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct Block {
    #[serde(rename = "type")]
    pub kind: BlockKind,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub src: Option<String>,
    #[serde(default)]
    pub alt: Option<String>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default, deserialize_with = "sequence_or_flag")]
    pub header: Vec<String>,
    #[serde(default, deserialize_with = "sequence_or_flag")]
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Heading,
    Paragraph,
    List,
    Quote,
    Code,
    Image,
    Table,
    Unknown,
}

impl<'de> Deserialize<'de> for BlockKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            "heading" => BlockKind::Heading,
            "paragraph" => BlockKind::Paragraph,
            "list" => BlockKind::List,
            "quote" => BlockKind::Quote,
            "code" => BlockKind::Code,
            "image" => BlockKind::Image,
            "table" => BlockKind::Table,
            _ => BlockKind::Unknown,
        })
    }
}

/// Some fields are `false` when absent instead of an empty array.
fn sequence_or_flag<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either<T> {
        Sequence(Vec<T>),
        Other(serde::de::IgnoredAny),
    }

    Ok(match Either::deserialize(deserializer)? {
        Either::Sequence(values) => values,
        Either::Other(_) => Vec::new(),
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct Segment {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub href: Option<String>,
    #[serde(default)]
    pub strong: Option<bool>,
    #[serde(default)]
    pub em: Option<bool>,
    #[serde(default)]
    pub code: Option<bool>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum ApiError {
    Network(String),
    Http { status: u16, reason: Option<String> },
    Deserialize(String),
    InvalidUrl,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Network(message) => write!(f, "network error: {message}"),
            ApiError::Http { status, reason } => match reason {
                Some(reason) => write!(f, "HTTP {status}: {reason}"),
                None => write!(f, "HTTP {status}"),
            },
            ApiError::Deserialize(message) => write!(f, "unexpected response: {message}"),
            ApiError::InvalidUrl => write!(f, "invalid URL"),
        }
    }
}

impl std::error::Error for ApiError {}

#[derive(Deserialize)]
struct HealthResponse {
    #[serde(default)]
    sources: Vec<HealthSource>,
}

#[derive(Deserialize)]
struct HealthSource {
    #[serde(default)]
    source: String,
}

#[derive(Deserialize)]
struct VersionResponse {
    #[serde(default)]
    version: String,
}

impl Api {
    pub fn new(app_url: Url) -> Api {
        let http = reqwest::Client::builder()
            .user_agent(format!("boring-signal/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Api {
            http,
            base: app_url,
        }
    }

    pub fn base(&self) -> &Url {
        &self.base
    }

    pub fn sources(&self) -> Task<Result<Vec<String>, ApiError>> {
        let api = self.clone();
        Task::future(async move {
            let (status, body) = api.fetch(api.endpoint("/healthz")?).await?;
            let health: HealthResponse = decode(&body, status)?;
            Ok(health
                .sources
                .into_iter()
                .map(|source| source.source)
                .filter(|source| !source.is_empty())
                .collect())
        })
    }

    pub fn base_url() -> Url {
        navigation::app_url_from_env(std::env::var("SIGNAL_DESKTOP_URL").ok().as_deref())
    }

    pub fn items_url(&self, query: &ItemsQuery) -> Url {
        let mut url = self
            .endpoint("/api/items")
            .unwrap_or_else(|_| self.base.clone());
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(source) = &query.source {
                pairs.append_pair("source", source);
            }
            if !query.sources.is_empty() {
                pairs.append_pair("sources", &query.sources.join(","));
            }
            if let Some(q) = &query.q {
                if !q.is_empty() {
                    pairs.append_pair("q", q);
                }
            }
            pairs.append_pair("limit", &query.limit.to_string());
            pairs.append_pair("offset", &query.offset.to_string());
        }
        url
    }

    pub fn items(&self, query: ItemsQuery) -> Task<Result<ItemsResponse, ApiError>> {
        let api = self.clone();
        Task::future(async move {
            let (status, body) = api.fetch(api.items_url(&query)).await?;
            decode_items(&body, status)
        })
    }

    pub fn preview(&self, url: &str) -> Task<Result<PreviewResponse, ApiError>> {
        let api = self.clone();
        let url = url.to_string();
        Task::future(async move {
            let mut endpoint = api.endpoint("/api/preview")?;
            endpoint.query_pairs_mut().append_pair("url", &url);
            let (status, body) = api.fetch(endpoint).await?;
            decode_preview(&body, status)
        })
    }

    pub fn personalize(
        &self,
        query: ItemsQuery,
        interests: &[String],
    ) -> Task<Result<PersonalizeResponse, ApiError>> {
        let api = self.clone();
        let body = personalize_body(&query, interests);
        Task::future(async move {
            let endpoint = api.endpoint("/api/personalize")?;
            let response = api
                .http
                .post(endpoint)
                .timeout(std::time::Duration::from_secs(30))
                .json(&body)
                .send()
                .await
                .map_err(|error| ApiError::Network(error.to_string()))?;
            let status = response.status().as_u16();
            let bytes = response
                .bytes()
                .await
                .map_err(|error| ApiError::Network(error.to_string()))?;
            decode(&bytes, status)
        })
    }

    pub fn image(&self, url: &str) -> Task<Result<Vec<u8>, ApiError>> {
        let api = self.clone();
        let url = url.to_string();
        Task::future(async move {
            let parsed = Url::parse(&url).map_err(|_| ApiError::InvalidUrl)?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err(ApiError::InvalidUrl);
            }
            let response = api
                .http
                .get(parsed)
                .timeout(std::time::Duration::from_secs(15))
                .send()
                .await
                .map_err(|error| ApiError::Network(error.to_string()))?;
            let status = response.status().as_u16();
            let body = response
                .bytes()
                .await
                .map_err(|error| ApiError::Network(error.to_string()))?;
            if (200..300).contains(&status) {
                Ok(body.to_vec())
            } else {
                Err(ApiError::Http {
                    status,
                    reason: None,
                })
            }
        })
    }

    pub fn version(&self) -> Task<Result<String, ApiError>> {
        let api = self.clone();
        Task::future(async move {
            let (status, body) = api.fetch(api.endpoint("/api/version")?).await?;
            let response: VersionResponse = decode(&body, status)?;
            Ok(response.version)
        })
    }

    fn endpoint(&self, path: &str) -> Result<Url, ApiError> {
        self.base.join(path).map_err(|_| ApiError::InvalidUrl)
    }

    async fn fetch(&self, url: Url) -> Result<(u16, Vec<u8>), ApiError> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| ApiError::Network(error.to_string()))?;
        let status = response.status().as_u16();
        let body = response
            .bytes()
            .await
            .map_err(|error| ApiError::Network(error.to_string()))?;
        Ok((status, body.to_vec()))
    }
}

fn decode<T>(body: &[u8], status: u16) -> Result<T, ApiError>
where
    T: for<'de> Deserialize<'de>,
{
    match serde_json::from_slice(body) {
        Ok(value) => Ok(value),
        Err(error) => {
            if (200..300).contains(&status) {
                Err(ApiError::Deserialize(error.to_string()))
            } else {
                Err(ApiError::Http {
                    status,
                    reason: None,
                })
            }
        }
    }
}

fn decode_items(body: &[u8], status: u16) -> Result<ItemsResponse, ApiError> {
    decode(body, status)
}

pub fn personalize_body(query: &ItemsQuery, interests: &[String]) -> serde_json::Value {
    let mut body = serde_json::json!({
        "interests": interests.join(", "),
        "limit": query.limit,
        "offset": query.offset,
    });
    if !query.sources.is_empty() {
        body["sources"] = serde_json::json!(query.sources);
    }
    body
}

pub fn personalization_caption(value: Option<&str>) -> Option<&'static str> {
    Some(match value {
        Some("llm") => "Picked by the model",
        Some("similarity") => "Picked by similarity",
        _ => "No personalization available",
    })
}

pub fn decode_preview(body: &[u8], status: u16) -> Result<PreviewResponse, ApiError> {
    decode(body, status)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> Api {
        Api::new(Url::parse("https://signal.boringcode.dev").unwrap())
    }

    #[test]
    fn parse_items_fixture() {
        let response: ItemsResponse =
            serde_json::from_slice(include_bytes!("../tests/fixtures/items.json"))
                .expect("items fixture parses");

        assert_eq!(response.items.len(), 3);
        assert!(response.has_next);
        assert_eq!(response.offset, 0);
        assert_eq!(response.limit, 3);

        let first = &response.items[0];
        assert_eq!(first.source, "hackernews");
        assert_eq!(first.index, 1);
        assert!(first.title.contains("Ask HN"));
        assert_eq!(first.url, "https://news.ycombinator.com/item?id=50697631");
        assert!(first.comments_url.is_some());
        assert!(first.brief_prefix.is_some());
        assert!(first.brief_suffix.is_none());
        assert!(first.brief_date_iso.is_some());
        assert_eq!(first.host, "news.ycombinator.com");
    }

    #[test]
    fn parse_items_missing_optionals() {
        let body = br#"{"offset":0,"limit":12,"has_next":false,"items":[
            {"source":"hackernews","index":1,"title":"t","url":"https://example.com","brief":"b","host":"example.com"}
        ]}"#;
        let response: ItemsResponse = serde_json::from_slice(body).expect("minimal body parses");

        assert!(response.generated_at.is_none());
        assert!(response.source.is_none());
        assert!(response.sources.is_empty());
        assert!(response.query.is_none());

        let item = &response.items[0];
        assert!(item.comments_url.is_none());
        assert!(item.brief_prefix.is_none());
        assert!(item.brief_suffix.is_none());
        assert!(item.brief_date_iso.is_none());
        assert!(item.brief_date_kind.is_none());
    }

    #[test]
    fn parse_items_extra_fields() {
        let body = br#"{"offset":0,"limit":12,"has_next":false,"surprise":1,"items":[
            {"source":"hackernews","index":1,"title":"t","url":"https://example.com","brief":"b","host":"example.com","surprise":2}
        ]}"#;
        let response: ItemsResponse = serde_json::from_slice(body).expect("extra fields ignored");

        assert_eq!(response.items.len(), 1);
    }

    #[test]
    fn parse_preview_fixture() {
        let preview: PreviewResponse =
            serde_json::from_slice(include_bytes!("../tests/fixtures/preview.json"))
                .expect("preview fixture parses");

        assert_eq!(preview.title.as_deref(), Some("Sudoku's Hidden Rule"));
        assert_eq!(preview.site_name.as_deref(), Some("Cyrus Javan"));
        assert_eq!(preview.reading_minutes, Some(4));
        assert!(preview.reason.is_none());
        assert!(preview
            .blocks
            .iter()
            .any(|block| block.kind == BlockKind::Paragraph));
        assert!(preview
            .blocks
            .iter()
            .flat_map(|block| &block.segments)
            .any(|segment| segment.strong == Some(true) && segment.text == "uniqueness"));
    }

    #[test]
    fn parse_preview_all_block_kinds() {
        let body = br#"{"url":"u","blocks":[
            {"type":"heading","text":"h"},
            {"type":"paragraph","text":"p"},
            {"type":"list","text":"- a"},
            {"type":"quote","text":"q"},
            {"type":"code","text":"x","language":"rust"},
            {"type":"image","src":"https://example.com/i.png","alt":"a","caption":"c","width":1,"height":2},
            {"type":"table","header":["a"],"rows":[["b"]]},
            {"type":"mystery"}
        ]}"#;
        let preview: PreviewResponse = serde_json::from_slice(body).expect("all kinds parse");

        let kinds: Vec<BlockKind> = preview.blocks.iter().map(|block| block.kind).collect();
        assert_eq!(
            kinds,
            vec![
                BlockKind::Heading,
                BlockKind::Paragraph,
                BlockKind::List,
                BlockKind::Quote,
                BlockKind::Code,
                BlockKind::Image,
                BlockKind::Table,
                BlockKind::Unknown,
            ]
        );
    }

    #[test]
    fn personalize_body_carries_interests_and_paging() {
        let query = ItemsQuery {
            source: None,
            sources: vec!["hn".to_string()],
            q: Some("ignored".to_string()),
            limit: 12,
            offset: 24,
        };
        let body = personalize_body(&query, &["type systems".to_string(), "rust".to_string()]);

        assert_eq!(body["interests"], "type systems, rust");
        assert_eq!(body["sources"], serde_json::json!(["hn"]));
        assert_eq!(body["limit"], 12);
        assert_eq!(body["offset"], 24);
        assert!(body.get("source").is_none());
        assert!(body.get("q").is_none());

        let unrestricted = personalize_body(
            &ItemsQuery {
                source: None,
                sources: Vec::new(),
                q: None,
                limit: 12,
                offset: 0,
            },
            &["rust".to_string()],
        );
        assert!(unrestricted.get("sources").is_none());
    }

    #[test]
    fn personalization_captions_cover_results() {
        assert_eq!(
            personalization_caption(Some("llm")),
            Some("Picked by the model")
        );
        assert_eq!(
            personalization_caption(Some("similarity")),
            Some("Picked by similarity")
        );
        assert_eq!(
            personalization_caption(Some("none")),
            Some("No personalization available")
        );
        assert_eq!(
            personalization_caption(Some("banana")),
            Some("No personalization available")
        );
        assert_eq!(
            personalization_caption(None),
            Some("No personalization available")
        );
    }

    #[test]
    fn parse_table_without_header() {
        let body = br#"{"url":"u","blocks":[{"type":"table","header":false,"rows":[["a","b"]]}]}"#;
        let preview: PreviewResponse =
            serde_json::from_slice(body).expect("a boolean header is tolerated");

        assert!(preview.blocks[0].header.is_empty());
        assert_eq!(preview.blocks[0].rows.len(), 1);
    }

    #[test]
    fn preview_error_body_with_reason_is_ok() {
        let body = br#"{"url":"u","blocks":[],"reason":"rate_limited"}"#;
        let preview =
            decode_preview(body, 429).expect("an error body with a reason is returned as Ok");
        assert_eq!(preview.reason.as_deref(), Some("rate_limited"));

        assert!(matches!(
            decode_preview(b"not json", 500),
            Err(ApiError::Http { status: 500, .. })
        ));
    }

    #[test]
    fn items_url_builds_query() {
        let url = api().items_url(&ItemsQuery {
            source: None,
            sources: vec!["hn".to_string(), "lobsters".to_string()],
            q: Some("rust".to_string()),
            limit: 12,
            offset: 12,
        });
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();

        assert!(pairs.contains(&("q".to_string(), "rust".to_string())));
        assert_eq!(pairs.iter().filter(|(key, _)| key == "sources").count(), 1);
        assert!(pairs.contains(&("sources".to_string(), "hn,lobsters".to_string())));
        assert!(pairs.contains(&("limit".to_string(), "12".to_string())));
        assert!(pairs.contains(&("offset".to_string(), "12".to_string())));
        assert!(!pairs.iter().any(|(key, _)| key == "source"));
    }

    #[test]
    fn items_url_omits_empty_search() {
        let url = api().items_url(&ItemsQuery {
            source: Some("github".to_string()),
            sources: Vec::new(),
            q: Some(String::new()),
            limit: 12,
            offset: 0,
        });
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();

        assert!(!pairs.iter().any(|(key, _)| key == "q"));
        assert!(pairs.contains(&("source".to_string(), "github".to_string())));
        assert!(pairs.contains(&("offset".to_string(), "0".to_string())));
    }
}
