use url::Url;

pub const PRODUCTION_URL: &str = "https://signal.boringcode.dev";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    Internal,
    External,
    Ignore,
}

pub fn app_url_from_env(value: Option<&str>) -> Url {
    value
        .and_then(|raw| Url::parse(raw.trim()).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
        .unwrap_or_else(|| Url::parse(PRODUCTION_URL).expect("valid production URL"))
}

pub fn classify_navigation(target: &Url, app_url: &Url) -> Navigation {
    if !matches!(target.scheme(), "http" | "https") {
        return Navigation::Ignore;
    }
    if target.origin() == app_url.origin() {
        Navigation::Internal
    } else {
        Navigation::External
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    #[test]
    fn defaults_to_production_url() {
        let production = Url::parse(PRODUCTION_URL).unwrap();
        assert_eq!(app_url_from_env(None).origin(), production.origin());
        assert_eq!(
            app_url_from_env(Some("not a url")).origin(),
            production.origin()
        );
        assert_eq!(
            app_url_from_env(Some("ftp://example.com")).origin(),
            production.origin()
        );
    }

    #[test]
    fn accepts_local_http_override() {
        assert_eq!(
            app_url_from_env(Some("http://127.0.0.1:8788")).as_str(),
            "http://127.0.0.1:8788/"
        );
    }

    #[test]
    fn same_origin_is_internal() {
        let app = url("https://signal.boringcode.dev");
        assert_eq!(
            classify_navigation(&url("https://signal.boringcode.dev/?source=github"), &app),
            Navigation::Internal
        );
        assert_eq!(
            classify_navigation(
                &url("https://signal.boringcode.dev/static/style.css?v=1"),
                &app
            ),
            Navigation::Internal
        );
    }

    #[test]
    fn other_origins_are_external() {
        let app = url("https://signal.boringcode.dev");
        assert_eq!(
            classify_navigation(&url("https://github.com/boringcode-dev"), &app),
            Navigation::External
        );
        assert_eq!(
            classify_navigation(&url("https://signal.boringcode.dev:8443/"), &app),
            Navigation::External
        );
        assert_eq!(
            classify_navigation(&url("http://signal.boringcode.dev/"), &app),
            Navigation::External
        );
        assert_eq!(
            classify_navigation(&url("https://news.ycombinator.com/item?id=1"), &app),
            Navigation::External
        );
    }

    #[test]
    fn non_http_schemes_are_ignored() {
        let app = url("https://signal.boringcode.dev");
        assert_eq!(
            classify_navigation(&url("mailto:hi@boringcode.dev"), &app),
            Navigation::Ignore
        );
        assert_eq!(
            classify_navigation(&url("about:blank"), &app),
            Navigation::Ignore
        );
        assert_eq!(
            classify_navigation(&url("file:///etc/passwd"), &app),
            Navigation::Ignore
        );
    }
}
