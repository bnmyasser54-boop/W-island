//! Aeri music player integration.
//!
//! Pure protocol, link-parsing, capability and debounce helpers for Aeri's
//! Remote Control WebSocket (`ws://127.0.0.1:26540`). No `windows` types, so
//! everything here is unit-tested off Windows.

pub mod capabilities;
pub mod debounce;
pub mod protocol;
pub mod ytlink;
