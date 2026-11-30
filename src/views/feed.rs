use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Border, Element, Length, Padding, Task};
use url::Url;

use crate::client::{Api, ApiError, Item, ItemsQuery, ItemsResponse};
use crate::navigation::{classify_navigation, Navigation};
use crate::opener;
use crate::store::{Store, StoredState};
use crate::theme::{palette, DensityKey, Palette, ThemeKey};

pub const PAGE_LIMIT: u16 = 12;
const MAX_VISITED: usize = 200;

#[cfg(target_os = "macos")]
const TOP_PAD: u16 = crate::app::POINTER_H as u16;
#[cfg(not(target_os = "macos"))]
const TOP_PAD: u16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedStatus {
    Loading,
    Ready,
    Empty,
    Error,
}

#[derive(Debug, Clone)]
pub enum FeedMsg {
    Refresh,
    ItemsLoaded(Result<ItemsResponse, ApiError>),
    SourcesLoaded(Result<Vec<String>, ApiError>),
    SearchChanged(String),
    ToggleSource(String),
    ViewMore,
    OpenPreview(String),
    OpenExternal(String),
}

pub struct Feed {
    pub api: Api,
    pub store: Store,
    pub status: FeedStatus,
    pub items: Vec<Item>,
    pub sources: Vec<String>,
    pub search: String,
    pub active_sources: Vec<String>,
    pub page: u32,
    pub has_next: bool,
    pub theme: ThemeKey,
    pub system_dark: bool,
    pub density: DensityKey,
    visited: Vec<String>,
    error: Option<String>,
}

impl Feed {
    pub fn new(
        api: Api,
        store: Store,
        theme: ThemeKey,
        density: DensityKey,
        sources: Vec<String>,
    ) -> Feed {
        let visited = store.load().visited;
        Feed {
            api,
            store,
            status: FeedStatus::Loading,
            items: Vec::new(),
            sources: sources.clone(),
            search: String::new(),
            active_sources: sources,
            page: 0,
            has_next: false,
            theme,
            system_dark: false,
            density,
            visited,
            error: None,
        }
    }

    pub fn update(&mut self, message: FeedMsg) -> Task<FeedMsg> {
        match message {
            FeedMsg::Refresh => {
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                Task::batch([
                    self.load_page(),
                    self.api.sources().map(FeedMsg::SourcesLoaded),
                ])
            }
            FeedMsg::ToggleSource(source) => {
                self.active_sources = toggled_sources(&self.active_sources, &source);
                self.persist();
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.load_page()
            }
            FeedMsg::SearchChanged(value) => {
                self.search = value;
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.load_page()
            }
            FeedMsg::ViewMore => {
                if !self.has_next || self.status == FeedStatus::Loading {
                    return Task::none();
                }
                self.status = FeedStatus::Loading;
                self.page += 1;
                self.load_page()
            }
            FeedMsg::ItemsLoaded(result) => {
                match result {
                    Ok(response) => {
                        if self.page == 0
                            && !response_matches(&response, &self.search, &self.active_sources)
                        {
                            return Task::none();
                        }
                        self.has_next = response.has_next;
                        self.status = merge_items(&mut self.items, response, self.page);
                    }
                    Err(error) => {
                        self.status = FeedStatus::Error;
                        self.error = Some(error.to_string());
                    }
                }
                Task::none()
            }
            FeedMsg::SourcesLoaded(result) => {
                if let Ok(sources) = result {
                    if !sources.is_empty() {
                        self.sources = merged_sources(sources, &self.active_sources);
                    }
                }
                Task::none()
            }
            FeedMsg::OpenPreview(url) => {
                if self.is_openable(&url) {
                    self.record_visited(&url);
                }
                Task::none()
            }
            FeedMsg::OpenExternal(url) => {
                self.record_visited(&url);
                if let Err(error) = opener::open_external(&url) {
                    eprintln!("failed to open external URL: {error}");
                }
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, FeedMsg> {
        let palette = palette(crate::theme::resolve(self.theme, self.system_dark));

        let mut content = column![].spacing(10);

        if !self.sources.is_empty() {
            let mut chips = row![].spacing(6);
            for source in &self.sources {
                chips = chips.push(self.chip(source, palette));
            }
            content = content.push(chips);
        }

        content = content.push(
            text_input("Search", &self.search)
                .on_input(FeedMsg::SearchChanged)
                .padding(8),
        );

        content = content.push(scrollable(self.list(palette)).height(Length::Fill));

        if self.has_next {
            content = content.push(
                button(text("View more").size(13))
                    .on_press(FeedMsg::ViewMore)
                    .width(Length::Fill)
                    .padding(8)
                    .style(move |_, _| button::Style {
                        background: Some(palette.surface.into()),
                        text_color: palette.accent,
                        border: card_border(palette),
                        ..button::Style::default()
                    }),
            );
        }

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: f32::from(TOP_PAD),
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            })
            .style(move |_| container::Style {
                background: Some(palette.bg.into()),
                text_color: Some(palette.text),
                ..container::Style::default()
            })
            .into()
    }

    fn list(&self, palette: Palette) -> Element<'_, FeedMsg> {
        match self.status {
            FeedStatus::Loading if self.items.is_empty() => {
                text("Loading…").color(palette.muted).into()
            }
            FeedStatus::Error => column![
                text(self.error.as_deref().unwrap_or("Couldn't load the feed."))
                    .color(palette.muted),
                button(text("Retry").size(13))
                    .on_press(FeedMsg::Refresh)
                    .padding(8)
                    .style(move |_, _| button::Style {
                        background: Some(palette.surface.into()),
                        text_color: palette.accent,
                        border: card_border(palette),
                        ..button::Style::default()
                    }),
            ]
            .spacing(8)
            .into(),
            _ if self.items.is_empty() => text("Nothing here.").color(palette.muted).into(),
            _ => {
                let mut cards = column![].spacing(6);
                for item in &self.items {
                    cards = cards.push(self.card(item, palette));
                }
                cards.into()
            }
        }
    }

    fn card<'a>(&'a self, item: &'a Item, palette: Palette) -> Element<'a, FeedMsg> {
        let padding = match self.density {
            DensityKey::Comfortable => 12,
            DensityKey::Compact => 8,
        };
        let mut body = column![
            text(&item.title).size(14).color(palette.text),
            text(&item.brief).size(12).color(palette.muted),
            text(&item.host).size(11).color(palette.muted),
        ]
        .spacing(4);

        if let Some(comments) = &item.comments_url {
            body = body.push(
                button(text("comments").size(11))
                    .on_press(FeedMsg::OpenExternal(comments.clone()))
                    .padding([2, 6])
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: palette.accent,
                        ..button::Style::default()
                    }),
            );
        }

        button(body)
            .on_press(FeedMsg::OpenPreview(item.url.clone()))
            .width(Length::Fill)
            .padding(padding)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(
                        if hovered {
                            palette.surface_raised
                        } else {
                            palette.surface
                        }
                        .into(),
                    ),
                    text_color: palette.text,
                    border: card_border(palette),
                    ..button::Style::default()
                }
            })
            .into()
    }

    fn chip<'a>(&self, source: &'a str, palette: Palette) -> Element<'a, FeedMsg> {
        let active = self.active_sources.iter().any(|value| value == source);
        button(
            text(source)
                .size(11)
                .color(if active { palette.bg } else { palette.muted }),
        )
        .on_press(FeedMsg::ToggleSource(source.to_string()))
        .padding([4, 8])
        .style(move |_, _| button::Style {
            background: Some(
                if active {
                    palette.accent
                } else {
                    palette.surface
                }
                .into(),
            ),
            text_color: palette.text,
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..button::Style::default()
        })
        .into()
    }

    fn load_page(&self) -> Task<FeedMsg> {
        self.api
            .items(items_query(
                &self.search,
                &self.active_sources,
                self.page,
                PAGE_LIMIT,
            ))
            .map(FeedMsg::ItemsLoaded)
    }

    fn is_openable(&self, url: &str) -> bool {
        match Url::parse(url) {
            Ok(target) => !matches!(
                classify_navigation(&target, self.api.base()),
                Navigation::Ignore
            ),
            Err(_) => false,
        }
    }

    pub fn set_theme(&mut self, theme: ThemeKey) {
        self.theme = theme;
        self.persist();
    }

    pub fn set_density(&mut self, density: DensityKey) {
        self.density = density;
        self.persist();
    }

    fn record_visited(&mut self, url: &str) {
        self.visited.retain(|value| value != url);
        self.visited.insert(0, url.to_string());
        self.visited.truncate(MAX_VISITED);
        self.persist();
    }

    fn persist(&mut self) {
        let state = StoredState {
            theme: self.theme,
            density: self.density,
            sources: self.active_sources.clone(),
            visited: self.visited.clone(),
        };
        if let Err(error) = self.store.save(&state) {
            eprintln!("failed to save state: {error}");
        }
    }
}

fn card_border(palette: Palette) -> Border {
    Border {
        color: palette.border,
        width: 1.0,
        radius: 8.0.into(),
    }
}

pub fn merged_sources(mut available: Vec<String>, active: &[String]) -> Vec<String> {
    for source in active {
        if !available.iter().any(|value| value == source) {
            available.push(source.clone());
        }
    }
    available
}

pub fn response_matches(response: &ItemsResponse, search: &str, sources: &[String]) -> bool {
    let echoed = response.query.as_deref().unwrap_or("");
    let query_matches = if search.trim().is_empty() {
        echoed.is_empty()
    } else {
        echoed == search
    };

    let mut echoed_sources = response.sources.clone();
    echoed_sources.sort_unstable();
    let mut requested = sources.to_vec();
    requested.sort_unstable();

    query_matches && echoed_sources == requested
}

pub fn items_query(search: &str, sources: &[String], page: u32, limit: u16) -> ItemsQuery {
    ItemsQuery {
        source: None,
        sources: sources.to_vec(),
        q: if search.trim().is_empty() {
            None
        } else {
            Some(search.to_string())
        },
        limit,
        offset: page * u32::from(limit),
    }
}

pub fn toggled_sources(current: &[String], source: &str) -> Vec<String> {
    let mut sources = current.to_vec();
    if let Some(position) = sources.iter().position(|value| value == source) {
        sources.remove(position);
    } else {
        sources.push(source.to_string());
    }
    sources
}

pub fn merge_items(items: &mut Vec<Item>, response: ItemsResponse, page: u32) -> FeedStatus {
    if page == 0 {
        items.clear();
    }
    items.extend(response.items);
    if items.is_empty() {
        FeedStatus::Empty
    } else {
        FeedStatus::Ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(index: u64) -> Item {
        Item {
            source: "hackernews".to_string(),
            index,
            title: format!("title {index}"),
            url: format!("https://example.com/{index}"),
            comments_url: None,
            brief: "brief".to_string(),
            brief_prefix: None,
            brief_suffix: None,
            brief_date_iso: None,
            brief_date_kind: None,
            host: "example.com".to_string(),
        }
    }

    fn response(count: usize, has_next: bool) -> ItemsResponse {
        ItemsResponse {
            generated_at: None,
            source: None,
            sources: Vec::new(),
            query: None,
            offset: 0,
            limit: 12,
            has_next,
            items: (0..count as u64).map(item).collect(),
        }
    }

    #[test]
    fn items_query_builds_paged_query() {
        let first = items_query("", &[], 0, PAGE_LIMIT);
        assert_eq!(first.offset, 0);
        assert!(first.q.is_none());

        let second = items_query("", &["hn".to_string()], 2, PAGE_LIMIT);
        assert_eq!(second.offset, 24);
        assert_eq!(second.sources, vec!["hn".to_string()]);
        assert_eq!(second.limit, 12);

        let searched = items_query("rust", &[], 0, PAGE_LIMIT);
        assert_eq!(searched.q.as_deref(), Some("rust"));
    }

    #[test]
    fn toggled_sources_adds_then_removes() {
        assert_eq!(
            toggled_sources(&["hn".to_string()], "lobsters"),
            vec!["hn".to_string(), "lobsters".to_string()]
        );
        assert_eq!(
            toggled_sources(&["hn".to_string(), "lobsters".to_string()], "hn"),
            vec!["lobsters".to_string()]
        );
    }

    fn store_dir(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "boring-signal-{name}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn feed_at(path: &std::path::Path, sources: Vec<String>) -> Feed {
        Feed::new(
            Api::new(Url::parse("https://signal.boringcode.dev").unwrap()),
            Store::at(path.to_path_buf()),
            ThemeKey::Paper,
            DensityKey::Comfortable,
            sources,
        )
    }

    #[test]
    fn new_feed_restores_saved_source_filters() {
        let dir = store_dir("filters");
        let feed = feed_at(&dir.join("state.json"), vec!["hackernews".to_string()]);

        assert_eq!(feed.active_sources, vec!["hackernews".to_string()]);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn theme_and_density_changes_persist() {
        let dir = store_dir("appearance");
        let path = dir.join("state.json");
        let mut feed = feed_at(&path, Vec::new());

        feed.set_theme(ThemeKey::Ink);
        feed.set_density(DensityKey::Compact);
        let _ = feed.update(FeedMsg::ToggleSource("github".to_string()));

        let stored = Store::at(path).load();
        assert_eq!(stored.theme, ThemeKey::Ink);
        assert_eq!(stored.density, DensityKey::Compact);
        assert_eq!(stored.sources, vec!["github".to_string()]);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stale_source_responses_are_ignored() {
        let mut filtered = response(3, false);
        filtered.sources = vec!["github".to_string()];
        assert!(!response_matches(
            &filtered,
            "",
            &["hackernews".to_string()]
        ));
        assert!(response_matches(&filtered, "", &["github".to_string()]));
        assert!(!response_matches(&filtered, "", &[]));

        let mut unfiltered = response(3, false);
        unfiltered.sources = Vec::new();
        assert!(!response_matches(&unfiltered, "", &["github".to_string()]));
    }

    #[test]
    fn merged_sources_keeps_active_chips() {
        let merged = merged_sources(
            vec!["hackernews".to_string(), "github".to_string()],
            &["huggingface".to_string()],
        );
        assert_eq!(
            merged,
            vec![
                "hackernews".to_string(),
                "github".to_string(),
                "huggingface".to_string()
            ]
        );
    }

    #[test]
    fn stale_search_responses_are_ignored() {
        let mut older = response(4, false);
        older.query = Some("sud".to_string());
        assert!(!response_matches(&older, "sudoku", &[]));
        assert!(response_matches(&older, "sud", &[]));

        let mut unfiltered = response(12, true);
        unfiltered.query = Some(String::new());
        assert!(response_matches(&unfiltered, "", &[]));
        assert!(!response_matches(&unfiltered, "rust", &[]));
    }

    #[test]
    fn merge_items_replaces_on_page_zero_and_appends_after() {
        let mut items = vec![item(99)];

        let status = merge_items(&mut items, response(12, true), 0);
        assert_eq!(status, FeedStatus::Ready);
        assert_eq!(items.len(), 12);
        assert_eq!(items[0].index, 0);

        let status = merge_items(&mut items, response(12, false), 1);
        assert_eq!(status, FeedStatus::Ready);
        assert_eq!(items.len(), 24);

        let status = merge_items(&mut items, response(0, false), 0);
        assert_eq!(status, FeedStatus::Empty);
        assert!(items.is_empty());
    }
}
