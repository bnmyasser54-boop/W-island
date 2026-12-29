//! Widget plugin registry.
//!
//! A widget that has been migrated to this module lives in its own file under
//! `src/plugins/` and implements [`WidgetPlugin`]. The host (`src/widgets.rs`)
//! no longer names the widget by hand: it walks [`all`] and asks each plugin
//! for its cache hash, its compact width and its drawing.
//!
//! Adding a widget behind the registry is: one file here + one entry in
//! [`REGISTRY`]. Everything else (config fields, settings page, sidebar
//! order, i18n) is still wired the old way until those parts get the same
//! treatment.

pub mod disk;

use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext5, ID2D1SolidColorBrush};

use crate::config::AppConfig;
use crate::island::renderer::Rect;
use crate::widgets::{WidgetKind, WidgetRenderer, WidgetSnapshot};

/// Static description of a widget, used by the host for labels and keys.
#[derive(Debug, Clone, Copy)]
pub struct WidgetMeta {
    /// Stable ASCII key (config / settings / i18n lookups).
    pub key: &'static str,
    /// Chinese label kept for the existing UI strings.
    pub label_zh: &'static str,
}

/// One widget, registered in [`REGISTRY`].
///
/// The host passes itself (`&WidgetRenderer`) so a plugin can use the shared
/// font formats and drawing helpers without owning them.
pub trait WidgetPlugin: Send + Sync {
    /// Which [`WidgetKind`] this plugin implements.
    fn kind(&self) -> WidgetKind;

    /// Static metadata.
    fn meta(&self) -> WidgetMeta;

    /// Whether the widget is switched on in the config.
    fn enabled(&self, cfg: &AppConfig) -> bool;

    /// Mix everything the widget's picture depends on into a cache hash.
    /// Used by `compute_widget_cache_key` and by the compact-width cache.
    fn mix_hash(&self, h: u64, cfg: &AppConfig, snap: &WidgetSnapshot) -> u64;

    /// Exact compact strip width, measured with the renderer's fonts.
    fn compact_width(&self, r: &WidgetRenderer, cfg: &AppConfig, snap: &WidgetSnapshot) -> f32;

    /// Draw the compact strip content inside `slot`.
    #[allow(clippy::too_many_arguments)]
    fn draw_compact(
        &self,
        r: &WidgetRenderer,
        dc: &ID2D1DeviceContext5,
        brush: &ID2D1SolidColorBrush,
        cfg: &AppConfig,
        snap: &WidgetSnapshot,
        slot: Rect,
        is_dark: bool,
        alpha: f32,
    );

    /// Draw the expanded card inside `pill`.
    #[allow(clippy::too_many_arguments)]
    fn draw_expanded(
        &self,
        r: &WidgetRenderer,
        dc: &ID2D1DeviceContext5,
        brush: &ID2D1SolidColorBrush,
        cfg: &AppConfig,
        snap: &WidgetSnapshot,
        pill: Rect,
        is_dark: bool,
        alpha: f32,
    );
}

static DISK_PLUGIN: disk::DiskPlugin = disk::DiskPlugin;

/// Every migrated widget. Add new plugins here.
static REGISTRY: [&'static dyn WidgetPlugin; 1] = [&DISK_PLUGIN];

/// All registered plugins.
pub fn all() -> &'static [&'static dyn WidgetPlugin] {
    &REGISTRY
}

/// The plugin that implements `kind`, if it has been migrated yet.
pub fn by_kind(kind: WidgetKind) -> Option<&'static dyn WidgetPlugin> {
    REGISTRY.iter().copied().find(|p| p.kind() == kind)
}
