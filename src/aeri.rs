//! Aeri music widget for Wacisland (`arena/v3`).
//!
//! Copy this file to `src/aeri.rs` in W-island, then apply
//! `aeri_wisland.patch`. The widget talks to a local Aeri bridge at
//! `ws://127.0.0.1:8765` and treats unknown bridge replies as optional
//! extensions, so the base Aeri remote protocol keeps working.
//!
//! Native Aeri socket note: Aeri's built-in Stream Deck socket intentionally
//! rejects browser origins. This widget is a native client and uses the bridge
//! endpoint above; it never opens an Aeri window and never streams audio.

use std::collections::VecDeque;
use std::io;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{client::connect, Message, WebSocket};

use crate::island::renderer::Rect;
use crate::physics::clamp01;

pub const AERI_DEFAULT_ENDPOINT: &str = "ws://127.0.0.1:8765";
pub const AERI_SEARCH_LIMIT: usize = 12;
pub const AERI_QUEUE_LIMIT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AeriWidgetStyle {
    #[serde(rename = "art_title")]
    ArtTitle,
    #[serde(rename = "vinyl_meter")]
    VinylMeter,
    #[serde(rename = "minimal")]
    Minimal,
}

impl Default for AeriWidgetStyle {
    fn default() -> Self { Self::ArtTitle }
}

impl AeriWidgetStyle {
    pub const ALL: [Self; 3] = [Self::ArtTitle, Self::VinylMeter, Self::Minimal];

    pub fn label_en(self) -> &'static str {
        match self {
            Self::ArtTitle => "Art + title",
            Self::VinylMeter => "Vinyl meter",
            Self::Minimal => "Minimal",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ArtTitle => "封面与标题",
            Self::VinylMeter => "黑胶进度",
            Self::Minimal => "极简",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AeriExpandedStyle {
    #[serde(rename = "now_playing")]
    NowPlaying,
    #[serde(rename = "lyrics")]
    Lyrics,
    #[serde(rename = "queue")]
    Queue,
    #[serde(rename = "downloads")]
    Downloads,
}

impl Default for AeriExpandedStyle {
    fn default() -> Self { Self::NowPlaying }
}

impl AeriExpandedStyle {
    pub const ALL: [Self; 4] = [Self::NowPlaying, Self::Lyrics, Self::Queue, Self::Downloads];

    pub fn label_en(self) -> &'static str {
        match self {
            Self::NowPlaying => "Now playing",
            Self::Lyrics => "Lyrics",
            Self::Queue => "Queue",
            Self::Downloads => "Downloads",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NowPlaying => "正在播放",
            Self::Lyrics => "歌词",
            Self::Queue => "播放队列",
            Self::Downloads => "下载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AeriColorMode {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "capsule")]
    Capsule,
    #[serde(rename = "expanded")]
    Expanded,
    #[serde(rename = "both")]
    Both,
}

impl Default for AeriColorMode {
    fn default() -> Self { Self::Both }
}

impl AeriColorMode {
    pub const ALL: [Self; 4] = [Self::Off, Self::Capsule, Self::Expanded, Self::Both];

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Capsule => "Capsule only",
            Self::Expanded => "Expanded page only",
            Self::Both => "Capsule + Expanded",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "不取色",
            Self::Capsule => "仅胶囊",
            Self::Expanded => "仅展开页",
            Self::Both => "胶囊与展开页",
        }
    }

    pub fn capsule(self) -> bool { matches!(self, Self::Capsule | Self::Both) }
    pub fn expanded(self) -> bool { matches!(self, Self::Expanded | Self::Both) }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeriSettings {
    #[serde(default = "default_endpoint")]
    pub endpoint: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub offline_only: bool,
    #[serde(default = "default_true")]
    pub word_by_word: bool,
    #[serde(default)]
    pub color_mode: AeriColorMode,
    #[serde(default)]
    pub widget_style: AeriWidgetStyle,
    #[serde(default)]
    pub expanded_style: AeriExpandedStyle,
    #[serde(default = "default_true")]
    pub stop_default_media_widget: bool,
    #[serde(default = "default_poll_ms")]
    pub poll_ms: u32,
}

fn default_endpoint() -> String { AERI_DEFAULT_ENDPOINT.into() }
fn default_true() -> bool { true }
fn default_poll_ms() -> u32 { 120 }

impl Default for AeriSettings {
    fn default() -> Self {
        Self {
            endpoint: default_endpoint(),
            enabled: false,
            offline_only: false,
            word_by_word: true,
            color_mode: AeriColorMode::Both,
            widget_style: AeriWidgetStyle::ArtTitle,
            expanded_style: AeriExpandedStyle::NowPlaying,
            stop_default_media_widget: true,
            poll_ms: default_poll_ms(),
        }
    }
}

impl AeriSettings {
    pub fn sanitize(&mut self) {
        self.endpoint = self.endpoint.trim().to_string();
        if self.endpoint.is_empty() {
            self.endpoint = default_endpoint();
        }
        self.poll_ms = self.poll_ms.clamp(60, 1000);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeriTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub duration_secs: f32,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub format: String,
}

impl AeriTrack {
    pub fn is_valid(&self) -> bool { !self.id.is_empty() && !self.title.is_empty() }
    pub fn downloaded(&self) -> bool { !self.path.is_empty() }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeriQueueItem {
    pub index: usize,
    #[serde(flatten)]
    pub track: AeriTrack,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeriDownloadGroup {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub tracks: Vec<AeriTrack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AeriRepeatMode {
    Off,
    All,
    One,
}

impl Default for AeriRepeatMode {
    fn default() -> Self { Self::Off }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AeriSnapshot {
    pub connected: bool,
    pub has_track: bool,
    pub playing: bool,
    pub liked: bool,
    pub disliked: bool,
    pub shuffle: bool,
    pub repeat: AeriRepeatMode,
    pub volume: f32,
    pub position_secs: f32,
    pub duration_secs: f32,
    pub current_index: Option<usize>,
    pub current: Option<AeriTrack>,
    pub up_next: Vec<AeriQueueItem>,
    pub search_results: Vec<AeriTrack>,
    pub downloads: Vec<AeriDownloadGroup>,
    pub accent: [f32; 3],
    pub revision: u64,
    pub captured_at: Instant,
}

impl Default for AeriSnapshot {
    fn default() -> Self {
        Self {
            connected: false,
            has_track: false,
            playing: false,
            liked: false,
            disliked: false,
            shuffle: false,
            repeat: AeriRepeatMode::Off,
            volume: 0.72,
            position_secs: 0.0,
            duration_secs: 0.0,
            current_index: None,
            current: None,
            up_next: Vec::new(),
            search_results: Vec::new(),
            downloads: Vec::new(),
            accent: [1.0, 0.51, 0.36],
            revision: 0,
            captured_at: Instant::now(),
        }
    }
}

impl AeriSnapshot {
    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 0.0 { return 0.0; }
        let live = self.position_secs
            + if self.playing { self.captured_at.elapsed().as_secs_f32() } else { 0.0 };
        clamp01(live / self.duration_secs)
    }

    pub fn downloaded_tracks(&self) -> impl Iterator<Item = &AeriTrack> {
        self.downloads.iter().flat_map(|group| group.tracks.iter())
    }
}

#[derive(Debug, Deserialize)]
struct WireQueueItem {
    index: usize,
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    cover_url: Option<String>,
    #[serde(default)]
    duration: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct WireSnapshot {
    id: Option<String>,
    index: Option<usize>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    cover_url: Option<String>,
    #[serde(default)]
    playing: bool,
    #[serde(default)]
    liked: bool,
    #[serde(default)]
    disliked: bool,
    #[serde(default)]
    repeat: String,
    #[serde(default)]
    shuffle: bool,
    #[serde(default = "default_volume")]
    volume: f32,
    #[serde(default)]
    position: f32,
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    up_next: Vec<WireQueueItem>,
    /// Optional bridge palette extension: `[red, green, blue]`, 0..255 or 0..1.
    #[serde(default)]
    palette: Option<Vec<f32>>,
}

fn default_volume() -> f32 { 1.0 }

fn parse_track(value: &serde_json::Value) -> Option<AeriTrack> {
    let obj = value.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    Some(AeriTrack {
        id,
        title: obj.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled track").into(),
        artist: obj.get("artist").and_then(|v| v.as_str()).unwrap_or("Unknown artist").into(),
        album: obj.get("album").and_then(|v| v.as_str()).unwrap_or_default().into(),
        cover_url: obj.get("cover_url").and_then(|v| v.as_str()).unwrap_or_default().into(),
        duration_secs: obj.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        path: obj.get("path").and_then(|v| v.as_str()).unwrap_or_default().into(),
        format: obj.get("format").and_then(|v| v.as_str()).unwrap_or_default().into(),
    })
}

fn wire_track(snap: &WireSnapshot) -> Option<AeriTrack> {
    let id = snap.id.clone()?;
    Some(AeriTrack {
        id,
        title: snap.title.clone(),
        artist: snap.artist.clone(),
        album: snap.album.clone().unwrap_or_default(),
        cover_url: snap.cover_url.clone().unwrap_or_default(),
        duration_secs: snap.duration,
        path: String::new(),
        format: String::new(),
    })
}

fn parse_palette(values: Option<Vec<f32>>) -> Option<[f32; 3]> {
    let values = values?;
    let mut out = [values.first().copied()?, values.get(1).copied()?, values.get(2).copied()?];
    if out.iter().any(|v| *v > 1.0) {
        for channel in &mut out { *channel /= 255.0; }
    }
    Some(out.map(|v| v.clamp(0.0, 1.0)))
}

#[derive(Debug, Clone, PartialEq)]
pub enum AeriAction {
    Toggle,
    Previous,
    Next,
    SeekRelative(f32),
    VolumeUp,
    VolumeDown,
    SetVolume(f32),
    Shuffle,
    Repeat(AeriRepeatMode),
    Like(bool),
    Dislike(bool),
    PlayQueueIndex(usize, String),
    RemoveQueueIndex(usize, String),
    MoveQueueIndex { from: usize, to: usize, id: String },
    Enqueue { id: String, next: bool },
    PlayNow(String),
    Download(String),
    PlayDownload(String),
    Search(String),
    RefreshDownloads,
    RefreshPlaylists,
}

impl AeriAction {
    pub fn payload(&self) -> serde_json::Value {
        match *self {
            Self::Toggle => serde_json::json!({ "cmd": "toggle" }),
            Self::Previous => serde_json::json!({ "cmd": "prev" }),
            Self::Next => serde_json::json!({ "cmd": "next" }),
            Self::SeekRelative(delta) => serde_json::json!({ "cmd": "seek_delta", "value": delta }),
            Self::VolumeUp => serde_json::json!({ "cmd": "volume_up" }),
            Self::VolumeDown => serde_json::json!({ "cmd": "volume_down" }),
            Self::SetVolume(value) => serde_json::json!({ "cmd": "set_volume", "value": clamp01(value) }),
            Self::Shuffle => serde_json::json!({ "cmd": "shuffle" }),
            Self::Repeat(mode) => serde_json::json!({ "cmd": "repeat", "value": match mode {
                AeriRepeatMode::Off => "off",
                AeriRepeatMode::All => "all",
                AeriRepeatMode::One => "one",
            }}),
            Self::Like(value) => serde_json::json!({ "cmd": "like", "value": value }),
            Self::Dislike(value) => serde_json::json!({ "cmd": "dislike", "value": value }),
            Self::PlayQueueIndex(index, ref id) => serde_json::json!({ "cmd": "jump", "value": index, "id": id }),
            Self::RemoveQueueIndex(index, ref id) => serde_json::json!({ "cmd": "remove", "value": index, "id": id }),
            Self::MoveQueueIndex { from, to, ref id } => serde_json::json!({ "cmd": "move", "value": from, "to": to, "id": id }),
            Self::Enqueue { ref id, next } => serde_json::json!({ "cmd": "enqueue", "value": id, "next": next }),
            Self::PlayNow(ref id) => serde_json::json!({ "cmd": "enqueue", "value": id, "next": true }),
            Self::Download(ref id) => serde_json::json!({ "cmd": "download", "video_id": id }),
            Self::PlayDownload(ref path) => serde_json::json!({ "cmd": "play_download", "path": path }),
            Self::Search(ref query) => serde_json::json!({ "cmd": "search_music", "query": query }),
            Self::RefreshDownloads => serde_json::json!({ "cmd": "get_downloads" }),
            Self::RefreshPlaylists => serde_json::json!({ "cmd": "get_playlists" }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AeriCommandPreset {
    PlayNow,
    PlayNext,
    AddToQueue,
    Download,
    Toggle,
    Previous,
    Next,
    Shuffle,
    RepeatOff,
    RepeatAll,
    RepeatOne,
    Like,
    Dislike,
    VolumeUp,
    VolumeDown,
    RefreshDownloads,
}

impl AeriCommandPreset {
    pub const ALL: [Self; 16] = [
        Self::PlayNow,
        Self::PlayNext,
        Self::AddToQueue,
        Self::Download,
        Self::Toggle,
        Self::Previous,
        Self::Next,
        Self::Shuffle,
        Self::RepeatOff,
        Self::RepeatAll,
        Self::RepeatOne,
        Self::Like,
        Self::Dislike,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::RefreshDownloads,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::PlayNow => "Play now",
            Self::PlayNext => "Play next",
            Self::AddToQueue => "Add to queue",
            Self::Download => "Download",
            Self::Toggle => "Play / pause",
            Self::Previous => "Previous track",
            Self::Next => "Next track",
            Self::Shuffle => "Shuffle",
            Self::RepeatOff => "Repeat off",
            Self::RepeatAll => "Repeat all",
            Self::RepeatOne => "Repeat one",
            Self::Like => "Like",
            Self::Dislike => "Dislike",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::RefreshDownloads => "Refresh downloads",
        }
    }

    pub fn needs_track(self) -> bool {
        matches!(self, Self::PlayNow | Self::PlayNext | Self::AddToQueue | Self::Download)
    }
}

pub fn command_matches(query: &str) -> Vec<AeriCommandPreset> {
    let query = query.trim().trim_start_matches('>').to_lowercase();
    AeriCommandPreset::ALL
        .into_iter()
        .filter(|preset| query.is_empty() || preset.title().to_lowercase().contains(&query))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeriWord {
    pub text_range: (usize, usize),
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AeriLyricLine {
    pub text: String,
    pub words: Vec<AeriWord>,
}

/// Smooth demo timing when the bridge does not expose lyrics yet. A bridge may
/// replace this with true word timings through a `lyrics` event.
pub fn synthetic_word_line(track: &AeriTrack, position: f32) -> AeriLyricLine {
    let title = if track.title.trim().is_empty() { "Aeri" } else { track.title.trim() };
    let text = format!("{title} — word-by-word animation");
    let duration = track.duration_secs.max(24.0);
    let words: Vec<&str> = text.split_whitespace().collect();
    let count = words.len().max(1) as f32;
    let offset = (position / duration * count).floor();
    let mut cursor = 0usize;
    let cues = words
        .iter()
        .enumerate()
        .map(|(i, word)| {
            let start_byte = cursor;
            cursor += word.len() + 1;
            let base = (i as f32 + offset) / count * duration;
            AeriWord {
                text_range: (start_byte, start_byte + word.len()),
                start: base,
                end: base + duration / count,
            }
        })
        .collect();
    AeriLyricLine { text, words: cues }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AeriHit {
    None,
    Toggle,
    Previous,
    Next,
    Seek(f32),
    SearchResult(usize),
    QueueItem(usize),
    DownloadItem(usize),
    Command(usize),
    OpenSearch,
}

#[derive(Debug, Clone, Default)]
pub struct AeriLayout {
    pub zones: Vec<(AeriHit, Rect)>,
    pub max_scroll: usize,
}

impl AeriLayout {
    pub fn clear(&mut self) {
        self.zones.clear();
        self.max_scroll = 0;
    }

    pub fn push(&mut self, hit: AeriHit, rect: Rect) {
        self.zones.push((hit, rect));
    }

    pub fn hit_test(&self, x: f32, y: f32) -> AeriHit {
        self.zones
            .iter()
            .rev()
            .find_map(|(hit, rect)| rect.contains(x, y).then_some(*hit))
            .unwrap_or(AeriHit::None)
    }
}

pub struct AeriBridgeService {
    settings: AeriSettings,
    socket: Option<WebSocket<MaybeTlsStream<TcpStream>>>,
    next_connect: Instant,
    next_extension_poll: Instant,
    snapshot: AeriSnapshot,
    pending_play_id: Option<String>,
    pending_play_at: Option<Instant>,
    pending_actions: VecDeque<AeriAction>,
}

impl AeriBridgeService {
    pub fn new(settings: AeriSettings) -> Self {
        Self {
            settings,
            socket: None,
            next_connect: Instant::now(),
            next_extension_poll: Instant::now(),
            snapshot: AeriSnapshot::default(),
            pending_play_id: None,
            pending_play_at: None,
            pending_actions: VecDeque::new(),
        }
    }

    pub fn set_settings(&mut self, settings: AeriSettings) {
        let reconnect = settings.endpoint != self.settings.endpoint;
        self.settings = settings;
        if reconnect {
            self.socket = None;
            self.next_connect = Instant::now();
            self.snapshot.connected = false;
        }
    }

    pub fn snapshot(&self) -> &AeriSnapshot { &self.snapshot }

    pub fn send(&mut self, action: AeriAction) {
        if matches!(action, AeriAction::PlayNow(_)) {
            self.pending_play_id = match &action {
                AeriAction::PlayNow(id) => Some(id.clone()),
                _ => None,
            };
            self.pending_play_at = Some(Instant::now());
        }
        self.pending_actions.push_back(action);
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if !self.settings.enabled {
            if self.snapshot.connected {
                self.snapshot.connected = false;
                changed = true;
            }
            self.socket = None;
            return changed;
        }

        if self.socket.is_none() && Instant::now() >= self.next_connect {
            match connect(&self.settings.endpoint) {
                Ok((mut socket, _)) => {
                    if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
                        let _ = stream.set_nonblocking(true);
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(1)));
                    }
                    self.socket = Some(socket);
                    self.snapshot.connected = true;
                    self.snapshot.revision = self.snapshot.revision.wrapping_add(1);
                    changed = true;
                    // Extension requests are harmless for a bridge that only
                    // forwards the stock Aeri protocol.
                    self.pending_actions.push_back(AeriAction::RefreshPlaylists);
                    self.pending_actions.push_back(AeriAction::RefreshDownloads);
                }
                Err(_) => {
                    self.snapshot.connected = false;
                    self.next_connect = Instant::now() + Duration::from_secs(2);
                }
            }
        }

        if self.socket.is_none() {
            return changed;
        }

        let mut outgoing: Vec<String> = Vec::new();
        while let Some(action) = self.pending_actions.pop_front() {
            outgoing.push(action.payload().to_string());
        }
        if !outgoing.is_empty() {
            let failed = match self.socket.as_mut() {
                Some(socket) => outgoing
                    .iter()
                    .any(|text| socket.send(Message::Text(text.clone())).is_err()),
                None => false,
            };
            if failed {
                self.socket = None;
                self.snapshot.connected = false;
                self.next_connect = Instant::now() + Duration::from_secs(2);
                return true;
            }
        }

        if Instant::now() >= self.next_extension_poll {
            self.next_extension_poll = Instant::now() + Duration::from_millis(self.settings.poll_ms as u64 * 10);
            // Position comes from snapshots; only refresh optional download/search
            // state at a slow cadence.
        }

        let mut incoming: Vec<String> = Vec::new();
        let mut disconnected = false;
        if let Some(socket) = self.socket.as_mut() {
            loop {
                match socket.read() {
                    Ok(Message::Text(text)) => incoming.push(text.to_string()),
                    Ok(Message::Close(_)) => {
                        disconnected = true;
                        break;
                    }
                    Ok(_) => {}
                    Err(tungstenite::Error::Io(err)) if err.kind() == io::ErrorKind::WouldBlock => break,
                    Err(_) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.socket = None;
            self.snapshot.connected = false;
            self.next_connect = Instant::now() + Duration::from_secs(2);
            return true;
        }
        for text in &incoming {
            if self.handle_frame(text) {
                changed = true;
            }
        }
        changed
    }

    fn handle_frame(&mut self, text: &str) -> bool {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else { return false; };
        match value.get("event").and_then(|v| v.as_str()) {
            Some("search_results") => {
                let results = value
                    .get("results")
                    .and_then(|v| v.as_array())
                    .map(|rows| rows.iter().filter_map(parse_track).take(AERI_SEARCH_LIMIT).collect())
                    .unwrap_or_default();
                self.snapshot.search_results = results;
                self.bump();
                true
            }
            Some("downloads") => {
                let groups = value
                    .get("playlists")
                    .and_then(|v| v.as_array())
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|row| {
                                let obj = row.as_object()?;
                                Some(AeriDownloadGroup {
                                    id: obj.get("id")?.as_str()?.to_string(),
                                    title: obj.get("title").and_then(|v| v.as_str()).unwrap_or("Downloads").into(),
                                    tracks: obj
                                        .get("tracks")
                                        .and_then(|v| v.as_array())
                                        .map(|tracks| tracks.iter().filter_map(parse_track).collect())
                                        .unwrap_or_default(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.snapshot.downloads = groups;
                self.bump();
                true
            }
            Some("download_result") => {
                let ok = matches!(
                    value.get("status").and_then(|v| v.as_str()),
                    Some("success" | "already_downloaded")
                );
                if ok { self.pending_actions.push_back(AeriAction::RefreshDownloads); }
                true
            }
            _ => self.handle_snapshot(&value),
        }
    }

    fn handle_snapshot(&mut self, value: &serde_json::Value) -> bool {
        let Ok(wire) = serde_json::from_value::<WireSnapshot>(value.clone()) else { return false; };
        let track = wire_track(&wire);
        self.snapshot.has_track = track.is_some();
        self.snapshot.current = track;
        self.snapshot.current_index = wire.index;
        self.snapshot.playing = wire.playing;
        self.snapshot.liked = wire.liked;
        self.snapshot.disliked = wire.disliked;
        self.snapshot.shuffle = wire.shuffle;
        self.snapshot.repeat = match wire.repeat.as_str() {
            "all" => AeriRepeatMode::All,
            "one" => AeriRepeatMode::One,
            _ => AeriRepeatMode::Off,
        };
        self.snapshot.volume = wire.volume.clamp(0.0, 1.0);
        self.snapshot.position_secs = wire.position.max(0.0);
        self.snapshot.duration_secs = wire.duration.max(0.0);
        self.snapshot.up_next = wire
            .up_next
            .into_iter()
            .take(AERI_QUEUE_LIMIT)
            .map(|row| AeriQueueItem {
                index: row.index,
                track: AeriTrack {
                    id: row.id,
                    title: row.title,
                    artist: row.artist,
                    album: row.album.unwrap_or_default(),
                    cover_url: row.cover_url.unwrap_or_default(),
                    duration_secs: row.duration.unwrap_or(0.0),
                    path: String::new(),
                    format: String::new(),
                },
            })
            .collect();
        if let Some(accent) = parse_palette(wire.palette) {
            self.snapshot.accent = accent;
        }
        self.snapshot.captured_at = Instant::now();
        self.snapshot.connected = true;
        self.bump();

        if let (Some(id), Some(started)) = (self.pending_play_id.clone(), self.pending_play_at) {
            if started.elapsed() > Duration::from_secs(8) {
                self.pending_play_id = None;
                self.pending_play_at = None;
            } else if let Some(item) = self.snapshot.up_next.iter().find(|item| item.track.id == id) {
                self.pending_actions.push_back(AeriAction::PlayQueueIndex(item.index, id));
                self.pending_play_id = None;
                self.pending_play_at = None;
            }
        }
        true
    }

    fn bump(&mut self) {
        self.snapshot.revision = self.snapshot.revision.wrapping_add(1);
    }
}

pub fn search_downloads(snapshot: &AeriSnapshot, query: &str) -> Vec<AeriTrack> {
    let query = query.trim().to_lowercase();
    snapshot
        .downloaded_tracks()
        .filter(|track| query.is_empty()
            || format!("{} {} {}", track.title, track.artist, track.album).to_lowercase().contains(&query))
        .cloned()
        .collect()
}

pub fn offline_results(snapshot: &AeriSnapshot, query: &str) -> Vec<AeriTrack> {
    search_downloads(snapshot, query)
}

pub fn online_results(snapshot: &AeriSnapshot, query: &str) -> Vec<AeriTrack> {
    if query.trim().is_empty() { return snapshot.search_results.clone(); }
    let q = query.trim().to_lowercase();
    snapshot
        .search_results
        .iter()
        .filter(|track| format!("{} {} {}", track.title, track.artist, track.album).to_lowercase().contains(&q))
        .cloned()
        .collect()
}
