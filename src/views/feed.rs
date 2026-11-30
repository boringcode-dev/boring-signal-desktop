use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Border, Element, Length, Padding, Task};
use url::Url;

use crate::client::{Api, ApiError, Item, ItemsQuery, ItemsResponse};
use crate::navigation::{classify_navigation, Navigation};
use crate::opener;
use crate::store::{Store, StoredState};
use crate::theme::{display_font, palette, DensityKey, Palette, ThemeKey};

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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Source(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chip {
    All,
    Source(String),
}

#[derive(Debug, Clone)]
pub enum FeedMsg {
    Refresh,
    ItemsLoaded(Result<ItemsResponse, ApiError>),
    SourcesLoaded(Result<Vec<String>, ApiError>),
    SearchChanged(String),
    SearchSubmitted,
    ClearSearch,
    ToggleSearch,
    SetFilter(Filter),
    ViewMore,
    OpenPreview(String),
    OpenExternal(String),
    OpenSettings,
}

pub struct Feed {
    pub api: Api,
    pub store: Store,
    pub status: FeedStatus,
    pub items: Vec<Item>,
    pub sources: Vec<String>,
    pub search: String,
    pub submitted_search: String,
    pub search_open: bool,
    pub filter: Filter,
    pub page: u32,
    pub has_next: bool,
    pub theme: ThemeKey,
    pub system_dark: bool,
    pub density: DensityKey,
    pub visited: Vec<String>,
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
        let stored = store.load();
        let filter = match sources.first() {
            Some(source) => Filter::Source(source.clone()),
            None => Filter::All,
        };
        Feed {
            api,
            store,
            status: FeedStatus::Loading,
            items: Vec::new(),
            sources,
            search: String::new(),
            submitted_search: String::new(),
            search_open: false,
            filter,
            page: 0,
            has_next: false,
            theme,
            system_dark: false,
            density,
            visited: stored.visited,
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
            FeedMsg::SetFilter(filter) => {
                self.filter = filter;
                self.persist();
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.load_page()
            }
            FeedMsg::SearchChanged(value) => {
                self.search = value;
                Task::none()
            }
            FeedMsg::SearchSubmitted => {
                self.submitted_search = self.search.trim().to_string();
                self.search_open = self.search_open && self.submitted_search.is_empty();
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.load_page()
            }
            FeedMsg::ClearSearch => {
                self.search.clear();
                self.submitted_search.clear();
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.load_page()
            }
            FeedMsg::ToggleSearch => {
                self.search_open = !self.search_open;
                Task::none()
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
                            && !response_matches(
                                &response,
                                &self.submitted_search,
                                &self.filter_sources(),
                            )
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
                        self.sources = merged_sources(sources, &self.filter_sources());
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
            FeedMsg::OpenSettings => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, FeedMsg> {
        let palette = palette(crate::theme::resolve(self.theme, self.system_dark));

        let mut content = column![]
            .spacing(8)
            .push(self.header(palette))
            .push(hairline(palette))
            .push(self.controls(palette));

        content = content.push(scrollable(self.list(palette)).height(Length::Fill));

        if self.has_next {
            content = content.push(
                button(text("View more").size(13).font(display_font()))
                    .on_press(FeedMsg::ViewMore)
                    .width(Length::Fill)
                    .padding(8)
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: palette.accent,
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

    fn header(&self, palette: Palette) -> Element<'_, FeedMsg> {
        row![
            row![
                text("signal")
                    .font(display_font())
                    .size(23)
                    .color(palette.text),
                text(".")
                    .font(display_font())
                    .size(23)
                    .color(palette.accent),
            ],
            Space::new().width(Length::Fill),
            small_button("↻", FeedMsg::Refresh, palette),
            small_button("⚙", FeedMsg::OpenSettings, palette),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    }

    fn controls(&self, palette: Palette) -> Element<'_, FeedMsg> {
        if self.search_open {
            let mut field = row![
                text_input("Search title, summary, author, host", &self.search)
                    .on_input(FeedMsg::SearchChanged)
                    .on_submit(FeedMsg::SearchSubmitted)
                    .padding(8)
                    .width(Length::Fill)
            ]
            .spacing(4)
            .align_y(Alignment::Center);

            if !self.search.is_empty() {
                field = field.push(small_button("Clear", FeedMsg::ClearSearch, palette));
            }
            field = field.push(small_button("Done", FeedMsg::ToggleSearch, palette));

            return field.into();
        }

        let mut chips = row![].spacing(4).align_y(Alignment::Center);
        chips = chips.push(self.chip(Chip::All, palette));
        for source in &self.sources {
            chips = chips.push(self.chip(Chip::Source(source.clone()), palette));
        }

        row![
            chips,
            Space::new().width(Length::Fill),
            small_button("Search", FeedMsg::ToggleSearch, palette),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    }

    fn chip(&self, chip: Chip, palette: Palette) -> Element<'_, FeedMsg> {
        let active = match (&chip, &self.filter) {
            (Chip::All, Filter::All) => true,
            (Chip::Source(source), Filter::Source(active)) => source == active,
            _ => false,
        };
        let label = match &chip {
            Chip::All => "ALL".to_string(),
            Chip::Source(source) => {
                let mark = source_mark(source);
                if mark.is_empty() {
                    source.to_uppercase()
                } else {
                    mark
                }
            }
        };
        let next = filter_for_chip(&self.filter, &chip);

        button(
            text(label)
                .size(10)
                .font(iced::Font::MONOSPACE)
                .color(if active {
                    palette.accent
                } else {
                    palette.muted
                }),
        )
        .on_press(FeedMsg::SetFilter(next))
        .padding([5, 7])
        .style(move |_, _| button::Style {
            background: if active {
                Some(palette.accent_soft.into())
            } else {
                None
            },
            text_color: palette.muted,
            ..button::Style::default()
        })
        .into()
    }

    fn list(&self, palette: Palette) -> Element<'_, FeedMsg> {
        match self.status {
            FeedStatus::Loading if self.items.is_empty() => {
                column![text("Loading…").size(12).color(palette.muted),]
                    .spacing(6)
                    .into()
            }
            FeedStatus::Error => column![
                text(self.error.as_deref().unwrap_or("Couldn't load the feed."))
                    .size(12)
                    .color(palette.muted),
                button(text("Retry").size(12))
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
            _ if self.items.is_empty() => {
                text("Nothing here.").size(12).color(palette.muted).into()
            }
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
            text(&item.title)
                .size(14)
                .font(display_font())
                .color(palette.text),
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
                    background: if hovered {
                        Some(palette.surface_raised.into())
                    } else {
                        Some(palette.surface.into())
                    },
                    text_color: palette.text,
                    border: card_border(palette),
                    ..button::Style::default()
                }
            })
            .into()
    }

    fn load_page(&self) -> Task<FeedMsg> {
        self.api
            .items(items_query(
                &self.submitted_search,
                &self.filter_sources(),
                self.page,
                PAGE_LIMIT,
            ))
            .map(FeedMsg::ItemsLoaded)
    }

    fn filter_sources(&self) -> Vec<String> {
        match &self.filter {
            Filter::All => Vec::new(),
            Filter::Source(source) => vec![source.clone()],
        }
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
            sources: self.filter_sources(),
            visited: self.visited.clone(),
        };
        if let Err(error) = self.store.save(&state) {
            eprintln!("failed to save state: {error}");
        }
    }
}

fn small_button(
    label: &'static str,
    message: FeedMsg,
    palette: Palette,
) -> Element<'static, FeedMsg> {
    button(text(label).size(12).color(palette.muted))
        .on_press(message)
        .padding([4, 7])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: if hovered { palette.text } else { palette.muted },
                ..button::Style::default()
            }
        })
        .into()
}

fn hairline(palette: Palette) -> Element<'static, FeedMsg> {
    container(Space::new().height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(palette.border.into()),
            ..container::Style::default()
        })
        .into()
}

fn card_border(palette: Palette) -> Border {
    Border {
        color: palette.border,
        width: 1.0,
        radius: 8.0.into(),
    }
}

pub fn filter_for_chip(current: &Filter, chip: &Chip) -> Filter {
    match chip {
        Chip::All => Filter::All,
        Chip::Source(source) => match current {
            Filter::Source(active) if active == source => Filter::All,
            _ => Filter::Source(source.clone()),
        },
    }
}

pub fn source_mark(source: &str) -> String {
    match source {
        "hackernews" => "HN".to_string(),
        "github" => "GH".to_string(),
        "huggingface" => "HF".to_string(),
        other => other.chars().take(2).collect::<String>().to_uppercase(),
    }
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

pub fn merged_sources(mut available: Vec<String>, active: &[String]) -> Vec<String> {
    for source in active {
        if !available.iter().any(|value| value == source) {
            available.push(source.clone());
        }
    }
    available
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
    fn source_chip_toggles_back_to_all() {
        assert_eq!(
            filter_for_chip(&Filter::All, &Chip::Source("github".to_string())),
            Filter::Source("github".to_string())
        );
        assert_eq!(
            filter_for_chip(
                &Filter::Source("github".to_string()),
                &Chip::Source("github".to_string())
            ),
            Filter::All
        );
        assert_eq!(
            filter_for_chip(
                &Filter::Source("github".to_string()),
                &Chip::Source("hackernews".to_string())
            ),
            Filter::Source("hackernews".to_string())
        );
        assert_eq!(
            filter_for_chip(&Filter::Source("github".to_string()), &Chip::All),
            Filter::All
        );
    }

    #[test]
    fn source_marks_cover_known_sources_and_fall_back() {
        assert_eq!(source_mark("hackernews"), "HN");
        assert_eq!(source_mark("github"), "GH");
        assert_eq!(source_mark("huggingface"), "HF");
        assert_eq!(source_mark("lobsters"), "LO");
    }

    #[test]
    fn new_feed_restores_saved_source_filters() {
        let dir = store_dir("filters");
        let feed = feed_at(&dir.join("state.json"), vec!["hackernews".to_string()]);

        assert_eq!(feed.filter, Filter::Source("hackernews".to_string()));
        assert!(feed.search.is_empty());
        assert!(!feed.search_open);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn theme_and_density_changes_persist() {
        let dir = store_dir("appearance");
        let path = dir.join("state.json");
        let mut feed = feed_at(&path, Vec::new());

        feed.set_theme(ThemeKey::Ink);
        feed.set_density(DensityKey::Compact);
        let _ = feed.update(FeedMsg::SetFilter(Filter::Source("github".to_string())));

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
