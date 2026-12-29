//! Disk-space widget plugin.
//!
//! Moved out of `src/widgets.rs` as the first widget behind the
//! [`WidgetPlugin`] registry: the host no longer names Disk, it walks
//! `crate::plugins::all()` and asks each plugin for its hash, width and
//! drawing.

use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext5, ID2D1SolidColorBrush};

use crate::config::AppConfig;
use crate::disk::{DiskExpandedStyle, DiskSnapshot, DiskWidgetStyle, format_capacity};
use crate::gfx::rgba;
use crate::island::renderer::Rect;
use crate::plugins::{WidgetMeta, WidgetPlugin};
use crate::widgets::{
    SINGLE_LINE_H, WidgetKind, WidgetRenderer, WidgetSnapshot, fnv_str, primary_text_color,
    secondary_text_color, single_line_y,
};

pub struct DiskPlugin;

impl WidgetPlugin for DiskPlugin {
    fn kind(&self) -> WidgetKind {
        WidgetKind::Disk
    }

    fn meta(&self) -> WidgetMeta {
        WidgetMeta {
            key: "disk",
            label_zh: "磁盘空间",
        }
    }

    fn enabled(&self, cfg: &AppConfig) -> bool {
        cfg.disk_widget_enabled
    }

    fn mix_hash(&self, mut h: u64, cfg: &AppConfig, snap: &WidgetSnapshot) -> u64 {
        let mix = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(0x100000001b3);
        };
        let label = snap.disk.compact_label(cfg.disk_style);
        let sys_pct = snap
            .disk
            .system_drive()
            .map(|d| d.used_percent as u64)
            .unwrap_or(0);
        let sys_free_mb = snap
            .disk
            .system_drive()
            .map(|d| d.free_bytes / (1024 * 1024))
            .unwrap_or(0);
        mix(&mut h, cfg.disk_style as u64);
        mix(&mut h, fnv_str(&label));
        mix(&mut h, sys_pct);
        mix(&mut h, sys_free_mb);
        mix(&mut h, snap.disk.revision);
        mix(&mut h, snap.disk.drives.len() as u64);
        h
    }

    fn compact_width(&self, r: &WidgetRenderer, cfg: &AppConfig, snap: &WidgetSnapshot) -> f32 {
        let label = snap.disk.compact_label(cfg.disk_style);
        match cfg.disk_style {
            DiskWidgetStyle::IconOnly => 24.0,
            DiskWidgetStyle::DrivePercent => {
                let tw = r.measure_text_width(&label, &r.fmt_single_lead, 120.0).ceil();
                (20.0 + tw + 3.0).clamp(40.0, 120.0)
            }
            DiskWidgetStyle::FreeSpace => {
                let tw = r.measure_text_width(&label, &r.fmt_single_lead, 160.0).ceil();
                (20.0 + tw + 3.0).clamp(48.0, 152.0)
            }
        }
    }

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
    ) {
        draw_compact(r, dc, brush, cfg, &snap.disk, slot, is_dark, alpha);
    }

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
    ) {
        draw_expanded(r, dc, brush, cfg, &snap.disk, pill, is_dark, alpha);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_compact(
    r: &WidgetRenderer,
    dc: &ID2D1DeviceContext5,
    brush: &ID2D1SolidColorBrush,
    cfg: &AppConfig,
    disk: &DiskSnapshot,
    slot: Rect,
    is_dark: bool,
    alpha: f32,
) {
        let cy = slot.y + slot.h * 0.5;
        let icon_rgb: u32 = if is_dark { 0xD4D9E2 } else { 0x363B45 };
        let fg = primary_text_color(is_dark, alpha);
        match cfg.disk_style {
            DiskWidgetStyle::IconOnly => {
                r.weather_svg.borrow_mut().draw(
                    dc,
                    crate::gfx::svg::IconKind::HardDrive,
                    slot.x + slot.w * 0.5,
                    cy,
                    13.5,
                    icon_rgb,
                    0.94 * alpha,
                );
            }
            _ => {
                r.weather_svg.borrow_mut().draw(
                    dc,
                    crate::gfx::svg::IconKind::HardDrive,
                    slot.x + 10.5,
                    cy,
                    13.5,
                    icon_rgb,
                    0.94 * alpha,
                );
                let label = disk.compact_label(cfg.disk_style);
                if !label.is_empty() {
                    let warn = disk
                        .system_drive()
                        .map(|d| d.used_percent >= 90)
                        .unwrap_or(false);
                    let col = if warn {
                        rgba(0.97, 0.44, 0.44, 0.95 * alpha)
                    } else {
                        fg
                    };
                    r.draw_direct_text(
                        dc,
                        &label,
                        &r.fmt_single_lead,
                        Rect {
                            x: slot.x + 20.0,
                            y: single_line_y(cy),
                            w: (slot.w - 22.0).max(16.0),
                            h: SINGLE_LINE_H,
                        },
                        brush,
                        col,
                    );
                }
            }
        }
    }

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_expanded(
    r: &WidgetRenderer,
    dc: &ID2D1DeviceContext5,
    brush: &ID2D1SolidColorBrush,
    cfg: &AppConfig,
    disk: &DiskSnapshot,
    pill: Rect,
    is_dark: bool,
    alpha: f32,
) {
        let text_pri = primary_text_color(is_dark, alpha);
        let text_sec = secondary_text_color(is_dark, alpha);
        let accent_rgb: [f32; 3] = if is_dark {
            [0.38, 0.75, 0.97]
        } else {
            [0.01, 0.52, 0.78]
        };
        let acc_col = rgba(accent_rgb[0], accent_rgb[1], accent_rgb[2], 0.96 * alpha);
        let pad_x = 14.0;
        let inner_w = (pill.w - pad_x * 2.0).max(160.0);

        let meta = match disk.system_drive() {
            Some(d) => {
                if crate::i18n::is_english() {
                    format!(
                        "{} {}% · {} free",
                        d.label,
                        d.used_percent,
                        format_capacity(d.free_bytes)
                    )
                } else {
                    format!(
                        "{} {}% · 剩余 {}",
                        d.label,
                        d.used_percent,
                        format_capacity(d.free_bytes)
                    )
                }
            }
            None => String::new(),
        };
        r.draw_card_header(dc, brush, pill, "磁盘", "空间", accent_rgb, &meta, is_dark, alpha);

        let card_y = pill.y + 42.0;
        let card_h = (pill.h - 42.0 - 14.0).max(56.0);
        let shown: Vec<&crate::disk::DiskDriveInfo> = disk.drives.iter().take(3).collect();

        if shown.is_empty() {
            let hint = if crate::i18n::is_english() {
                "No drives detected"
            } else {
                "未检测到可用磁盘"
            };
            r.draw_direct_text(
                dc,
                hint,
                &r.fmt_exp_center,
                Rect {
                    x: pill.x + pad_x,
                    y: card_y + card_h * 0.5 - 8.0,
                    w: inner_w,
                    h: 16.0,
                },
                brush,
                text_sec,
            );
            return;
        }

        match cfg.disk_expanded_style {
            DiskExpandedStyle::DriveList => {
                let row_h = (card_h / shown.len() as f32).max(22.0);
                for (i, d) in shown.iter().enumerate() {
                    let y = card_y + i as f32 * row_h;
                    r.draw_direct_text(
                        dc,
                        &d.label,
                        &r.fmt_exp_sub,
                        Rect { x: pill.x + pad_x, y: y + 1.0, w: 36.0, h: 13.0 },
                        brush,
                        acc_col,
                    );
                    let pct_s = format!("{}%", d.used_percent);
                    r.draw_direct_text(
                        dc,
                        &pct_s,
                        &r.fmt_exp_right_sub,
                        Rect {
                            x: pill.x + pad_x + inner_w - 44.0,
                            y: y + 2.0,
                            w: 44.0,
                            h: 13.0,
                        },
                        brush,
                        text_pri,
                    );
                    let detail = format!(
                        "{} / {}",
                        format_capacity(d.free_bytes),
                        format_capacity(d.total_bytes)
                    );
                    r.draw_direct_text(
                        dc,
                        &detail,
                        &r.fmt_exp_tiny_left,
                        Rect {
                            x: pill.x + pad_x + 38.0,
                            y: y + 3.0,
                            w: (inner_w - 92.0).max(24.0),
                            h: 12.0,
                        },
                        brush,
                        text_sec,
                    );
                    r.draw_luminous_hbar(
                        dc,
                        brush,
                        Rect {
                            x: pill.x + pad_x,
                            y: y + row_h - 9.0,
                            w: inner_w,
                            h: 5.0,
                        },
                        d.used_percent as f32 / 100.0,
                        accent_rgb,
                        is_dark,
                        alpha,
                    );
                }
            }
            DiskExpandedStyle::Cards => {
                let gap = 8.0;
                let n = shown.len() as f32;
                let card_w = (inner_w - gap * (n - 1.0)) / n;
                for (idx, d) in shown.iter().enumerate() {
                    let cr = Rect {
                        x: pill.x + pad_x + idx as f32 * (card_w + gap),
                        y: card_y,
                        w: card_w,
                        h: card_h,
                    };
                    r.draw_luminous_bento_card(dc, brush, cr, 14.0, accent_rgb, is_dark, alpha);
                    r.draw_direct_text(
                        dc,
                        &d.label,
                        &r.fmt_exp_sub,
                        Rect { x: cr.x + 10.0, y: cr.y + 7.0, w: 40.0, h: 13.0 },
                        brush,
                        acc_col,
                    );
                    let pct_s = format!("{}%", d.used_percent);
                    r.draw_direct_text(
                        dc,
                        &pct_s,
                        &r.fmt_exp_card_num,
                        Rect { x: cr.x + 10.0, y: cr.y + 20.0, w: cr.w - 20.0, h: 24.0 },
                        brush,
                        text_pri,
                    );
                    let free_s = if crate::i18n::is_english() {
                        format!("{} free", format_capacity(d.free_bytes))
                    } else {
                        format!("剩余 {}", format_capacity(d.free_bytes))
                    };
                    r.draw_direct_text(
                        dc,
                        &free_s,
                        &r.fmt_exp_tiny_left,
                        Rect { x: cr.x + 10.0, y: cr.y + 46.0, w: cr.w - 20.0, h: 12.0 },
                        brush,
                        text_sec,
                    );
                    r.draw_luminous_hbar(
                        dc,
                        brush,
                        Rect {
                            x: cr.x + 10.0,
                            y: cr.y + cr.h - 13.0,
                            w: (cr.w - 20.0).max(24.0),
                            h: 6.0,
                        },
                        d.used_percent as f32 / 100.0,
                        accent_rgb,
                        is_dark,
                        alpha,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// The sky of each prayer: (top, bottom) of the card's gradient.
    fn prayer_palette(row: usize, is_dark: bool) -> ([f32; 3], [f32; 3]) {
        if is_dark {
            match row {
                0 => ([0.13, 0.15, 0.36], [0.32, 0.26, 0.55]), // Fajr — dawn indigo
                1 => ([0.36, 0.22, 0.30], [0.85, 0.48, 0.32]), // Sunrise
                2 => ([0.10, 0.30, 0.55], [0.30, 0.62, 0.88]), // Dhuhr — midday blue
                3 => ([0.14, 0.34, 0.42], [0.42, 0.66, 0.62]), // Asr — afternoon
                4 => ([0.42, 0.16, 0.18], [0.92, 0.52, 0.30]), // Maghrib — sunset
                _ => ([0.05, 0.07, 0.22], [0.16, 0.24, 0.52]), // Isha — night
            }
        } else {
            match row {
                0 => ([0.78, 0.80, 0.96], [0.90, 0.86, 0.98]),
                1 => ([0.98, 0.88, 0.82], [1.0, 0.92, 0.80]),
                2 => ([0.76, 0.87, 0.98], [0.90, 0.95, 1.0]),
                3 => ([0.80, 0.93, 0.90], [0.93, 0.97, 0.92]),
                4 => ([0.99, 0.86, 0.78], [1.0, 0.92, 0.84]),
                _ => ([0.80, 0.83, 0.95], [0.88, 0.90, 0.98]),
            }
        }
    }
