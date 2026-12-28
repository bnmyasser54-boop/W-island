//! Search bar service: smart keyword prefixes (e.g. `yt cute cat`),
//! a list of built-in search engines / sites, user-defined sites, and
//! automatic high-quality favicon fetching with an on-disk cache.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// One searchable site / engine.
///
/// * `keyword` — the short prefix the user types (e.g. `yt`). Matching is
///   case-insensitive and the keyword is removed from the query text once a
///   space follows it.
/// * `home_url` — opened when the keyword is used without a query, and also
///   opened directly when the site has no search format.
/// * `search_url_format` — URL template containing `%s` (or `{query}`) which
///   is replaced with the URL-encoded query. Empty means "open the site".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchSite {
    pub keyword: String,
    pub name: String,
    pub home_url: String,
    #[serde(default)]
    pub search_url_format: String,
    #[serde(default)]
    pub builtin: bool,
}

impl SearchSite {
    pub fn new(keyword: &str, name: &str, home_url: &str, search_url_format: &str, builtin: bool) -> Self {
        Self {
            keyword: keyword.trim().to_lowercase(),
            name: name.trim().to_string(),
            home_url: home_url.trim().to_string(),
            search_url_format: search_url_format.trim().to_string(),
            builtin,
        }
    }

    pub fn has_search(&self) -> bool {
        !self.search_url_format.trim().is_empty()
    }

    /// Hostname used for favicon lookups (from the home URL).
    pub fn host(&self) -> String {
        host_of_url(&self.home_url)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchIconMode {
    /// Left icon always shows the active engine/site favicon.
    FollowEngine,
    /// Left icon is always the unified app search icon.
    Unified,
}

impl SearchIconMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "unified" => Self::Unified,
            _ => Self::FollowEngine,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FollowEngine => "follow",
            Self::Unified => "unified",
        }
    }
}

/// The list of built-in engines/sites shipped with the app.
pub fn builtin_sites() -> Vec<SearchSite> {
    let mut v = Vec::new();
    let mut add = |keyword: &str, name: &str, home: &str, fmt: &str| {
        v.push(SearchSite::new(keyword, name, home, fmt, true));
    };
    add("g", "Google", "https://www.google.com/", "https://www.google.com/search?q=%s");
    add("b", "Bing", "https://www.bing.com/", "https://www.bing.com/search?q=%s");
    add("ddg", "DuckDuckGo", "https://duckduckgo.com/", "https://duckduckgo.com/?q=%s");
    add("yt", "YouTube", "https://www.youtube.com/", "https://www.youtube.com/results?search_query=%s");
    add("gh", "GitHub", "https://github.com/", "https://github.com/search?q=%s&type=repositories");
    add("wiki", "Wikipedia", "https://www.wikipedia.org/", "https://en.wikipedia.org/wiki/Special:Search?search=%s");
    add("amz", "Amazon", "https://www.amazon.com/", "https://www.amazon.com/s?k=%s");
    add("x", "X", "https://x.com/", "https://x.com/search?q=%s");
    add("so", "Stack Overflow", "https://stackoverflow.com/", "https://stackoverflow.com/search?q=%s");
    add("map", "Google Maps", "https://maps.google.com/", "https://www.google.com/maps/search/%s");
    add("trans", "Google Translate", "https://translate.google.com/", "https://translate.google.com/?sl=auto&tl=en&text=%s");
    add("r", "Reddit", "https://www.reddit.com/", "https://www.reddit.com/search/?q=%s");
    v
}

/// Parse a raw search-bar text into (site, query).
///
/// * `"yt cute cat"` -> (YouTube, "cute cat")
/// * `"yt"` / `"yt "` -> (YouTube, "") — caller opens the homepage.
/// * `"cute cat"` -> (default site, "cute cat")
/// * `"ytcute"` -> (default site, "ytcute") — keyword only matches when it is
///   the whole text or is followed by whitespace.
pub fn parse_query<'a>(text: &str, sites: &'a [SearchSite], default_idx: usize) -> Option<(&'a SearchSite, String)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    // First whitespace-delimited token, if it is a known keyword.
    let first_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    let first = &trimmed[..first_end];
    if let Some(site) = sites.iter().find(|s| s.keyword.eq_ignore_ascii_case(first)) {
        let rest = trimmed[first_end..].trim_start();
        return Some((site, rest.to_string()));
    }
    let default = sites.get(default_idx).or_else(|| sites.first())?;
    Some((default, trimmed.to_string()))
}

/// Split the raw search text into (consumed_prefix_chars, query_text).
/// The keyword prefix (plus one following space) is consumed once typed:
/// `"yt cute cat"` -> (3, "cute cat"). Without a keyword, (0, full text).
pub fn split_prefix(text: &str, sites: &[SearchSite]) -> (usize, String) {
    let trimmed_start = text.len() - text.trim_start().len();
    let rest = &text[trimmed_start..];
    let first_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let first = &rest[..first_end];
    if !first.is_empty() && sites.iter().any(|s| s.keyword.eq_ignore_ascii_case(first)) {
        let after = &rest[first_end..];
        let skipped = after.len() - after.trim_start().len();
        let query = after.trim_start().to_string();
        return (trimmed_start + first_end + skipped, query);
    }
    (0, text.to_string())
}

/// The text shown inside the search bar: the query only (keyword consumed).
pub fn display_text(text: &str, sites: &[SearchSite]) -> String {
    split_prefix(text, sites).1
}

/// Caret position within the displayed text, given the caret char index in
/// the raw text.
pub fn display_caret(text: &str, caret_chars: usize, sites: &[SearchSite]) -> usize {
    let (consumed, query) = split_prefix(text, sites);
    let qlen = query.chars().count();
    caret_chars.saturating_sub(consumed).min(qlen)
}

/// Build the URL to open for a site + query.
/// Empty query (or a site without a search format) opens the homepage.
pub fn build_url(site: &SearchSite, query: &str) -> String {
    let q = query.trim();
    if q.is_empty() || !site.has_search() {
        return site.home_url.clone();
    }
    let encoded = crate::lyrics::http::url_encode(q);
    let fmt = site.search_url_format.trim();
    if let Some(pos) = fmt.find("%s") {
        let mut out = String::with_capacity(fmt.len() + encoded.len());
        out.push_str(&fmt[..pos]);
        out.push_str(&encoded);
        out.push_str(&fmt[pos + 2..]);
        out
    } else if let Some(pos) = fmt.find("{query}") {
        let mut out = String::with_capacity(fmt.len() + encoded.len());
        out.push_str(&fmt[..pos]);
        out.push_str(&encoded);
        out.push_str(&fmt[pos + 7..]);
        out
    } else if fmt.contains("%q") {
        fmt.replace("%q", &encoded)
    } else {
        // No placeholder: fall back to appending the query.
        format!("{}?q={}", fmt.trim_end_matches('/'), encoded)
    }
}

/// Extract the hostname from a URL (`https://www.example.com/a?b` -> `www.example.com`).
pub fn host_of_url(url: &str) -> String {
    let u = url.trim();
    let after_scheme = match u.find("://") {
        Some(i) => &u[i + 3..],
        None => u,
    };
    let end = after_scheme
        .find(|c| c == '/' || c == '?' || c == '#' || c == ':')
        .unwrap_or(after_scheme.len());
    let host = &after_scheme[..end];
    // Strip userinfo if present.
    let host = match host.rfind('@') {
        Some(i) => &host[i + 1..],
        None => host,
    };
    host.trim().to_lowercase()
}

/// Normalize a user-entered home URL: add https:// when missing.
pub fn normalize_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    if t.contains("://") {
        t.to_string()
    } else {
        format!("https://{t}")
    }
}

const FAVICON_MAX_BYTES: usize = 512 * 1024;

/// Candidate favicon endpoints, best quality first.
fn favicon_candidates(host: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if host.is_empty() {
        return out;
    }
    // Direct /favicon.ico on the site itself.
    out.push((host.to_string(), "/favicon.ico".to_string()));
    // High-resolution icon services.
    out.push((
        "www.google.com".to_string(),
        format!("/s2/favicons?domain={host}&sz=128"),
    ));
    out.push((
        "icons.duckduckgo.com".to_string(),
        format!("/ip3/{host}.ico"),
    ));
    out
}

fn looks_like_image(bytes: &[u8]) -> bool {
    if bytes.len() < 8 {
        return false;
    }
    // PNG
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        return true;
    }
    // JPEG
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return true;
    }
    // ICO
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) || bytes.starts_with(&[0x00, 0x00, 0x02, 0x00]) {
        return true;
    }
    // GIF / BMP / WebP
    if bytes.starts_with(b"GIF8") || bytes.starts_with(b"BM") {
        return true;
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return true;
    }
    // SVG (text) — WIC may decode it on Windows 11; accept and let the
    // decoder decide.
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
    if head.contains("<svg") {
        return true;
    }
    false
}

/// Fetch the best favicon for a host. Tries the site's own `/favicon.ico`
/// first, then high-resolution icon services. Returns raw image bytes.
pub fn fetch_favicon(host: &str, cancel: &AtomicBool) -> Option<Vec<u8>> {
    let deadline = Instant::now() + Duration::from_secs(6);
    let headers = "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36\r\nAccept: image/*,*/*;q=0.8\r\n";
    for (h, path) in favicon_candidates(host) {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        if let Some((status, bytes)) = crate::lyrics::http::http_get_with_limit(
            &h,
            443,
            true,
            &path,
            headers,
            cancel,
            deadline,
            FAVICON_MAX_BYTES,
        ) {
            if (200..300).contains(&status) && looks_like_image(&bytes) {
                return Some(bytes);
            }
        }
    }
    None
}

/// Cache the fetched favicon bytes on disk so we only download once.
pub fn favicon_cache_path(host: &str) -> Option<std::path::PathBuf> {
    let safe: String = host
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    if safe.is_empty() {
        return None;
    }
    // Cache directory beside wacisland.json.
    let mut dir = crate::config::AppConfig::config_path();
    dir.set_file_name("favicon-cache");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(format!("{safe}.ico")))
}

pub fn read_cached_favicon(host: &str) -> Option<Vec<u8>> {
    let path = favicon_cache_path(host)?;
    std::fs::read(path).ok().filter(|b| looks_like_image(b))
}

pub fn write_cached_favicon(host: &str, bytes: &[u8]) {
    if let Some(path) = favicon_cache_path(host) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, bytes);
    }
}

/// Shared, thread-safe holder for the favicon bytes keyed by host, filled by
/// background fetch threads and consumed by the renderer.
pub type FaviconStore = Arc<std::sync::Mutex<std::collections::HashMap<String, Option<Arc<Vec<u8>>>>>>;

pub fn new_favicon_store() -> FaviconStore {
    Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sites() -> Vec<SearchSite> {
        builtin_sites()
    }

    #[test]
    fn parse_keyword_prefix() {
        let s = sites();
        let (site, q) = parse_query("yt cute cat", &s, 0).unwrap();
        assert_eq!(site.keyword, "yt");
        assert_eq!(q, "cute cat");
        let (site, q) = parse_query("YT  hello", &s, 0).unwrap();
        assert_eq!(site.keyword, "yt");
        assert_eq!(q, "hello");
    }

    #[test]
    fn parse_bare_keyword_is_empty_query() {
        let s = sites();
        let (site, q) = parse_query("yt", &s, 0).unwrap();
        assert_eq!(site.keyword, "yt");
        assert_eq!(q, "");
        let (site, q) = parse_query("yt ", &s, 0).unwrap();
        assert_eq!(q, "");
    }

    #[test]
    fn parse_default_engine() {
        let s = sites();
        let (site, q) = parse_query("cute cat", &s, 0).unwrap();
        assert_eq!(site.keyword, "g");
        assert_eq!(q, "cute cat");
    }

    #[test]
    fn parse_keyword_inside_word_not_matched() {
        let s = sites();
        let (site, q) = parse_query("ytcute", &s, 0).unwrap();
        assert_eq!(site.keyword, "g");
        assert_eq!(q, "ytcute");
    }

    #[test]
    fn build_url_search_and_homepage() {
        let s = sites();
        let yt = s.iter().find(|x| x.keyword == "yt").unwrap();
        assert_eq!(
            build_url(yt, "cute cat"),
            "https://www.youtube.com/results?search_query=cute%20cat"
        );
        assert_eq!(build_url(yt, ""), "https://www.youtube.com/");
        assert_eq!(build_url(yt, "  "), "https://www.youtube.com/");
    }

    #[test]
    fn build_url_open_only_site() {
        let site = SearchSite::new("ex", "Example", "https://example.com/", "", false);
        assert_eq!(build_url(&site, "anything"), "https://example.com/");
    }

    #[test]
    fn split_prefix_consumes_keyword() {
        let s = sites();
        assert_eq!(split_prefix("yt cute cat", &s), (3, "cute cat".to_string()));
        assert_eq!(split_prefix("yt", &s), (2, String::new()));
        assert_eq!(split_prefix("cute cat", &s), (0, "cute cat".to_string()));
        assert_eq!(display_text("yt cute", &s), "cute");
        assert_eq!(display_caret("yt cute", 5, &s), 2);
        assert_eq!(display_caret("yt cute", 1, &s), 0);
    }

    #[test]
    fn host_extraction() {
        assert_eq!(host_of_url("https://www.youtube.com/results"), "www.youtube.com");
        assert_eq!(host_of_url("example.com/path"), "example.com");
        assert_eq!(host_of_url("https://sub.example.com:8443/x"), "sub.example.com");
        assert_eq!(host_of_url(""), "");
    }

    #[test]
    fn normalize_url_adds_scheme() {
        assert_eq!(normalize_url("example.com"), "https://example.com");
        assert_eq!(normalize_url("http://example.com"), "http://example.com");
        assert_eq!(normalize_url("  "), "");
    }

    #[test]
    fn looks_like_image_detects_formats() {
        assert!(looks_like_image(&[0x89, 0x50, 0x4E, 0x47, 0, 0, 0, 0]));
        assert!(looks_like_image(&[0xFF, 0xD8, 0xFF, 0, 0, 0, 0, 0]));
        assert!(looks_like_image(&[0, 0, 1, 0, 0, 0, 0, 0]));
        assert!(!looks_like_image(b"<html>404</html>"));
    }
}
