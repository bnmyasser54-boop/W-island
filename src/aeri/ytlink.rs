//! YouTube / YouTube Music link parsing.
//!
//! Aeri's Remote Control only understands two identifiers: a video id for
//! `enqueue`, and a `PL…` playlist id for `add_to_playlist`. A user pastes a
//! whole URL, so this turns one into the identifier the protocol accepts.
//!
//! Pure, no `windows` types, so it is unit-tested off Windows.

use crate::aeri::protocol::{is_playlist_id, is_video_id};

/// What a pasted link resolved to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// A single video: `enqueue` accepts its id.
    Video { id: String },
    /// A playlist: `add_to_playlist` accepts its id.
    Playlist { id: String },
}

impl LinkKind {
    /// The id the protocol wants.
    pub fn id(&self) -> &str {
        match self {
            Self::Video { id } | Self::Playlist { id } => id,
        }
    }
    pub fn is_video(&self) -> bool {
        matches!(self, Self::Video { .. })
    }
    pub fn is_playlist(&self) -> bool {
        matches!(self, Self::Playlist { .. })
    }
}

/// True for the hosts YouTube serves: `youtube.com`, `www.youtube.com`,
/// `m.youtube.com`, `music.youtube.com`, `youtu.be`, `www.youtu.be`.
pub fn is_youtube_host(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    matches!(
        h.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
            | "youtu.be" | "www.youtu.be" | "youtube-nocookie.com" | "www.youtube-nocookie.com"
            | "youtube.googleapis.com"
    )
}

/// Parse a pasted link. Accepts a bare id, a `youtu.be` short link, a
/// `watch`, `shorts`, `live`, `embed` or `playlist` path, with any query.
/// Returns the first id the URL carries: a video id wins over a playlist id.
pub fn parse_link(raw: &str) -> Option<LinkKind> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    // A bare id, with no scheme and no slash.
    if !text.contains('/') && !text.contains(':') && !text.contains('?') {
        if is_video_id(text) {
            return Some(LinkKind::Video { id: text.to_string() });
        }
        if is_playlist_id(text) {
            return Some(LinkKind::Playlist { id: text.to_string() });
        }
        return None;
    }
    let (scheme, rest) = match text.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => {
            // Scheme-relative `//youtu.be/…`, or a bare host like `youtu.be/…`.
            if let Some(r) = text.strip_prefix("//") {
                (String::new(), r)
            } else {
                (String::new(), text)
            }
        }
    };
    if !scheme.is_empty() && scheme != "http" && scheme != "https" {
        return None;
    }
    let host_end = rest
        .find(|c| c == '/' || c == '?' || c == '#' || c == ':')
        .unwrap_or(rest.len());
    let host = &rest[..host_end];
    let after = &rest[host_end..];
    if !is_youtube_host(host) {
        return None;
    }
    // Query string first: `watch?v=` and `playlist?list=` both live there.
    let (path, query) = match after.find('?') {
        Some(i) => (&after[..i], &after[i + 1..]),
        None => (after, ""),
    };
    let query = query.split('#').next().unwrap_or("");
    if let Some(id) = query_param(query, "v") {
        if is_video_id(&id) {
            return Some(LinkKind::Video { id });
        }
    }
    if let Some(id) = query_param(query, "list") {
        if is_playlist_id(&id) {
            return Some(LinkKind::Playlist { id });
        }
    }
    // Path: /shorts/<id>, /live/<id>, /embed/<id>, /v/<id>.
    let path = path.split('#').next().unwrap_or("");
    for seg in ["/shorts/", "/live/", "/embed/", "/v/"] {
        if let Some(rest) = path.strip_prefix(seg) {
            let id: String = rest.chars().take_while(|c| *c != '/' && *c != '?').collect();
            if is_video_id(&id) {
                return Some(LinkKind::Video { id });
            }
        }
    }
    // youtu.be/<id>
    if host == "youtu.be" || host == "www.youtu.be" {
        let id: String = path.trim_start_matches('/').chars().take_while(|c| *c != '/' && *c != '?').collect();
        if is_video_id(&id) {
            return Some(LinkKind::Video { id });
        }
    }
    None
}

/// The value of a query parameter, percent-decoded, `+` read as a space.
fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        if k.eq_ignore_ascii_case(key) {
            return Some(percent_decode(v));
        }
    }
    None
}

/// Percent-decode a query component. `+` becomes a space, invalid escapes are
/// left as written rather than dropping bytes.
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() && bytes[i + 1].is_ascii_hexdigit() && bytes[i + 2].is_ascii_hexdigit() => {
                let hi = (bytes[i + 1] as char).to_digit(16).unwrap() as u8;
                let lo = (bytes[i + 2] as char).to_digit(16).unwrap() as u8;
                out.push((hi << 4) | lo);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Seconds a `t=` parameter asks to start at, or 0 when absent/invalid.
/// Accepts `123`, `1m30s`, `1h2m3s`, and the `t=90` form.
pub fn start_seconds(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<u64>() {
        return Some(n);
    }
    let mut total = 0u64;
    let mut num = String::new();
    let mut any = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else {
            let n: u64 = num.parse().ok()?;
            num.clear();
            total = total.saturating_add(match c {
                'h' | 'H' => n * 3600,
                'm' | 'M' => n * 60,
                's' | 'S' => n,
                _ => return None,
            });
            any = true;
        }
    }
    if !num.is_empty() {
        // A trailing bare number: seconds.
        total = total.saturating_add(num.parse().ok()?);
        any = true;
    }
    any.then_some(total)
}

/// The `t=` start time of a link, in seconds.
pub fn link_start_seconds(raw: &str) -> Option<u64> {
    let text = raw.trim();
    let after = text.split_once('?')?.1;
    let query = after.split('#').next().unwrap_or("");
    query_param(query, "t").and_then(|v| start_seconds(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_every_common_form() {
        let id = "dQw4w9WgXcQ";
        for url in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "http://youtube.com/watch?v=dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "www.youtube.com/watch?v=dQw4w9WgXcQ",
            "youtube.com/watch?v=dQw4w9WgXcQ",
            "dQw4w9WgXcQ",
        ] {
            assert_eq!(parse_link(url), Some(LinkKind::Video { id: id.into() }), "{url}");
        }
    }

    #[test]
    fn query_is_ignored_when_the_path_carries_the_video() {
        // watch URL with a playlist too: the video wins (what the user is looking at).
        let l = parse_link("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLabcdefghijk").unwrap();
        assert!(l.is_video());
        assert_eq!(l.id(), "dQw4w9WgXcQ");
    }

    #[test]
    fn playlist_links_resolve_to_the_playlist() {
        for url in [
            "https://www.youtube.com/playlist?list=PLabcdefghijk",
            "https://music.youtube.com/playlist?list=PLabcdefghijk",
            "PLabcdefghijk",
        ] {
            let l = parse_link(url).unwrap();
            assert_eq!(l, LinkKind::Playlist { id: "PLabcdefghijk".into() }, "{url}");
        }
    }

    #[test]
    fn rejects_non_youtube_and_bad_ids() {
        for bad in [
            "https://vimeo.com/12345",
            "https://example.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQQ",
            "not a link",
            "",
            "https://www.youtube.com/",
        ] {
            assert_eq!(parse_link(bad), None, "{bad}");
        }
    }

    #[test]
    fn percent_decoding_and_start_time() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("a+b"), "a b");
        assert_eq!(percent_decode("%D8%A7%D9%84%D9%85%D8%B3%D9%8A"), "المسي");
        assert_eq!(start_seconds("90"), Some(90));
        assert_eq!(start_seconds("1m30s"), Some(90));
        assert_eq!(start_seconds("1h2m3s"), Some(3723));
        assert_eq!(start_seconds("abc"), None);
        assert_eq!(start_seconds(""), None);
        assert_eq!(link_start_seconds("https://youtu.be/dQw4w9WgXcQ?t=1m30s"), Some(90));
        assert_eq!(link_start_seconds("https://youtu.be/dQw4w9WgXcQ"), None);
    }

    #[test]
    fn arabic_layout_text_is_left_alone() {
        // Arabic is not a YouTube link; nothing here converts it.
        assert_eq!(parse_link("مرحبا"), None);
    }
}
