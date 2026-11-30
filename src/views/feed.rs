use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Border, Element, Length, Padding, Task};
use url::Url;

use crate::client::{
    personalization_caption, Api, ApiError, Item, ItemsQuery, ItemsResponse, PersonalizeResponse,
};
use crate::icons;
use crate::navigation::{classify_navigation, Navigation};
use crate::opener;
use crate::store::{Bookmark, Store, StoredState};
use crate::style;
use crate::theme::{display_font, palette, DensityKey, Palette, ThemeKey};

pub const PAGE_LIMIT: u16 = 12;
const MAX_VISITED: usize = 200;
const SKELETON_ROWS: usize = 6;
pub const BOOKMARKS_LIMIT: usize = 500;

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
    Saved,
    ForYou,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chip {
    All,
    Source(String),
    Saved,
    ForYou,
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
    ToggleBookmark(String),
    ToggleSourceEnabled(String),
    PersonalizeLoaded(Result<PersonalizeResponse, ApiError>),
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
    pub bookmarks: Vec<Bookmark>,
    pub bookmarks_enabled: bool,
    pub interests: Vec<String>,
    pub enabled_sources: Vec<String>,
    pub article_preview: bool,
    pub mermaid: bool,
    pub caption: Option<&'static str>,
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
        let filter = reconcile_filter(
            &match sources.first() {
                Some(source) => Filter::Source(source.clone()),
                None => Filter::All,
            },
            &stored.enabled_sources,
        );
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
            bookmarks: stored.bookmarks,
            bookmarks_enabled: stored.bookmarks_enabled,
            interests: stored.interests.clone(),
            enabled_sources: stored.enabled_sources,
            article_preview: stored.article_preview,
            mermaid: stored.mermaid,
            caption: None,
            error: None,
        }
    }

    pub fn update(&mut self, message: FeedMsg) -> Task<FeedMsg> {
        match message {
            FeedMsg::Refresh => {
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.caption = None;
                Task::batch([
                    self.load_page(),
                    self.api.sources().map(FeedMsg::SourcesLoaded),
                ])
            }
            FeedMsg::SetFilter(filter) => {
                self.filter = filter;
                self.persist();
                self.page = 0;
                self.error = None;
                self.caption = None;
                if self.filter == Filter::Saved {
                    self.status = if self.bookmarks.is_empty() {
                        FeedStatus::Empty
                    } else {
                        FeedStatus::Ready
                    };
                    return Task::none();
                }
                self.status = FeedStatus::Loading;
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
                self.caption = None;
                self.load_page()
            }
            FeedMsg::ClearSearch => {
                self.search.clear();
                self.submitted_search.clear();
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.caption = None;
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
                        if !self.enabled_sources.is_empty() {
                            self.status = FeedStatus::Loading;
                            self.page = 0;
                            return self.load_page();
                        }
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
            FeedMsg::PersonalizeLoaded(result) => {
                if self.filter != Filter::ForYou {
                    return Task::none();
                }
                match result {
                    Ok(response) => {
                        self.caption = personalization_caption(response.personalization.as_deref());
                        self.has_next = response.has_next;
                        let items = ItemsResponse {
                            generated_at: response.generated_at,
                            source: None,
                            sources: Vec::new(),
                            query: None,
                            offset: 0,
                            limit: PAGE_LIMIT,
                            has_next: response.has_next,
                            items: response.items,
                        };
                        self.status = merge_items(&mut self.items, items, self.page);
                    }
                    Err(error) => {
                        self.status = FeedStatus::Error;
                        self.error = Some(error.to_string());
                    }
                }
                Task::none()
            }
            FeedMsg::ToggleBookmark(url) => {
                self.toggle_bookmark_for(&url);
                Task::none()
            }
            FeedMsg::ToggleSourceEnabled(source) => {
                toggle_enabled_source(&mut self.enabled_sources, &source, &self.sources);
                self.filter = reconcile_filter(&self.filter, &self.enabled_sources);
                self.persist();
                self.status = FeedStatus::Loading;
                self.page = 0;
                self.error = None;
                self.caption = None;
                self.load_page()
            }
        }
    }

    pub fn view(&self) -> Element<'_, FeedMsg> {
        let palette = palette(crate::theme::resolve(self.theme, self.system_dark));

        let mut content = column![]
            .spacing(style::GAP_MD)
            .push(self.header(palette))
            .push(style::hairline(palette))
            .push(self.controls(palette));

        if let Some(caption) = self.caption {
            content = content.push(text(caption).size(10.5).color(palette.muted));
        }

        content = content.push(scrollable(self.list(palette)).height(Length::Fill));

        if self.has_next {
            content = content.push(
                button(
                    container(text("View more").size(13).color(palette.accent))
                        .width(Length::Fill)
                        .center_x(Length::Fill),
                )
                .on_press(FeedMsg::ViewMore)
                .width(Length::Fill)
                .height(Length::Fixed(style::CONTROL_H))
                .padding([9.0, 0.0])
                .style(move |_, status| {
                    let hovered =
                        matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: if hovered {
                            Some(palette.accent_soft.into())
                        } else {
                            None
                        },
                        text_color: palette.accent,
                        border: Border {
                            color: palette.border,
                            width: 1.0,
                            radius: style::RADIUS_MD.into(),
                        },
                        ..button::Style::default()
                    }
                }),
            );
        }

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(style::page_padding(f32::from(TOP_PAD)))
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
                    .size(26)
                    .color(palette.text),
                text(".")
                    .font(display_font())
                    .size(26)
                    .color(palette.accent),
            ],
            Space::new().width(Length::Fill),
            icon_button(icons::lucide::refresh_cw(), FeedMsg::Refresh, palette),
            icon_button(icons::lucide::settings(), FeedMsg::OpenSettings, palette),
        ]
        .spacing(style::GAP_SM)
        .align_y(Alignment::Center)
        .into()
    }

    fn controls(&self, palette: Palette) -> Element<'_, FeedMsg> {
        if self.search_open {
            let field = text_input("Search title, summary, author, host", &self.search)
                .on_input(FeedMsg::SearchChanged)
                .on_submit(FeedMsg::SearchSubmitted)
                .size(15)
                .padding(Padding {
                    top: 0.0,
                    right: 4.0,
                    bottom: 2.0,
                    left: 4.0,
                })
                .style(underline_input_style(palette))
                .width(Length::Fill);

            let mut search_row = row![field]
                .spacing(style::GAP_XS)
                .align_y(Alignment::Center)
                .height(Length::Fixed(style::CONTROL_H));

            if !self.search.is_empty() {
                search_row = search_row.push(
                    button(text("Clear").size(10.5).color(palette.muted))
                        .on_press(FeedMsg::ClearSearch)
                        .padding([3, 6])
                        .style(icon_button_style(palette)),
                );
            }
            search_row = search_row.push(icon_button(
                icons::lucide::x(),
                FeedMsg::ToggleSearch,
                palette,
            ));

            return container(column![search_row, style::hairline(palette)].spacing(1)).into();
        }

        let mut chips = row![].spacing(style::GAP_XS).align_y(Alignment::Center);
        chips = chips.push(self.chip(Chip::All, palette));
        for source in &self.sources {
            if self.enabled_sources.is_empty() || self.enabled_sources.contains(source) {
                chips = chips.push(self.chip(Chip::Source(source.clone()), palette));
            }
        }
        if self.bookmarks_enabled {
            chips = chips.push(self.chip(Chip::Saved, palette));
        }
        if !self.interests.is_empty() {
            chips = chips.push(self.chip(Chip::ForYou, palette));
        }

        row![
            chips,
            Space::new().width(Length::Fill),
            icon_button(icons::lucide::search(), FeedMsg::ToggleSearch, palette),
        ]
        .spacing(style::GAP_SM)
        .align_y(Alignment::Center)
        .into()
    }

    fn chip(&self, chip: Chip, palette: Palette) -> Element<'_, FeedMsg> {
        let active = match (&chip, &self.filter) {
            (Chip::All, Filter::All) => true,
            (Chip::Source(source), Filter::Source(active)) => source == active,
            (Chip::Saved, Filter::Saved) => true,
            (Chip::ForYou, Filter::ForYou) => true,
            _ => false,
        };
        let next = filter_for_chip(&self.filter, &chip);

        let (source_icon, label): (Option<Element<'_, FeedMsg>>, String) = match &chip {
            Chip::All => (None, "ALL".to_string()),
            Chip::Saved => (None, "SAVED".to_string()),
            Chip::ForYou => (None, "FOR YOU".to_string()),
            Chip::Source(source) => match icons::source_icon::<FeedMsg>(source, palette) {
                Some(icon) => (Some(icon), String::new()),
                None => (None, source.to_uppercase()),
            },
        };

        let mut content = row![].spacing(5).align_y(Alignment::Center);
        if let Some(icon) = source_icon {
            content = content.push(icon);
        }
        let icon_only = label.is_empty();
        if !icon_only {
            content = content.push(text(label).size(11.5).font(iced::Font::MONOSPACE).color(
                if active {
                    palette.accent
                } else {
                    palette.muted
                },
            ));
        }

        let mut chip_button = button(content)
            .on_press(FeedMsg::SetFilter(next))
            .height(Length::Fixed(style::CONTROL_H))
            .style(move |_, _| button::Style {
                background: if active {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: palette.muted,
                border: Border {
                    color: palette.accent_soft,
                    width: 0.0,
                    radius: style::RADIUS_MD.into(),
                },
                ..button::Style::default()
            });

        chip_button = if icon_only {
            chip_button
                .width(Length::Fixed(style::CONTROL_H))
                .padding([10.5, 10.5])
        } else {
            chip_button.padding([10.0, 10.0])
        };

        chip_button.into()
    }

    fn list(&self, palette: Palette) -> Element<'_, FeedMsg> {
        if self.filter == Filter::Saved {
            return self.saved_list(palette);
        }

        match self.status {
            FeedStatus::Loading if self.items.is_empty() => self.skeletons(palette),
            FeedStatus::Error => column![
                text(self.error.as_deref().unwrap_or("Couldn't load the feed."))
                    .size(13)
                    .color(palette.muted),
                button(text("Retry").size(12).color(palette.accent))
                    .on_press(FeedMsg::Refresh)
                    .padding([6, 12])
                    .style(move |_, status| {
                        let hovered =
                            matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: Some(
                                if hovered {
                                    palette.surface_raised
                                } else {
                                    palette.surface
                                }
                                .into(),
                            ),
                            text_color: palette.accent,
                            border: Border {
                                color: palette.border,
                                width: 1.0,
                                radius: style::RADIUS_MD.into(),
                            },
                            ..button::Style::default()
                        }
                    }),
            ]
            .spacing(style::GAP_MD)
            .into(),
            _ if self.items.is_empty() => {
                text("Nothing here.").size(13).color(palette.muted).into()
            }
            _ => {
                let mut cards = column![].spacing(0);
                for (index, item) in self.items.iter().enumerate() {
                    if index > 0 {
                        cards = cards.push(style::hairline(palette));
                    }
                    cards = cards.push(self.card(item, palette));
                }
                cards.into()
            }
        }
    }

    fn card<'a>(&'a self, item: &'a Item, palette: Palette) -> Element<'a, FeedMsg> {
        let vertical = match self.density {
            DensityKey::Comfortable => style::CARD_PAD_TOP,
            DensityKey::Compact => 8.0,
        };
        let visited = is_visited(&self.visited, &item.url);

        let title = row![
            text(format!("{}.", item.index))
                .size(10.9)
                .font(iced::Font::MONOSPACE)
                .color(palette.accent)
                .width(Length::Fixed(style::INDEX_COL)),
            text(&item.title)
                .size(style::FONT_TITLE)
                .font(display_font())
                .color(if visited { palette.muted } else { palette.text }),
        ];

        let mut host_row = row![].spacing(5.0).align_y(Alignment::Center);
        if let Some(icon) = icons::source_icon::<FeedMsg>(&item.source, palette) {
            host_row = host_row.push(icon);
        }
        host_row = host_row.push(
            text(&item.host)
                .size(style::FONT_MONO)
                .font(iced::Font::MONOSPACE)
                .color(palette.muted),
        );
        host_row = host_row.push(Space::new().width(Length::Fill));
        host_row = host_row.push(self.bookmark_button(&item.url, palette));
        if let Some(comments) = &item.comments_url {
            host_row = host_row.push(
                button(icons::icon_colored(
                    icons::lucide::message_square(),
                    13.0,
                    palette.muted,
                ))
                .on_press(FeedMsg::OpenExternal(comments.clone()))
                .padding(3)
                .style(icon_button_style(palette)),
            );
        }

        let aligned = Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: style::INDEX_COL,
        };

        button(
            column![
                title,
                container(host_row).padding(aligned),
                container(
                    text(&item.brief)
                        .size(style::FONT_BRIEF)
                        .color(palette.muted)
                )
                .padding(aligned),
            ]
            .spacing(style::CARD_GAP),
        )
        .on_press(FeedMsg::OpenPreview(item.url.clone()))
        .width(Length::Fill)
        .padding(Padding {
            top: vertical,
            right: style::CARD_PAD_SIDE + 7.0,
            bottom: vertical,
            left: style::CARD_PAD_SIDE,
        })
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: if visited { palette.muted } else { palette.text },
                ..button::Style::default()
            }
        })
        .into()
    }

    fn saved_list(&self, palette: Palette) -> Element<'_, FeedMsg> {
        if self.bookmarks.is_empty() {
            return text(empty_saved_copy())
                .size(13)
                .color(palette.muted)
                .into();
        }

        let mut cards = column![].spacing(0);
        for (index, bookmark) in self.bookmarks.iter().enumerate() {
            if index > 0 {
                cards = cards.push(style::hairline(palette));
            }
            cards = cards.push(self.bookmark_card(bookmark, palette));
        }
        cards.into()
    }

    fn bookmark_card<'a>(
        &'a self,
        bookmark: &'a Bookmark,
        palette: Palette,
    ) -> Element<'a, FeedMsg> {
        let vertical = match self.density {
            DensityKey::Comfortable => style::CARD_PAD_TOP,
            DensityKey::Compact => 8.0,
        };

        let mut host_row = row![].spacing(5.0).align_y(Alignment::Center);
        if let Some(icon) = icons::source_icon::<FeedMsg>(&bookmark.source, palette) {
            host_row = host_row.push(icon);
        }
        host_row = host_row.push(
            text(&bookmark.host)
                .size(style::FONT_MONO)
                .font(iced::Font::MONOSPACE)
                .color(palette.muted),
        );
        host_row = host_row.push(Space::new().width(Length::Fill));
        host_row = host_row.push(self.bookmark_button(&bookmark.url, palette));

        let aligned = Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: style::INDEX_COL,
        };

        button(
            column![
                row![
                    Space::new().width(Length::Fixed(style::INDEX_COL)),
                    text(&bookmark.title)
                        .size(style::FONT_TITLE)
                        .font(display_font())
                        .color(palette.text),
                ],
                container(host_row).padding(aligned),
            ]
            .spacing(style::CARD_GAP),
        )
        .on_press(FeedMsg::OpenPreview(bookmark.url.clone()))
        .width(Length::Fill)
        .padding(Padding {
            top: vertical,
            right: style::CARD_PAD_SIDE + 7.0,
            bottom: vertical,
            left: style::CARD_PAD_SIDE,
        })
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: palette.text,
                ..button::Style::default()
            }
        })
        .into()
    }

    fn bookmark_button<'a>(&self, url: &str, palette: Palette) -> Element<'a, FeedMsg> {
        let saved = self.is_bookmarked(url);
        button(icons::icon_colored(
            icons::lucide::bookmark(),
            13.0,
            if saved { palette.accent } else { palette.muted },
        ))
        .on_press(FeedMsg::ToggleBookmark(url.to_string()))
        .padding(3)
        .style(icon_button_style(palette))
        .into()
    }

    fn skeletons(&self, palette: Palette) -> Element<'static, FeedMsg> {
        let mut rows = column![].spacing(0);
        for index in 0..SKELETON_ROWS {
            if index > 0 {
                rows = rows.push(style::hairline(palette));
            }
            rows = rows.push(skeleton_row(palette));
        }
        rows.into()
    }

    fn load_page(&self) -> Task<FeedMsg> {
        match self.filter {
            Filter::Saved => Task::none(),
            Filter::ForYou => self
                .api
                .personalize(
                    items_query(
                        &self.submitted_search,
                        &self.filter_sources(),
                        self.page,
                        PAGE_LIMIT,
                    ),
                    &self.interests,
                )
                .map(FeedMsg::PersonalizeLoaded),
            _ => self
                .api
                .items(items_query(
                    &self.submitted_search,
                    &self.filter_sources(),
                    self.page,
                    PAGE_LIMIT,
                ))
                .map(FeedMsg::ItemsLoaded),
        }
    }

    fn filter_sources(&self) -> Vec<String> {
        request_sources(&self.filter, &self.enabled_sources, &self.sources)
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

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|bookmark| bookmark.url == url)
    }

    fn toggle_bookmark_for(&mut self, url: &str) {
        if self.bookmarks.iter().any(|bookmark| bookmark.url == url) {
            self.bookmarks.retain(|bookmark| bookmark.url != url);
        } else if let Some(item) = self.items.iter().find(|item| item.url == url) {
            toggle_bookmark(&mut self.bookmarks, item);
        }
        self.persist();
        if self.filter == Filter::Saved {
            self.status = if self.bookmarks.is_empty() {
                FeedStatus::Empty
            } else {
                FeedStatus::Ready
            };
        }
    }

    pub fn set_article_preview(&mut self, enabled: bool) {
        self.article_preview = enabled;
        self.persist();
    }

    pub fn set_mermaid(&mut self, enabled: bool) {
        self.mermaid = enabled;
        self.persist();
    }

    pub fn set_bookmarks_enabled(&mut self, enabled: bool) -> Task<FeedMsg> {
        self.bookmarks_enabled = enabled;
        self.persist();
        if !enabled && self.filter == Filter::Saved {
            self.filter = Filter::All;
            self.status = FeedStatus::Loading;
            self.page = 0;
            return self.load_page();
        }
        Task::none()
    }

    pub fn set_interests(&mut self, interests: Vec<String>) {
        self.interests = interests;
        self.persist();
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
        let filter_source = match &self.filter {
            Filter::Source(source) => Some(source.clone()),
            _ => None,
        };
        let state = StoredState {
            theme: self.theme,
            density: self.density,
            sources: filter_source.iter().cloned().collect(),
            filter_source,
            visited: self.visited.clone(),
            bookmarks: self.bookmarks.clone(),
            bookmarks_enabled: self.bookmarks_enabled,
            article_preview: self.article_preview,
            mermaid: self.mermaid,
            interests: self.interests.clone(),
            enabled_sources: self.enabled_sources.clone(),
        };
        if let Err(error) = self.store.save(&state) {
            eprintln!("failed to save state: {error}");
        }
    }
}

fn icon_button<'a>(
    glyph: iced::widget::Text<'a>,
    message: FeedMsg,
    palette: Palette,
) -> Element<'a, FeedMsg> {
    button(icons::icon(glyph, 16.0))
        .on_press(message)
        .width(Length::Fixed(style::CONTROL_H))
        .height(Length::Fixed(style::CONTROL_H))
        .padding([9.5, 9.5])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: if hovered { palette.text } else { palette.muted },
                border: Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: style::PILL.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

fn icon_button_style(
    palette: Palette,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style + 'static {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered {
                Some(palette.accent_soft.into())
            } else {
                None
            },
            text_color: if hovered { palette.text } else { palette.muted },
            border: Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: style::RADIUS_SM.into(),
            },
            ..button::Style::default()
        }
    }
}

fn underline_input_style(
    palette: Palette,
) -> impl Fn(&iced::Theme, iced::widget::text_input::Status) -> iced::widget::text_input::Style + 'static
{
    move |_, _| iced::widget::text_input::Style {
        background: iced::Background::Color(iced::Color::TRANSPARENT),
        border: Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: palette.muted,
        placeholder: palette.muted,
        value: palette.text,
        selection: palette.accent_soft,
    }
}

pub fn is_visited(visited: &[String], url: &str) -> bool {
    visited.iter().any(|value| value == url)
}

fn skeleton_row(palette: Palette) -> Element<'static, FeedMsg> {
    let bar = move |width: Length, height: f32| -> Element<'static, FeedMsg> {
        container(Space::new().width(width).height(Length::Fixed(height)))
            .style(move |_| container::Style {
                background: Some(palette.surface_raised.into()),
                border: Border {
                    color: palette.surface_raised,
                    width: 0.0,
                    radius: 3.0.into(),
                },
                ..container::Style::default()
            })
            .into()
    };

    container(
        column![
            row![bar(Length::Fixed(18.0), 8.0), bar(Length::Fill, 12.0)].spacing(8),
            bar(Length::Fill, 9.0),
            bar(Length::Fixed(110.0), 8.0),
        ]
        .spacing(style::CARD_GAP)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: style::INDEX_COL,
        }),
    )
    .padding(Padding {
        top: style::CARD_PAD_TOP,
        right: style::CARD_PAD_SIDE + 7.0,
        bottom: style::CARD_PAD_BOTTOM,
        left: style::CARD_PAD_SIDE,
    })
    .width(Length::Fill)
    .into()
}

pub fn filter_for_chip(current: &Filter, chip: &Chip) -> Filter {
    match chip {
        Chip::All => Filter::All,
        Chip::Source(source) => match current {
            Filter::Source(active) if active == source => Filter::All,
            _ => Filter::Source(source.clone()),
        },
        Chip::Saved => Filter::Saved,
        Chip::ForYou => Filter::ForYou,
    }
}

pub fn filter_seed(stored: &StoredState) -> Vec<String> {
    match &stored.filter_source {
        Some(source) => vec![source.clone()],
        None => stored.sources.clone(),
    }
}

pub fn reconcile_filter(filter: &Filter, enabled: &[String]) -> Filter {
    match filter {
        Filter::Source(source) if !enabled.is_empty() && !enabled.contains(source) => Filter::All,
        other => other.clone(),
    }
}

pub fn request_sources(filter: &Filter, enabled: &[String], available: &[String]) -> Vec<String> {
    match filter {
        Filter::Source(source) => vec![source.clone()],
        Filter::All | Filter::ForYou | Filter::Saved => {
            if !enabled.is_empty() && enabled.len() < available.len() {
                enabled.to_vec()
            } else {
                Vec::new()
            }
        }
    }
}

pub fn toggle_enabled_source(enabled: &mut Vec<String>, source: &str, available: &[String]) {
    if enabled.is_empty() {
        // An empty set means "all"; toggling one off enables the rest.
        *enabled = available
            .iter()
            .filter(|entry| entry.as_str() != source)
            .cloned()
            .collect();
        return;
    }

    if let Some(position) = enabled.iter().position(|entry| entry == source) {
        enabled.remove(position);
    } else {
        enabled.push(source.to_string());
    }

    if enabled.len() >= available.len() {
        enabled.clear();
    }
}

pub fn toggle_bookmark(bookmarks: &mut Vec<Bookmark>, item: &Item) -> bool {
    if let Some(position) = bookmarks
        .iter()
        .position(|bookmark| bookmark.url == item.url)
    {
        bookmarks.remove(position);
        false
    } else {
        bookmarks.insert(
            0,
            Bookmark {
                url: item.url.clone(),
                title: item.title.clone(),
                source: item.source.clone(),
                host: item.host.clone(),
            },
        );
        bookmarks.truncate(BOOKMARKS_LIMIT);
        true
    }
}

pub fn empty_saved_copy() -> &'static str {
    "No saved articles yet. Tap the bookmark icon on any card to save it for later."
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
    fn bookmarks_add_remove_and_cap() {
        let mut bookmarks = Vec::new();
        assert!(toggle_bookmark(&mut bookmarks, &item(1)));
        assert!(toggle_bookmark(&mut bookmarks, &item(2)));
        assert_eq!(bookmarks.len(), 2);
        assert_eq!(bookmarks[0].url, "https://example.com/2");

        assert!(!toggle_bookmark(&mut bookmarks, &item(1)));
        assert_eq!(bookmarks.len(), 1);

        let mut full = Vec::new();
        for index in 0..501 {
            toggle_bookmark(&mut full, &item(index));
        }
        assert_eq!(full.len(), 500);
        assert_eq!(full[0].url, "https://example.com/500");
        assert!(!full
            .iter()
            .any(|bookmark| bookmark.url == "https://example.com/0"));
    }

    #[test]
    fn saved_empty_state_uses_the_web_copy() {
        assert_eq!(
            empty_saved_copy(),
            "No saved articles yet. Tap the bookmark icon on any card to save it for later."
        );
    }

    #[test]
    fn visited_matches_the_exact_url_only() {
        let visited = vec!["https://example.com/1".to_string()];
        assert!(is_visited(&visited, "https://example.com/1"));
        assert!(!is_visited(&visited, "https://example.com/2"));
        assert!(!is_visited(&[], "https://example.com/1"));
    }

    #[test]
    fn skeleton_loading_reserves_six_rows() {
        assert_eq!(SKELETON_ROWS, 6);
    }

    #[test]
    fn a_filter_on_a_disabled_source_falls_back_to_all() {
        let enabled = ["hackernews".to_string(), "github".to_string()];
        assert_eq!(
            reconcile_filter(&Filter::Source("huggingface".to_string()), &enabled),
            Filter::All
        );
        assert_eq!(
            reconcile_filter(&Filter::Source("github".to_string()), &enabled),
            Filter::Source("github".to_string())
        );
        assert_eq!(
            reconcile_filter(&Filter::Source("github".to_string()), &[]),
            Filter::Source("github".to_string())
        );
    }

    #[test]
    fn toggling_a_source_maintains_the_enabled_set() {
        let available = ["hn".to_string(), "gh".to_string(), "hf".to_string()];
        let mut enabled = Vec::new();

        toggle_enabled_source(&mut enabled, "hf", &available);
        assert_eq!(enabled, vec!["hn".to_string(), "gh".to_string()]);

        toggle_enabled_source(&mut enabled, "hf", &available);
        assert!(enabled.is_empty());

        toggle_enabled_source(&mut enabled, "gh", &available);
        assert_eq!(enabled, vec!["hn".to_string(), "hf".to_string()]);
    }

    #[test]
    fn request_sources_respects_filter_and_enabled_set() {
        let available = ["hackernews".to_string(), "github".to_string()];
        assert_eq!(
            request_sources(&Filter::Source("github".to_string()), &[], &available),
            vec!["github".to_string()]
        );
        assert!(request_sources(&Filter::All, &[], &available).is_empty());
        assert_eq!(
            request_sources(&Filter::All, &["github".to_string()], &available),
            vec!["github".to_string()]
        );
        assert!(request_sources(
            &Filter::All,
            &["hackernews".to_string(), "github".to_string()],
            &available
        )
        .is_empty());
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
    fn new_feed_restores_saved_source_filters() {
        let dir = store_dir("filters");
        let feed = feed_at(&dir.join("state.json"), vec!["hackernews".to_string()]);

        assert_eq!(feed.filter, Filter::Source("hackernews".to_string()));
        assert!(feed.search.is_empty());
        assert!(!feed.search_open);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn enabled_subset_never_becomes_the_restored_filter() {
        let dir = store_dir("enabled-relaunch");
        let path = dir.join("state.json");
        let mut feed = feed_at(&path, Vec::new());
        feed.sources = vec![
            "hackernews".to_string(),
            "github".to_string(),
            "huggingface".to_string(),
        ];

        let _ = feed.update(FeedMsg::ToggleSourceEnabled("github".to_string()));
        assert_eq!(feed.filter, Filter::All);

        let stored = Store::at(path).load();
        assert!(stored.filter_source.is_none());
        assert!(stored.sources.is_empty());
        assert_eq!(
            stored.enabled_sources,
            vec!["hackernews".to_string(), "huggingface".to_string()]
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn filter_seed_prefers_the_new_field_and_falls_back_to_legacy_sources() {
        let mut stored = StoredState::default();
        stored.sources = vec!["github".to_string()];
        assert_eq!(filter_seed(&stored), vec!["github".to_string()]);

        stored.filter_source = Some("hackernews".to_string());
        assert_eq!(filter_seed(&stored), vec!["hackernews".to_string()]);

        stored.filter_source = None;
        stored.sources.clear();
        assert!(filter_seed(&stored).is_empty());
    }

    #[test]
    fn personalize_responses_are_ignored_off_the_for_you_filter() {
        let dir = store_dir("personalize-guard");
        let mut feed = feed_at(&dir.join("state.json"), Vec::new());
        feed.items = vec![item(1)];
        feed.status = FeedStatus::Ready;

        let response = PersonalizeResponse {
            generated_at: None,
            personalization: Some("llm".to_string()),
            has_next: false,
            items: vec![item(2)],
        };
        let _ = feed.update(FeedMsg::PersonalizeLoaded(Ok(response)));

        assert_eq!(feed.items.len(), 1);
        assert_eq!(feed.items[0].index, 1);
        assert!(feed.caption.is_none());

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
