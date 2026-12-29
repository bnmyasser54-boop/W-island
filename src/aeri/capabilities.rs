//! Capability manifest for the Aeri integration.
//!
//! Every capability is tied to something actually verified in Aeri's source at
//! commit `a5bff248e6b099e1e8a62af447431a650c0f5d40`:
//! - `remote.rs` for the Remote Control WebSocket (`ws://127.0.0.1:26540`);
//! - `downloads.rs` / `backend.rs` for the local library and downloads;
//! - `lyrics.rs` for word-timed lyrics.
//!
//! A capability is never claimed because a UI has a button for it: it is
//! claimed only when the wire protocol carries it. The four `EXTENSION_ADDS`
//! items are NOT in Aeri at the verified commit; they need an Aeri extension
//! that does not exist yet, so they are reported as unsupported.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A capability the integration may use. `supported` is what the protocol
/// offers today; `needs_extension` marks the ones the Aeri patch adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Read the current snapshot (title, artist, cover, position, state).
    State,
    /// Play / pause.
    Playback,
    /// Skip forward / back.
    Skip,
    /// Whole-volume steps and an absolute 0..1 level.
    Volume,
    /// Like / dislike the playing song.
    Rating,
    /// Shuffle and repeat modes.
    Modes,
    /// Seek within the playing song.
    Seek,
    /// Jump to a queue index, remove, reorder, enqueue a video id.
    Queue,
    /// List editable playlists and add a song to one.
    Playlists,
    /// A cover image for the playing song.
    Cover,
    /// Search Aeri's catalogue by text. **Not in the stock protocol.**
    Search,
    /// Download a song or playlist. **Not in the stock protocol.**
    Downloads,
    /// List the songs kept on disk and play them without a network.
    /// **Not in the stock protocol.**
    Offline,
    /// Word-timed lyrics. **Not in the stock protocol.**
    Lyrics,
}

/// What the stock Aeri Remote Control protocol carries (verified).
pub const STOCK_PROTOCOL: &[Capability] = &[
    Capability::State,
    Capability::Playback,
    Capability::Skip,
    Capability::Volume,
    Capability::Rating,
    Capability::Modes,
    Capability::Seek,
    Capability::Queue,
    Capability::Playlists,
    Capability::Cover,
];

/// Needed by the integration but absent from stock Aeri (no extension written yet).
pub const EXTENSION_ADDS: &[Capability] = &[
    Capability::Search,
    Capability::Downloads,
    Capability::Offline,
    Capability::Lyrics,
];

pub const ALL_CAPABILITIES: &[Capability] = &[
    Capability::State,
    Capability::Playback,
    Capability::Skip,
    Capability::Volume,
    Capability::Rating,
    Capability::Modes,
    Capability::Seek,
    Capability::Queue,
    Capability::Playlists,
    Capability::Cover,
    Capability::Search,
    Capability::Downloads,
    Capability::Offline,
    Capability::Lyrics,
];

impl Capability {
    pub fn id(self) -> &'static str {
        match self {
            Self::State => "state",
            Self::Playback => "playback",
            Self::Skip => "skip",
            Self::Volume => "volume",
            Self::Rating => "rating",
            Self::Modes => "modes",
            Self::Seek => "seek",
            Self::Queue => "queue",
            Self::Playlists => "playlists",
            Self::Cover => "cover",
            Self::Search => "search",
            Self::Downloads => "downloads",
            Self::Offline => "offline",
            Self::Lyrics => "lyrics",
        }
    }

    /// A one-line description for the manifest and the settings page.
    pub fn description(self) -> &'static str {
        match self {
            Self::State => "Current song, artist, cover, position and playback state over the snapshot.",
            Self::Playback => "`toggle` play/pause.",
            Self::Skip => "`next` and `prev`.",
            Self::Volume => "`volume_up`, `volume_down`, `set_volume` (0.0-1.0).",
            Self::Rating => "`like` and `dislike` (toggle or explicit).",
            Self::Modes => "`shuffle`, `repeat` (off/all/one).",
            Self::Seek => "`seek` to a position in seconds.",
            Self::Queue => "`jump`, `remove`, `move`, `enqueue` (video id, next or end).",
            Self::Playlists => "`get_playlists`, `add_to_playlist` (PL id).",
            Self::Cover => "A cover URL on the snapshot (`cover_url`), fetched over the network.",
            Self::Search => "Search Aeri's catalogue. Not in the stock protocol; needs an Aeri extension (not written).",
            Self::Downloads => "Download songs/playlists. Not in the stock protocol; needs an Aeri extension (not written).",
            Self::Offline => "Browse and play the on-disk library with no network. Not in the stock protocol; needs an Aeri extension (not written).",
            Self::Lyrics => "Word-timed lyrics. Not in the stock protocol; needs an Aeri extension (not written).",
        }
    }

    /// Which transport carries it.
    pub fn source(self) -> &'static str {
        if EXTENSION_ADDS.contains(&self) {
            "aeri-extension"
        } else {
            "aeri-remote"
        }
    }
}

/// The runtime capability set: what the connected server actually answered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySet {
    /// Capability ids the server said it supports.
    #[serde(default)]
    pub supported: Vec<String>,
    /// The server's protocol name and version, when it told us.
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub server_version: String,
}

impl CapabilitySet {
    pub fn supports(&self, c: Capability) -> bool {
        self.supported.iter().any(|s| s == c.id())
    }

    /// Everything the stock protocol is known to carry. Used before the server
    /// answers a `hello`, so the UI can already show what to expect.
    pub fn stock_defaults() -> Self {
        Self {
            supported: STOCK_PROTOCOL.iter().map(|c| c.id().to_string()).collect(),
            protocol: "aeri-remote".into(),
            server_version: String::new(),
        }
    }

    /// The manifest as JSON, for the settings page and the report.
    pub fn manifest_json(&self) -> Value {
        let items: Vec<Value> = ALL_CAPABILITIES
            .iter()
            .map(|c| {
                json!({
                    "id": c.id(),
                    "description": c.description(),
                    "source": c.source(),
                    "supported": self.supports(*c),
                })
            })
            .collect();
        json!({
            "protocol": self.protocol,
            "server_version": self.server_version,
            "capabilities": items,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_protocol_carries_the_verified_commands() {
        let s = CapabilitySet::stock_defaults();
        for c in STOCK_PROTOCOL {
            assert!(s.supports(*c), "{:?}", c.id());
        }
        for c in EXTENSION_ADDS {
            assert!(!s.supports(*c), "{:?} must not be claimed", c.id());
        }
    }

    #[test]
    fn manifest_lists_every_capability_with_its_state() {
        let m = CapabilitySet::stock_defaults().manifest_json();
        let items = m["capabilities"].as_array().unwrap();
        assert_eq!(items.len(), ALL_CAPABILITIES.len());
        let state = items.iter().find(|i| i["id"] == "state").unwrap();
        assert_eq!(state["source"], "aeri-remote");
        assert_eq!(state["supported"], true);
        let search = items.iter().find(|i| i["id"] == "search").unwrap();
        assert_eq!(search["source"], "aeri-extension");
        assert_eq!(search["supported"], false);
    }

    #[test]
    fn a_set_from_the_server_is_honoured() {
        let s = CapabilitySet {
            supported: vec!["state".into(), "search".into()],
            protocol: "aeri-remote".into(),
            server_version: "0.5.1".into(),
        };
        assert!(s.supports(Capability::State));
        assert!(s.supports(Capability::Search));
        assert!(!s.supports(Capability::Downloads));
    }
}
