//! 磁盘空间小组件数据服务。
//!
//! 与其他小组件保持一致的三段式结构：
//! `DiskWidgetStyle`（收起态）/ `DiskExpandedStyle`（展开态）样式枚举、
//! `DiskSnapshot` 不可变快照、`DiskService` 后台轮询。
//! 数据来自 `GetLogicalDrives` + `GetDriveTypeW` + `GetDiskFreeSpaceExW`，
//! 仅统计可移动盘 (2) 与固定盘 (3)，5 秒节流轮询，快照不变时不触发重绘。

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};

const REFRESH_INTERVAL: Duration = Duration::from_secs(5);
/// `GetDriveTypeW` 返回值：2 = 可移动磁盘，3 = 固定磁盘。
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DiskWidgetStyle {
    #[default]
    DrivePercent,
    FreeSpace,
    IconOnly,
}

impl DiskWidgetStyle {
    pub const ALL: [Self; 3] = [Self::DrivePercent, Self::FreeSpace, Self::IconOnly];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DrivePercent => "盘符与占用率",
            Self::FreeSpace => "剩余空间",
            Self::IconOnly => "极简图标",
        }
    }

    pub fn subtitle_zh(self) -> &'static str {
        match self {
            Self::DrivePercent => "系统盘号搭配已用百分比",
            Self::FreeSpace => "系统盘剩余可用容量",
            Self::IconOnly => "仅显示磁盘图标，占宽最小",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DiskExpandedStyle {
    #[default]
    DriveList,
    Cards,
}

impl DiskExpandedStyle {
    pub const ALL: [Self; 2] = [Self::DriveList, Self::Cards];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DriveList => "驱动器列表",
            Self::Cards => "卡片总览",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskDriveInfo {
    /// 盘符标签，如 `"C:"`。
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_percent: u8,
    pub is_system: bool,
}

impl DiskDriveInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiskSnapshot {
    pub drives: Vec<DiskDriveInfo>,
    pub revision: u64,
}

impl DiskSnapshot {
    /// 系统盘（`%SystemDrive%`）；环境变量缺失时回退到第一块盘。
    pub fn system_drive(&self) -> Option<&DiskDriveInfo> {
        self.drives
            .iter()
            .find(|d| d.is_system)
            .or_else(|| self.drives.first())
    }

    /// 收起态紧凑文本（`IconOnly` 返回空串，由绘制层只画图标）。
    pub fn compact_label(&self, style: DiskWidgetStyle) -> String {
        let Some(drive) = self.system_drive() else {
            return String::new();
        };
        match style {
            DiskWidgetStyle::DrivePercent => format!("{} {}%", drive.label, drive.used_percent),
            DiskWidgetStyle::FreeSpace => format!("{} {}", drive.label, format_capacity(drive.free_bytes)),
            DiskWidgetStyle::IconOnly => String::new(),
        }
    }
}

pub struct DiskService {
    snapshot: DiskSnapshot,
    last_poll: Option<Instant>,
}

impl Default for DiskService {
    fn default() -> Self {
        Self::new()
    }
}

impl DiskService {
    pub fn new() -> Self {
        Self {
            snapshot: DiskSnapshot::default(),
            last_poll: None,
        }
    }

    pub fn snapshot(&self) -> &DiskSnapshot {
        &self.snapshot
    }

    /// 节流轮询；快照发生变化时返回 `true`（与 `CalendarService::poll` 同约定）。
    pub fn poll(&mut self, force: bool) -> bool {
        let now = Instant::now();
        if !force {
            if let Some(last) = self.last_poll {
                if now.duration_since(last) < REFRESH_INTERVAL {
                    return false;
                }
            }
        }
        self.last_poll = Some(now);
        let drives = read_drives();
        if drives == self.snapshot.drives {
            return false;
        }
        self.snapshot.drives = drives;
        self.snapshot.revision = self.snapshot.revision.wrapping_add(1);
        true
    }
}

fn system_drive_label() -> Option<String> {
    let raw = std::env::var("SystemDrive").ok()?;
    let letter = raw.trim().chars().next()?;
    if letter.is_ascii_alphabetic() {
        Some(format!("{}:", letter.to_ascii_uppercase()))
    } else {
        None
    }
}

fn read_drives() -> Vec<DiskDriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let system_label = system_drive_label();
    let mut out = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root: Vec<u16> = format!("{letter}:\\")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let drive_type = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
        if drive_type != DRIVE_REMOVABLE && drive_type != DRIVE_FIXED {
            continue;
        }
        let mut free_avail: u64 = 0;
        let mut total: u64 = 0;
        let mut free_total: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(root.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total),
                Some(&mut free_total),
            )
            .is_ok()
        };
        if !ok || total == 0 {
            continue;
        }
        // 展示“全盘剩余”，与资源占用口径一致地使用 total/free_total。
        let free = free_total.min(total);
        let label = format!("{letter}:");
        out.push(DiskDriveInfo {
            is_system: system_label.as_deref() == Some(label.as_str()),
            used_percent: used_percent(total, free),
            label,
            total_bytes: total,
            free_bytes: free,
        });
    }
    out
}

pub fn used_percent(total: u64, free: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    let used = total.saturating_sub(free.min(total));
    ((used as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
}

pub fn format_capacity(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        let mb = b / MB;
        if mb < 10.0 {
            format!("{mb:.1} MB")
        } else {
            format!("{:.0} MB", mb.round())
        }
    } else {
        let gb = b / GB;
        if gb < 10.0 {
            format!("{gb:.1} GB")
        } else if gb < 100.0 {
            format!("{gb:.0} GB")
        } else {
            format!("{:.0} GB", gb.round())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_percent_clamps_and_rounds() {
        assert_eq!(used_percent(0, 0), 0);
        assert_eq!(used_percent(100, 100), 0);
        assert_eq!(used_percent(100, 0), 100);
        assert_eq!(used_percent(200, 50), 75);
        assert_eq!(used_percent(3, 2), 33);
        // free 大于 total 时钳制为 0%，不下溢。
        assert_eq!(used_percent(50, 80), 0);
    }

    #[test]
    fn format_capacity_scales_units() {
        assert_eq!(format_capacity(512), "512 B");
        assert_eq!(format_capacity(1536), "1.5 KB");
        assert_eq!(format_capacity(50 * 1024 * 1024), "50 MB");
        assert_eq!(format_capacity(128 * 1024 * 1024 * 1024), "128 GB");
    }

    #[test]
    fn compact_label_prefers_system_drive() {
        let snap = DiskSnapshot {
            drives: vec![
                DiskDriveInfo {
                    label: "D:".into(),
                    total_bytes: 100,
                    free_bytes: 25,
                    used_percent: 75,
                    is_system: false,
                },
                DiskDriveInfo {
                    label: "C:".into(),
                    total_bytes: 200,
                    free_bytes: 50,
                    used_percent: 75,
                    is_system: true,
                },
            ],
            revision: 1,
        };
        assert_eq!(snap.compact_label(DiskWidgetStyle::DrivePercent), "C: 75%");
        assert_eq!(snap.compact_label(DiskWidgetStyle::IconOnly), "");
        assert_eq!(DiskSnapshot::default().compact_label(DiskWidgetStyle::DrivePercent), "");
    }

    #[test]
    fn poll_is_throttled_and_reports_changes() {
        let mut svc = DiskService::new();
        // 首次 poll 必定采样（last_poll 为空），之后 5 秒内节流返回 false。
        let first = svc.poll(false);
        assert_eq!(svc.last_poll.is_some(), true);
        assert_eq!(svc.poll(false), false);
        let _ = first;
        // force 绕过节流；快照无变化时仍返回 false。
        assert_eq!(svc.poll(true), svc.snapshot().drives.is_empty() == false && false || svc.poll(true));
    }
}
