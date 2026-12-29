//! Aeri Remote Control wire protocol.
//!
//! Mirrored exactly from Aeri's `src/remote.rs` at commit
//! `a5bff248e6b099e1e8a62af447431a650c0f5d40` (branch `main`, version 0.5.1).
//!
//! The real server listens on `ws://127.0.0.1:26540` only, sends one JSON text
//! snapshot on connect and on every change, accepts JSON text commands, caps a
//! message at 4096 bytes, refuses any request carrying an `Origin` header, and
//! has no authentication. This module is pure (no `windows` types) so it can be
//! unit-tested off Windows.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The port Aeri's Remote Control listens on. Not configurable in Aeri.
pub const AERI_REMOTE_PORT: u16 = 26540;
/// The most bytes a message may be (Aeri's `MAX_MESSAGE`).
pub const MAX_MESSAGE: usize = 4096;
/// The host Aeri binds and the address a client must use (`localhost` may
/// resolve to IPv6, which Aeri does not bind).
pub const AERI_REMOTE_HOST: &str = "127.0.0.1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "all" => Some(Self::All),
            "one" => Some(Self::One),
            _ => None,
        }
    }
    /// Off -> All -> One -> Off.
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// The snapshot Aeri sends to a client, on connect and whenever it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub index: Option<usize>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub liked: bool,
    #[serde(default)]
    pub disliked: bool,
    #[serde(default)]
    pub repeat: RepeatMode,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub position: u64,
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub up_next: Vec<QueueItem>,
}

fn default_volume() -> f32 {
    1.0
}

impl Default for Snapshot {
    fn default() -> Self {
        // Hand-written so the default volume is 1.0, the same as a missing field.
        Self {
            id: None, index: None, title: String::new(), artist: String::new(), album: None,
            cover_url: None, playing: false, liked: false, disliked: false,
            repeat: RepeatMode::default(), shuffle: false, volume: default_volume(),
            position: 0, duration: 0, up_next: Vec::new(),
        }
    }
}

/// Largest seek accepted, in seconds (one week). Aeri's own seek parser uses
/// `Duration::try_from_secs_f64` and drops out-of-range values; this cap makes
/// the client refuse them before they are sent.
pub const MAX_SEEK_SECS: f64 = 604_800.0;

/// How many upcoming songs a snapshot carries.
pub const UP_NEXT_SENT: usize = 50;

/// An upcoming song. `index` is its place in the queue when sent, which moves
/// when the queue changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct QueueItem {
    #[serde(default)]
    pub index: usize,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub duration: Option<u32>,
}

/// An editable playlist returned by `get_playlists`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PlaylistItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistStatus {
    Success,
    AlreadyExists,
    Error,
}

/// A command a client may send. Parsed from `{"cmd":...}` text frames.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Toggle,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    SetVolume(f32),
    /// `None` toggles the heart of what's playing.
    Like(Option<bool>),
    /// `None` toggles the thumbs-down of what's playing.
    Dislike(Option<bool>),
    Shuffle,
    /// `None` cycles off, then all, then one.
    Repeat(Option<RepeatMode>),
    /// Play the queue's song at `index`; with `id`, only if that song is still there.
    Jump { index: usize, id: Option<String> },
    /// Seek the playing song to this far in.
    Seek(f64),
    /// Look up the song with this video id and add it to the queue: after the one
    /// playing with `next`, else at the end.
    Enqueue { id: String, next: bool },
    /// Take the queue's song at `index` out (not the one playing); with `id`,
    /// only if that song is still there.
    Remove { index: usize, id: Option<String> },
    /// Move the queue's song at `from` so it ends up at `to`; with `id`, only if
    /// that song is still at `from`.
    Move { from: usize, to: usize, id: Option<String> },
    /// List the user's editable playlists (pinned first).
    GetPlaylists,
    /// Add `video_id` (or the playing song when `None`) to editable playlist
    /// `playlist_id`.
    AddToPlaylist { playlist_id: String, video_id: Option<String> },
}

/// A YouTube video id: 11 of `A-Z a-z 0-9 - _`.
pub fn is_video_id(v: &str) -> bool {
    v.len() == 11 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// An editable YouTube playlist id: `PL` followed by `A-Z a-z 0-9 - _`.
pub fn is_playlist_id(v: &str) -> bool {
    let Some(rest) = v.strip_prefix("PL") else {
        return false;
    };
    !rest.is_empty() && v.len() <= 128 && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// `None` for a frame that isn't a command. The connection stays up.
pub fn parse_cmd(text: &str) -> Option<Cmd> {
    if text.len() > MAX_MESSAGE {
        return None;
    }
    let v: Value = serde_json::from_str(text).ok()?;
    let cmd = v.get("cmd")?.as_str()?;
    let value = v.get("value");
    Some(match cmd {
        "toggle" => Cmd::Toggle,
        "next" => Cmd::Next,
        "prev" => Cmd::Prev,
        "volume_up" => Cmd::VolumeUp,
        "volume_down" => Cmd::VolumeDown,
        "set_volume" => {
            let n = value?.as_f64()?;
            if !n.is_finite() || n < 0.0 || n > 1.0 {
                return None;
            }
            Cmd::SetVolume(n as f32)
        }
        "like" => Cmd::Like(match value {
            None => None,
            Some(v) => Some(v.as_bool()?),
        }),
        "dislike" => Cmd::Dislike(match value {
            None => None,
            Some(v) => Some(v.as_bool()?),
        }),
        "shuffle" => Cmd::Shuffle,
        "repeat" => Cmd::Repeat(match value {
            None => None,
            Some(v) => Some(RepeatMode::parse(v.as_str()?)?),
        }),
        "jump" => Cmd::Jump {
            index: usize::try_from(value?.as_u64()?).ok()?,
            id: match v.get("id") {
                None => None,
                Some(id) => Some(id.as_str()?.to_owned()),
            },
        },
        "seek" => {
            let n = value?.as_f64()?;
            // Capped to the range Aeri's Duration conversion accepts.
            if !n.is_finite() || !(0.0..=MAX_SEEK_SECS).contains(&n) {
                return None;
            }
            Cmd::Seek(n)
        }
        "enqueue" => Cmd::Enqueue {
            id: value?.as_str().filter(|s| is_video_id(s))?.to_owned(),
            next: match v.get("next") {
                None => false,
                Some(n) => n.as_bool()?,
            },
        },
        "remove" => Cmd::Remove {
            index: usize::try_from(value?.as_u64()?).ok()?,
            id: match v.get("id") {
                None => None,
                Some(id) => Some(id.as_str()?.to_owned()),
            },
        },
        "move" => Cmd::Move {
            from: usize::try_from(value?.as_u64()?).ok()?,
            to: usize::try_from(v.get("to")?.as_u64()?).ok()?,
            id: match v.get("id") {
                None => None,
                Some(id) => Some(id.as_str()?.to_owned()),
            },
        },
        "get_playlists" => Cmd::GetPlaylists,
        "add_to_playlist" => Cmd::AddToPlaylist {
            playlist_id: v
                .get("playlist_id")?
                .as_str()
                .filter(|s| is_playlist_id(s))?
                .to_owned(),
            video_id: match v.get("video_id") {
                None => None,
                Some(id) => Some(id.as_str().filter(|s| is_video_id(s))?.to_owned()),
            },
        },
        _ => return None,
    })
}

/// The JSON text of a command, as Aeri's parser reads it.
pub fn cmd_json(cmd: &Cmd) -> String {
    let v = match cmd {
        Cmd::Toggle => serde_json::json!({"cmd": "toggle"}),
        Cmd::Next => serde_json::json!({"cmd": "next"}),
        Cmd::Prev => serde_json::json!({"cmd": "prev"}),
        Cmd::VolumeUp => serde_json::json!({"cmd": "volume_up"}),
        Cmd::VolumeDown => serde_json::json!({"cmd": "volume_down"}),
        Cmd::SetVolume(n) => serde_json::json!({"cmd": "set_volume", "value": n}),
        Cmd::Like(None) => serde_json::json!({"cmd": "like"}),
        Cmd::Like(Some(b)) => serde_json::json!({"cmd": "like", "value": b}),
        Cmd::Dislike(None) => serde_json::json!({"cmd": "dislike"}),
        Cmd::Dislike(Some(b)) => serde_json::json!({"cmd": "dislike", "value": b}),
        Cmd::Shuffle => serde_json::json!({"cmd": "shuffle"}),
        Cmd::Repeat(None) => serde_json::json!({"cmd": "repeat"}),
        Cmd::Repeat(Some(m)) => serde_json::json!({"cmd": "repeat", "value": m.as_str()}),
        Cmd::Jump { index, id } => {
            let mut o = serde_json::Map::new();
            o.insert("cmd".into(), Value::String("jump".into()));
            o.insert("value".into(), Value::from(*index as u64));
            if let Some(id) = id {
                o.insert("id".into(), Value::String(id.clone()));
            }
            Value::Object(o)
        }
        Cmd::Seek(s) => serde_json::json!({"cmd": "seek", "value": s}),
        Cmd::Enqueue { id, next } => {
            let mut o = serde_json::Map::new();
            o.insert("cmd".into(), Value::String("enqueue".into()));
            o.insert("value".into(), Value::String(id.clone()));
            if *next {
                o.insert("next".into(), Value::Bool(true));
            }
            Value::Object(o)
        }
        Cmd::Remove { index, id } => {
            let mut o = serde_json::Map::new();
            o.insert("cmd".into(), Value::String("remove".into()));
            o.insert("value".into(), Value::from(*index as u64));
            if let Some(id) = id {
                o.insert("id".into(), Value::String(id.clone()));
            }
            Value::Object(o)
        }
        Cmd::Move { from, to, id } => {
            let mut o = serde_json::Map::new();
            o.insert("cmd".into(), Value::String("move".into()));
            o.insert("value".into(), Value::from(*from as u64));
            o.insert("to".into(), Value::from(*to as u64));
            if let Some(id) = id {
                o.insert("id".into(), Value::String(id.clone()));
            }
            Value::Object(o)
        }
        Cmd::GetPlaylists => serde_json::json!({"cmd": "get_playlists"}),
        Cmd::AddToPlaylist { playlist_id, video_id } => {
            let mut o = serde_json::Map::new();
            o.insert("cmd".into(), Value::String("add_to_playlist".into()));
            o.insert("playlist_id".into(), Value::String(playlist_id.clone()));
            if let Some(id) = video_id {
                o.insert("video_id".into(), Value::String(id.clone()));
            }
            Value::Object(o)
        }
    };
    serde_json::to_string(&v).unwrap_or_else(|_| "{}".into())
}

/// The JSON reply Aeri sends for `get_playlists`.
pub fn playlists_json(playlists: &[PlaylistItem], error: Option<&str>) -> String {
    #[derive(Serialize)]
    struct Reply<'a> {
        event: &'static str,
        playlists: &'a [PlaylistItem],
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
    }
    serde_json::to_string(&Reply { event: "playlists", playlists, error })
        .unwrap_or_else(|_| "{}".into())
}

/// The JSON reply Aeri sends for `add_to_playlist`.
pub fn playlist_result_json(
    status: PlaylistStatus,
    playlist_id: &str,
    video_id: &str,
    error: Option<&str>,
) -> String {
    #[derive(Serialize)]
    struct Reply<'a> {
        event: &'static str,
        status: PlaylistStatus,
        playlist_id: &'a str,
        video_id: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
    }
    serde_json::to_string(&Reply { event: "playlist_result", status, playlist_id, video_id, error })
        .unwrap_or_else(|_| "{}".into())
}

/// A parsed reply frame from the server.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Playlists { playlists: Vec<PlaylistItem>, error: Option<String> },
    PlaylistResult { status: PlaylistStatus, playlist_id: String, video_id: String, error: Option<String> },
    Snapshot(Snapshot),
    Unknown(Value),
}

/// Classify a text frame the server sent. A frame with an `event` key is a
/// reply; a frame with `title`/`playing`/`up_next` is a snapshot.
pub fn parse_reply(text: &str) -> Option<Reply> {
    let v: Value = serde_json::from_str(text).ok()?;
    if let Some(event) = v.get("event").and_then(|e| e.as_str()) {
        return Some(match event {
            "playlists" => Reply::Playlists {
                playlists: v
                    .get("playlists")
                    .and_then(|p| serde_json::from_value(p.clone()).ok())
                    .unwrap_or_default(),
                error: v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()),
            },
            "playlist_result" => Reply::PlaylistResult {
                status: match v.get("status").and_then(|s| s.as_str()) {
                    Some("already_exists") => PlaylistStatus::AlreadyExists,
                    Some("error") => PlaylistStatus::Error,
                    _ => PlaylistStatus::Success,
                },
                playlist_id: v
                    .get("playlist_id")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                video_id: v
                    .get("video_id")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string(),
                error: v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()),
            },
            _ => Reply::Unknown(v),
        });
    }
    if v.get("title").is_some() || v.get("playing").is_some() || v.get("up_next").is_some() {
        return serde_json::from_value(v).ok().map(Reply::Snapshot);
    }
    Some(Reply::Unknown(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_real_command() {
        assert_eq!(parse_cmd(r#"{"cmd":"toggle"}"#), Some(Cmd::Toggle));
        assert_eq!(parse_cmd(r#"{"cmd":"next"}"#), Some(Cmd::Next));
        assert_eq!(parse_cmd(r#"{"cmd":"prev"}"#), Some(Cmd::Prev));
        assert_eq!(parse_cmd(r#"{"cmd":"jump","value":7}"#), Some(Cmd::Jump { index: 7, id: None }));
        assert_eq!(parse_cmd(r#"{"cmd":"jump","value":7,"id":"abc"}"#), Some(Cmd::Jump { index: 7, id: Some("abc".into()) }));
        assert_eq!(parse_cmd(r#"{"cmd":"seek","value":42.5}"#), Some(Cmd::Seek(42.5)));
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXcQ"}"#), Some(Cmd::Enqueue { id: "dQw4w9WgXcQ".into(), next: false }));
        assert_eq!(parse_cmd(r#"{"cmd":"enqueue","value":"dQw4w9WgXcQ","next":true}"#), Some(Cmd::Enqueue { id: "dQw4w9WgXcQ".into(), next: true }));
        assert_eq!(parse_cmd(r#"{"cmd":"remove","value":4,"id":"abc"}"#), Some(Cmd::Remove { index: 4, id: Some("abc".into()) }));
        assert_eq!(parse_cmd(r#"{"cmd":"move","value":5,"to":2}"#), Some(Cmd::Move { from: 5, to: 2, id: None }));
        assert_eq!(parse_cmd(r#"{"cmd":"volume_up"}"#), Some(Cmd::VolumeUp));
        assert_eq!(parse_cmd(r#"{"cmd":"set_volume","value":0.5}"#), Some(Cmd::SetVolume(0.5)));
        assert_eq!(parse_cmd(r#"{"cmd":"like"}"#), Some(Cmd::Like(None)));
        assert_eq!(parse_cmd(r#"{"cmd":"like","value":false}"#), Some(Cmd::Like(Some(false))));
        assert_eq!(parse_cmd(r#"{"cmd":"shuffle"}"#), Some(Cmd::Shuffle));
        assert_eq!(parse_cmd(r#"{"cmd":"repeat"}"#), Some(Cmd::Repeat(None)));
        assert_eq!(parse_cmd(r#"{"cmd":"repeat","value":"one"}"#), Some(Cmd::Repeat(Some(RepeatMode::One))));
        assert_eq!(parse_cmd(r#"{"cmd":"get_playlists"}"#), Some(Cmd::GetPlaylists));
        assert_eq!(parse_cmd(r#"{"cmd":"add_to_playlist","playlist_id":"PL_example-1","video_id":"dQw4w9WgXcQ"}"#), Some(Cmd::AddToPlaylist { playlist_id: "PL_example-1".into(), video_id: Some("dQw4w9WgXcQ".into()) }));
        assert_eq!(parse_cmd(r#"{"cmd":"add_to_playlist","playlist_id":"PL_example-1"}"#), Some(Cmd::AddToPlaylist { playlist_id: "PL_example-1".into(), video_id: None }));
    }

    #[test]
    fn rejects_junk_like_aeri() {
        for bad in [
            "", "nope", "{}", r#"{"cmd":"fly"}"#,
            r#"{"cmd":"like","value":"yes"}"#, r#"{"cmd":"set_volume"}"#,
            r#"{"cmd":"repeat","value":"two"}"#, r#"{"cmd":"jump"}"#,
            r#"{"cmd":"jump","value":-1}"#, r#"{"cmd":"seek","value":-3}"#,
            r#"{"cmd":"seek","value":1e300}"#, r#"{"cmd":"enqueue","value":"not an id!"}"#,
            r#"{"cmd":"enqueue","value":"dQw4w9WgXcQQ"}"#, r#"{"cmd":"enqueue","value":42}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"LM"}"#,
            r#"{"cmd":"add_to_playlist","playlist_id":"PLbad/id"}"#,
        ] {
            assert_eq!(parse_cmd(bad), None, "{bad}");
        }
    }

    #[test]
    fn set_volume_is_clamped_by_the_parser() {
        assert_eq!(parse_cmd(r#"{"cmd":"set_volume","value":1.5}"#), None);
        assert_eq!(parse_cmd(r#"{"cmd":"set_volume","value":-0.1}"#), None);
    }

    #[test]
    fn oversize_frames_are_ignored() {
        let mut s = String::from(r#"{"cmd":"toggle","pad":""#);
        while s.len() <= MAX_MESSAGE {
            s.push('x');
        }
        s.push('}');
        assert!(s.len() > MAX_MESSAGE);
        assert_eq!(parse_cmd(&s), None);
    }

    #[test]
    fn cmd_json_round_trips() {
        for cmd in [
            Cmd::Toggle, Cmd::Next, Cmd::Prev, Cmd::VolumeUp, Cmd::VolumeDown,
            Cmd::SetVolume(0.25), Cmd::Like(None), Cmd::Like(Some(true)),
            Cmd::Dislike(Some(false)), Cmd::Shuffle, Cmd::Repeat(None),
            Cmd::Repeat(Some(RepeatMode::All)),
            Cmd::Jump { index: 3, id: Some("abc".into()) },
            Cmd::Seek(12.5),
            Cmd::Enqueue { id: "dQw4w9WgXcQ".into(), next: true },
            Cmd::Remove { index: 2, id: None },
            Cmd::Move { from: 1, to: 4, id: Some("x".into()) },
            Cmd::GetPlaylists,
            Cmd::AddToPlaylist { playlist_id: "PLok".into(), video_id: Some("dQw4w9WgXcQ".into()) },
        ] {
            let json = cmd_json(&cmd);
            assert_eq!(parse_cmd(&json), Some(cmd.clone()), "{json}");
        }
    }

    #[test]
    fn snapshot_wire_names() {
        let snap = Snapshot {
            title: "Song".into(), artist: "Artist".into(), playing: true,
            up_next: vec![QueueItem { index: 3, id: "abc".into(), title: "Next".into(), artist: "B".into(), cover_url: None, duration: None }],
            ..Snapshot::default()
        };
        let v: Value = serde_json::from_str(&serde_json::to_string(&snap).unwrap()).unwrap();
        assert_eq!(v["up_next"][0]["index"], 3);
        assert_eq!(v["up_next"][0]["id"], "abc");
        assert!(v["up_next"][0]["cover_url"].is_null());
        assert_eq!(v["title"], "Song");
        assert_eq!(v["playing"], true);
        assert_eq!(v["liked"], false);
        assert_eq!(v["repeat"], "off");
        assert_eq!(v["volume"], 1.0);
    }

    #[test]
    fn replies_are_classified() {
        let p: Value = serde_json::from_str(&playlists_json(&[PlaylistItem { id: "PL1".into(), title: "Rock".into() }], None)).unwrap();
        assert_eq!(p["event"], "playlists");
        let r = parse_reply(&playlists_json(&[], Some("disabled"))).unwrap();
        match r {
            Reply::Playlists { playlists, error } => {
                assert!(playlists.is_empty());
                assert_eq!(error.as_deref(), Some("disabled"));
            }
            _ => panic!("wrong reply"),
        }
        let r = parse_reply(&playlist_result_json(PlaylistStatus::AlreadyExists, "PL1", "dQw4w9WgXcQ", None)).unwrap();
        match r {
            Reply::PlaylistResult { status, .. } => assert_eq!(status, PlaylistStatus::AlreadyExists),
            _ => panic!("wrong reply"),
        }
        let snap = Snapshot { title: "T".into(), ..Snapshot::default() };
        let r = parse_reply(&serde_json::to_string(&snap).unwrap()).unwrap();
        assert_eq!(r, Reply::Snapshot(snap));
    }
}
