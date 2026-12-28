//! Wikipedia knowledge card for the search bar: a short summary (title,
//! description, extract) plus a thumbnail for the last plain search query —
//! the same shape as the info box a search engine shows above its results.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct KnowledgeCard {
    /// The query this card answers.
    pub query: String,
    /// Wikipedia language code: "ar" or "en".
    pub lang: String,
    pub title: String,
    /// One-line description ("Species of flowering plant").
    pub description: String,
    /// The summary paragraph (plain text).
    pub extract: String,
    /// Article URL, opened by the source link.
    pub page_url: String,
    /// Thumbnail bytes (JPEG/PNG), if the page has one.
    pub image: Option<Arc<Vec<u8>>>,
}

impl KnowledgeCard {
    /// Cache key for the decoded thumbnail.
    pub fn image_key(&self) -> String {
        format!("{}|{}", self.lang, self.title)
    }
}

/// True when the text contains Arabic characters — pick the Arabic Wikipedia.
pub fn has_arabic(text: &str) -> bool {
    text.chars().any(crate::search::is_rtl_char)
}

/// Split an absolute URL into (host, path-with-query).
fn split_url(url: &str) -> Option<(String, String)> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    match rest.find('/') {
        Some(i) => Some((rest[..i].to_string(), rest[i..].to_string())),
        None => Some((rest.to_string(), "/".to_string())),
    }
}

/// First page of a `/w/rest.php/v1/search/page` response:
/// (key, title, description, excerpt, thumbnail URL).
pub fn parse_search_page(body: &[u8]) -> Option<(String, String, String, String, String)> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let page = v.get("pages")?.get(0)?;
    let key = page.get("key")?.as_str()?.trim().to_string();
    if key.is_empty() {
        return None;
    }
    let text = |field: &str| -> String {
        page.get(field)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let thumb = page
        .get("thumbnail")
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string();
    Some((
        key.clone(),
        {
            let t = text("title");
            if t.is_empty() { key } else { t }
        },
        text("description"),
        text("excerpt"),
        thumb,
    ))
}

/// A `/api/rest_v1/page/summary/{title}` response:
/// (title, description, extract, page URL, thumbnail URL).
pub fn parse_summary(body: &[u8]) -> Option<(String, String, String, String, String)> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let get = |path: &[&str]| -> String {
        let mut cur = &v;
        for key in path {
            match cur.get(key) {
                Some(next) => cur = next,
                None => return String::new(),
            }
        }
        cur.as_str().unwrap_or("").to_string()
    };
    let extract = get(&["extract"]);
    if extract.trim().is_empty() {
        return None;
    }
    Some((
        get(&["title"]),
        get(&["description"]),
        extract,
        get(&["content_urls", "desktop", "page"]),
        get(&["thumbnail", "source"]),
    ))
}

/// Fetch the Wikipedia knowledge card for `query`. Blocking — call it on a
/// worker thread. Returns None when nothing sensible was found.
pub fn fetch(query: &str, cancel: &AtomicBool) -> Option<KnowledgeCard> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    let lang = if has_arabic(q) { "ar" } else { "en" };
    let host = format!("{lang}.wikipedia.org");
    let deadline = Instant::now() + Duration::from_secs(8);
    let headers = "User-Agent: Wacisland\r\nAccept: application/json\r\n";

    // 1. Find the best matching page.
    let path = format!(
        "/w/rest.php/v1/search/page?q={}&limit=1",
        crate::lyrics::http::url_encode(q)
    );
    let (status, body) = crate::lyrics::http::http_get_with_limit(
        &host,
        443,
        true,
        &path,
        headers,
        cancel,
        deadline,
        256 * 1024,
    )?;
    if !(200..300).contains(&status) || cancel.load(Ordering::Relaxed) {
        return None;
    }
    let (key, title, description, excerpt, mut image_url) = parse_search_page(&body)?;

    let mut card = KnowledgeCard {
        query: q.to_string(),
        lang: lang.to_string(),
        title,
        description,
        extract: excerpt,
        page_url: format!(
            "https://{host}/wiki/{}",
            crate::lyrics::http::url_encode(&key)
        ),
        image: None,
    };

    // 2. The page summary has the full extract and a bigger thumbnail.
    let path = format!(
        "/api/rest_v1/page/summary/{}",
        crate::lyrics::http::url_encode(&key)
    );
    if let Some((status, body)) = crate::lyrics::http::http_get_with_limit(
        &host,
        443,
        true,
        &path,
        headers,
        cancel,
        deadline,
        256 * 1024,
    ) {
        if (200..300).contains(&status) {
            if let Some((t, d, e, url, thumb)) = parse_summary(&body) {
                if !t.is_empty() {
                    card.title = t;
                }
                if !d.is_empty() {
                    card.description = d;
                }
                if !e.is_empty() {
                    card.extract = e;
                }
                if !url.is_empty() {
                    card.page_url = url;
                }
                if !thumb.is_empty() {
                    image_url = thumb;
                }
            }
        }
    }

    // 3. Thumbnail bytes (optional — the card still works without it).
    if !image_url.is_empty() && !cancel.load(Ordering::Relaxed) {
        let url = if image_url.starts_with("//") {
            format!("https:{image_url}")
        } else {
            image_url
        };
        if let Some((img_host, img_path)) = split_url(&url) {
            if let Some((status, bytes)) = crate::lyrics::http::http_get_with_limit(
                &img_host,
                443,
                true,
                &img_path,
                headers,
                cancel,
                deadline,
                512 * 1024,
            ) {
                if (200..300).contains(&status) && bytes.len() > 32 {
                    card.image = Some(Arc::new(bytes));
                }
            }
        }
    }

    if card.extract.trim().is_empty() && card.description.trim().is_empty() {
        return None;
    }
    Some(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_page_response() {
        let body = br#"{"pages":[{"id":57622,"key":"Common_sunflower","title":"Common sunflower",
            "excerpt":"The common sunflower (Helianthus annuus) is a large annual forb.",
            "description":"Species of flowering plant",
            "thumbnail":{"mimetype":"image/jpeg","width":60,"height":66,
            "url":"//thumb.wikimedia.org/wikipedia/commons/thumb/4/40/x.jpg/60px-x.jpg"}}]}"#;
        let (key, title, desc, excerpt, thumb) = parse_search_page(body).unwrap();
        assert_eq!(key, "Common_sunflower");
        assert_eq!(title, "Common sunflower");
        assert_eq!(desc, "Species of flowering plant");
        assert!(excerpt.starts_with("The common sunflower"));
        assert!(thumb.starts_with("//thumb.wikimedia.org/"));
        assert!(parse_search_page(br#"{"pages":[]}"#).is_none());
        assert!(parse_search_page(b"not json").is_none());
    }

    #[test]
    fn parses_summary_response() {
        let body = br#"{"type":"standard","title":"Common sunflower",
            "description":"Species of flowering plant",
            "thumbnail":{"source":"https://thumb.wikimedia.org/a.jpg","width":330,"height":365},
            "content_urls":{"desktop":{"page":"https://en.wikipedia.org/wiki/Common_sunflower"}},
            "extract":"The common sunflower is a large annual forb."}"#;
        let (title, desc, extract, url, thumb) = parse_summary(body).unwrap();
        assert_eq!(title, "Common sunflower");
        assert_eq!(desc, "Species of flowering plant");
        assert!(extract.starts_with("The common sunflower"));
        assert_eq!(url, "https://en.wikipedia.org/wiki/Common_sunflower");
        assert_eq!(thumb, "https://thumb.wikimedia.org/a.jpg");
        // No extract -> no card.
        assert!(parse_summary(br#"{"title":"x","extract":""}"#).is_none());
    }

    #[test]
    fn arabic_queries_use_the_arabic_wikipedia() {
        assert!(has_arabic("دوار الشمس"));
        assert!(!has_arabic("sunflower"));
        assert!(has_arabic("sunflower دوار"));
    }

    #[test]
    fn splits_thumbnail_urls() {
        assert_eq!(
            split_url("https://thumb.wikimedia.org/wikipedia/commons/a.jpg?x=1"),
            Some((
                "thumb.wikimedia.org".to_string(),
                "/wikipedia/commons/a.jpg?x=1".to_string()
            ))
        );
        assert_eq!(split_url("ftp://x/y"), None);
        assert_eq!(
            split_url("https://example.com"),
            Some(("example.com".to_string(), "/".to_string()))
        );
    }
}
