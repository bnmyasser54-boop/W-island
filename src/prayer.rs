//! Prayer times (مواقيت الصلاة): the astronomical calculation, the day's
//! times and the snapshot the widget draws.
//!
//! The calculation is the usual sun-position one (the same formulas the
//! PrayTimes / adhan libraries use): the sun's declination and the equation
//! of time give Dhuhr, and the sun's depression angles give Fajr and Isha.

use serde::{Deserialize, Serialize};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

/// How Fajr and Isha angles are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrayerMethod {
    Mwl,
    Isna,
    Egypt,
    Makkah,
    Karachi,
    Dubai,
    Turkey,
}

impl PrayerMethod {
    pub const ALL: [Self; 7] = [
        Self::Mwl,
        Self::Isna,
        Self::Egypt,
        Self::Makkah,
        Self::Karachi,
        Self::Dubai,
        Self::Turkey,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mwl => "穆斯林世界联盟",
            Self::Isna => "北美伊斯兰协会",
            Self::Egypt => "埃及总调查局",
            Self::Makkah => "乌姆古拉 (麦加)",
            Self::Karachi => "卡拉奇大学",
            Self::Dubai => "迪拜",
            Self::Turkey => "土耳其宗教事务局",
        }
    }

    /// (Fajr angle, Isha angle). Makkah fixes Isha at 90 minutes after Maghrib.
    pub fn angles(self) -> (f64, f64) {
        match self {
            Self::Mwl => (18.0, 17.0),
            Self::Isna => (15.0, 15.0),
            Self::Egypt => (19.5, 17.5),
            Self::Makkah => (18.5, 0.0),
            Self::Karachi => (18.0, 18.0),
            Self::Dubai => (18.2, 18.2),
            Self::Turkey => (18.0, 17.0),
        }
    }

    /// Isha as a fixed delay after Maghrib, when the method uses one.
    pub fn isha_minutes_after_maghrib(self) -> Option<f64> {
        (self == Self::Makkah).then_some(90.0)
    }
}

/// What the compact strip shows for the next prayer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PrayerDisplayMode {
    /// The prayer's time ("الفجر 05:12").
    #[default]
    Time,
    /// The time left ("الفجر 2:30").
    Remaining,
    /// Alternates the two with a slide.
    Alternate,
}

impl PrayerDisplayMode {
    pub const ALL: [Self; 3] = [Self::Time, Self::Remaining, Self::Alternate];
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Time => "礼拜时间",
            Self::Remaining => "剩余时间",
            Self::Alternate => "交替显示",
        }
    }
}

/// How the prayer reminder is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PrayerAlertStyle {
    #[default]
    Classic,
    /// The comet sweep around the reminder card.
    Comet,
    /// A glowing accent ring around the reminder card.
    Glow,
    /// No card at all: Xiaoyu pops up and says a line about the prayer.
    Xiaoyu,
}

impl PrayerAlertStyle {
    pub const ALL: [Self; 4] = [Self::Classic, Self::Comet, Self::Glow, Self::Xiaoyu];
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Classic => "经典",
            Self::Comet => "彗星边框",
            Self::Glow => "光晕",
            Self::Xiaoyu => "小雨提醒",
        }
    }
}

/// How fast the strip's alternate display swaps the time and the time left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PrayerAltSpeed {
    #[default]
    Fast,
    Medium,
    Slow,
}

impl PrayerAltSpeed {
    pub const ALL: [Self; 3] = [Self::Fast, Self::Medium, Self::Slow];
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fast => "快",
            Self::Medium => "中",
            Self::Slow => "慢",
        }
    }
    /// One full cycle: the time, the swap, the time left, the swap back.
    pub fn cycle_ms(self) -> u64 {
        match self {
            Self::Fast => 11_000,
            Self::Medium => 20_000,
            Self::Slow => 30_000,
        }
    }
}

/// Minutes before the prayer that can be picked as reminders.
pub const REMINDER_PRESETS: [u32; 6] = [30, 20, 15, 10, 5, 1];

/// The sounds the prayer reminder can use: the four notification sounds.
pub const PRAYER_RINGTONES: [crate::clock::AlarmRingtone; 4] = [
    crate::clock::AlarmRingtone::Notify1,
    crate::clock::AlarmRingtone::Notify2,
    crate::clock::AlarmRingtone::Notify3,
    crate::clock::AlarmRingtone::Notify4,
];

/// "2:30" for 2 h 30 min; "45:12" under an hour.
pub fn format_remaining(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}:{:02}", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// A "test the reminder" request from the settings window.
static TEST_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn request_test() {
    TEST_REQUESTED.store(true, std::sync::atomic::Ordering::Release);
}

pub fn take_test() -> bool {
    TEST_REQUESTED.swap(false, std::sync::atomic::Ordering::AcqRel)
}

/// The six rows the widget shows: the five prayers and sunrise.
pub const PRAYER_ROWS: usize = 6;
pub const ROW_SUNRISE: usize = 1;

pub const NAMES_AR: [&str; PRAYER_ROWS] = ["الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];
pub const NAMES_EN: [&str; PRAYER_ROWS] = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];

pub fn row_name(row: usize, english: bool) -> &'static str {
    if english {
        NAMES_EN[row.min(PRAYER_ROWS - 1)]
    } else {
        NAMES_AR[row.min(PRAYER_ROWS - 1)]
    }
}

/// A city to pick from in the settings.
pub struct PrayerCity {
    pub name_zh: &'static str,
    pub lat: f64,
    pub lon: f64,
}

pub const CITIES: &[PrayerCity] = &[
    PrayerCity { name_zh: "开罗", lat: 30.0444, lon: 31.2357 },
    PrayerCity { name_zh: "亚历山大", lat: 31.2001, lon: 29.9187 },
    PrayerCity { name_zh: "吉萨", lat: 30.0131, lon: 31.2089 },
    PrayerCity { name_zh: "阿斯尤特", lat: 27.1809, lon: 31.1837 },
    PrayerCity { name_zh: "麦加", lat: 21.4225, lon: 39.8262 },
    PrayerCity { name_zh: "麦地那", lat: 24.5247, lon: 39.5692 },
    PrayerCity { name_zh: "利雅得", lat: 24.7136, lon: 46.6753 },
    PrayerCity { name_zh: "吉达", lat: 21.4858, lon: 39.1925 },
    PrayerCity { name_zh: "迪拜", lat: 25.2048, lon: 55.2708 },
    PrayerCity { name_zh: "阿布扎比", lat: 24.4539, lon: 54.3773 },
    PrayerCity { name_zh: "多哈", lat: 25.2854, lon: 51.5310 },
    PrayerCity { name_zh: "科威特城", lat: 29.3759, lon: 47.9774 },
    PrayerCity { name_zh: "麦纳麦", lat: 26.2285, lon: 50.5860 },
    PrayerCity { name_zh: "马斯喀特", lat: 23.5880, lon: 58.3829 },
    PrayerCity { name_zh: "安曼", lat: 31.9454, lon: 35.9284 },
    PrayerCity { name_zh: "大马士革", lat: 33.5138, lon: 36.2765 },
    PrayerCity { name_zh: "贝鲁特", lat: 33.8938, lon: 35.5018 },
    PrayerCity { name_zh: "巴格达", lat: 33.3152, lon: 44.3661 },
    PrayerCity { name_zh: "萨那", lat: 15.3694, lon: 44.1910 },
    PrayerCity { name_zh: "喀土穆", lat: 15.5007, lon: 32.5599 },
    PrayerCity { name_zh: "的黎波里", lat: 32.8872, lon: 13.1913 },
    PrayerCity { name_zh: "突尼斯", lat: 36.8065, lon: 10.1815 },
    PrayerCity { name_zh: "阿尔及尔", lat: 36.7538, lon: 3.0588 },
    PrayerCity { name_zh: "卡萨布兰卡", lat: 33.5731, lon: -7.5898 },
    PrayerCity { name_zh: "拉巴特", lat: 34.0209, lon: -6.8416 },
    PrayerCity { name_zh: "伊斯坦布尔", lat: 41.0082, lon: 28.9784 },
    PrayerCity { name_zh: "卡拉奇", lat: 24.8607, lon: 67.0011 },
    PrayerCity { name_zh: "拉合尔", lat: 31.5204, lon: 74.3587 },
    PrayerCity { name_zh: "伊斯兰堡", lat: 33.6844, lon: 73.0479 },
    PrayerCity { name_zh: "德里", lat: 28.6139, lon: 77.2090 },
    PrayerCity { name_zh: "孟买", lat: 19.0760, lon: 72.8777 },
    PrayerCity { name_zh: "达卡", lat: 23.8103, lon: 90.4125 },
    PrayerCity { name_zh: "雅加达", lat: -6.2088, lon: 106.8456 },
    PrayerCity { name_zh: "吉隆坡", lat: 3.1390, lon: 101.6869 },
    PrayerCity { name_zh: "伦敦", lat: 51.5074, lon: -0.1278 },
    PrayerCity { name_zh: "巴黎", lat: 48.8566, lon: 2.3522 },
    PrayerCity { name_zh: "柏林", lat: 52.5200, lon: 13.4050 },
    PrayerCity { name_zh: "纽约", lat: 40.7128, lon: -74.0060 },
    PrayerCity { name_zh: "多伦多", lat: 43.6532, lon: -79.3832 },
    PrayerCity { name_zh: "悉尼", lat: -33.8688, lon: 151.2093 },
];

/// The city names, in the same order as [`CITIES`].
pub const CITY_NAMES: &[&str] = &[
    "开罗",
    "亚历山大",
    "吉萨",
    "阿斯尤特",
    "麦加",
    "麦地那",
    "利雅得",
    "吉达",
    "迪拜",
    "阿布扎比",
    "多哈",
    "科威特城",
    "麦纳麦",
    "马斯喀特",
    "安曼",
    "大马士革",
    "贝鲁特",
    "巴格达",
    "萨那",
    "喀土穆",
    "的黎波里",
    "突尼斯",
    "阿尔及尔",
    "卡萨布兰卡",
    "拉巴特",
    "伊斯坦布尔",
    "卡拉奇",
    "拉合尔",
    "伊斯兰堡",
    "德里",
    "孟买",
    "达卡",
    "雅加达",
    "吉隆坡",
    "伦敦",
    "巴黎",
    "柏林",
    "纽约",
    "多伦多",
    "悉尼",
];

pub fn city_index_by_name(name: &str) -> Option<usize> {
    CITIES.iter().position(|c| c.name_zh == name)
}

fn julian_day(y: i32, m: u32, d: u32) -> f64 {
    let (mut y, mut m) = (y as f64, m as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + d as f64 + b - 1524.5
}

/// The sun's declination (degrees) and the equation of time (hours).
fn sun_position(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = (357.529 + 0.98560028 * d).rem_euclid(360.0);
    let q = (280.459 + 0.98564736 * d).rem_euclid(360.0);
    let l = (q + 1.915 * g.to_radians().sin() + 0.020 * (2.0 * g.to_radians()).sin())
        .rem_euclid(360.0);
    let e = 23.439 - 0.00000036 * d;
    let ra = (l.to_radians().sin() * e.to_radians().cos())
        .atan2(l.to_radians().cos())
        .to_degrees()
        / 15.0;
    let ra = ra.rem_euclid(24.0);
    let eqt = q / 15.0 - ra;
    let decl = (e.to_radians().sin() * l.to_radians().sin()).asin().to_degrees();
    (decl, eqt)
}

/// Hours from noon to the sun reaching `angle_rad` below the horizon.
fn hour_angle(angle_rad: f64, decl_deg: f64, lat_deg: f64) -> Option<f64> {
    let d = decl_deg.to_radians();
    let l = lat_deg.to_radians();
    let denom = l.cos() * d.cos();
    if denom.abs() < 1e-9 {
        return None;
    }
    let x = (-angle_rad.sin() - l.sin() * d.sin()) / denom;
    if !x.is_finite() || x.abs() > 1.0 {
        return None;
    }
    Some(x.acos().to_degrees() / 15.0)
}

/// The day's times as minutes after local midnight:
/// [fajr, sunrise, dhuhr, asr, maghrib, isha].
pub fn compute(
    date: (i32, u32, u32),
    lat: f64,
    lon: f64,
    tz_hours: f64,
    method: PrayerMethod,
    hanafi: bool,
) -> Option<[f64; PRAYER_ROWS]> {
    let (y, m, d) = date;
    let jd = julian_day(y, m, d) - lon / 360.0;
    let (decl, eqt) = sun_position(jd);
    let dhuhr = 12.0 + tz_hours - lon / 15.0 - eqt;
    let (fajr_angle, isha_angle) = method.angles();

    let sunrise = hour_angle(0.833_f64.to_radians(), decl, lat)?;
    let sunrise_t = dhuhr - sunrise;
    let maghrib_t = dhuhr + sunrise;

    let asr_factor = if hanafi { 2.0 } else { 1.0 };
    let asr_angle = -(1.0 / (asr_factor + (lat - decl).abs().to_radians().tan())).atan();
    let asr_t = dhuhr + hour_angle(asr_angle, decl, lat)?;

    // High latitudes: the sun may never reach the Fajr/Isha angle. Fall back
    // to the usual portion-of-the-night rule.
    let night = 24.0 - (maghrib_t - sunrise_t);
    let fajr_t = match hour_angle(fajr_angle.to_radians(), decl, lat) {
        Some(h) => dhuhr - h,
        None => sunrise_t - night * (fajr_angle / 60.0),
    };
    let isha_t = match method.isha_minutes_after_maghrib() {
        Some(mins) => maghrib_t + mins / 60.0,
        None => match hour_angle(isha_angle.to_radians(), decl, lat) {
            Some(h) => dhuhr + h,
            None => maghrib_t + night * (isha_angle / 60.0),
        },
    };

    Some([
        fajr_t * 60.0,
        sunrise_t * 60.0,
        dhuhr * 60.0,
        asr_t * 60.0,
        maghrib_t * 60.0,
        isha_t * 60.0,
    ])
}

pub fn local_utc_offset_minutes() -> i32 {
    unsafe {
        let local = GetLocalTime();
        let utc = GetSystemTime();
        let lm = days_from_civil(local.wYear as i32, local.wMonth as u32, local.wDay as u32) * 1440
            + local.wHour as i64 * 60
            + local.wMinute as i64;
        let um = days_from_civil(utc.wYear as i32, utc.wMonth as u32, utc.wDay as u32) * 1440
            + utc.wHour as i64 * 60
            + utc.wMinute as i64;
        (lm - um) as i32
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// One reminder that is due now.
#[derive(Debug, Clone, Copy)]
pub struct PrayerAlert {
    pub row: usize,
    /// true = the prayer's time has come; false = the early reminder.
    pub at_time: bool,
    pub minutes_before: u32,
}

/// Remembers the last reminder shown, so each prayer fires once.
#[derive(Debug, Default)]
pub struct PrayerAlerts {
    fired: String,
}

impl PrayerAlerts {
    /// The reminder due right now, if any.
    pub fn poll(
        &mut self,
        lat: f64,
        lon: f64,
        method: PrayerMethod,
        hanafi: bool,
        reminders: &[u32],
    ) -> Option<PrayerAlert> {
        let (y, mo, d, now) = unsafe {
            let st = GetLocalTime();
            (
                st.wYear as i32,
                st.wMonth as u32,
                st.wDay as u32,
                st.wHour as f32 * 60.0 + st.wMinute as f32,
            )
        };
        let tz = local_utc_offset_minutes() as f64 / 60.0;
        let times = compute((y, mo, d), lat, lon, tz, method, hanafi)?;
        let mut seen: Vec<u32> = Vec::new();
        for row in [0usize, 2, 3, 4, 5] {
            let t = times[row] as f32;
            if now >= t && now - t < 1.0 {
                let key = format!("{y}-{mo}-{d}-{row}-now");
                if self.fired != key {
                    self.fired = key;
                    return Some(PrayerAlert {
                        row,
                        at_time: true,
                        minutes_before: 0,
                    });
                }
            }
            for &mins in reminders {
                if mins == 0 || seen.contains(&mins) {
                    continue;
                }
                seen.push(mins);
                let b = t - mins as f32;
                if now >= b && now - b < 1.0 {
                    let key = format!("{y}-{mo}-{d}-{row}-pre{mins}");
                    if self.fired != key {
                        self.fired = key;
                        return Some(PrayerAlert {
                            row,
                            at_time: false,
                            minutes_before: mins,
                        });
                    }
                }
            }
        }
        None
    }
}

/// The widget's view of today.
#[derive(Debug, Clone, Default)]
pub struct PrayerSnapshot {
    pub valid: bool,
    pub city: String,
    /// Unix seconds when this snapshot was taken, so the countdown can keep
    /// ticking between two minute ticks instead of standing still.
    pub captured_unix: u64,
    /// Minutes after midnight for the six rows.
    pub times: [f32; PRAYER_ROWS],
    /// Row of the next prayer (never sunrise).
    pub next_row: usize,
    /// Seconds until that prayer.
    pub seconds_to_next: u32,
    /// Row of the prayer whose time it is now (for the background).
    pub current_row: usize,
    pub now_minutes: f32,
    /// "05:12" for each row.
    pub labels: [String; PRAYER_ROWS],
    /// The next prayer's name, for the compact widget.
    pub compact_name: String,
    pub compact_time: String,
}

pub fn format_hhmm(minutes: f64, use_24h: bool) -> String {
    let total = minutes.rem_euclid(24.0 * 60.0).round() as i64;
    let h = (total / 60) as u32;
    let m = (total % 60) as u32;
    crate::config::fmt_clock(use_24h, h, m)
}

/// Fills a snapshot for the local date and time right now.
pub fn snapshot_now(
    city: &str,
    lat: f64,
    lon: f64,
    method: PrayerMethod,
    hanafi: bool,
    names_english: bool,
    use_24h: bool,
) -> PrayerSnapshot {
    let (y, mo, d, now_min) = unsafe {
        let st = GetLocalTime();
        (
            st.wYear as i32,
            st.wMonth as u32,
            st.wDay as u32,
            st.wHour as f32 * 60.0 + st.wMinute as f32 + st.wSecond as f32 / 60.0,
        )
    };
    let tz = local_utc_offset_minutes() as f64 / 60.0;
    let Some(times) = compute((y, mo, d), lat, lon, tz, method, hanafi) else {
        return PrayerSnapshot::default();
    };
    let mut snap = PrayerSnapshot {
        valid: true,
        city: city.to_string(),
        captured_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        times: [
            times[0] as f32,
            times[1] as f32,
            times[2] as f32,
            times[3] as f32,
            times[4] as f32,
            times[5] as f32,
        ],
        now_minutes: now_min,
        ..Default::default()
    };
    for row in 0..PRAYER_ROWS {
        snap.labels[row] = format_hhmm(snap.times[row] as f64, use_24h);
    }
    // Next prayer: the first of the five prayers after now (sunrise is not one).
    let mut next_row = None;
    for row in [0usize, 2, 3, 4, 5] {
        if snap.times[row] > now_min {
            next_row = Some(row);
            break;
        }
    }
    let (row, target) = match next_row {
        Some(row) => (row, snap.times[row]),
        // After Isha: tomorrow's Fajr.
        None => {
            let tomorrow = days_from_civil(y, mo, d) + 1;
            let (ty, tm, td) = civil_from_days(tomorrow);
            let next = compute((ty, tm, td), lat, lon, tz, method, hanafi)
                .map(|t| t[0] as f32)
                .unwrap_or(0.0);
            (0, next + 24.0 * 60.0)
        }
    };
    snap.next_row = row;
    snap.seconds_to_next = ((target - now_min).max(0.0) * 60.0).round() as u32;
    snap.compact_name = row_name(row, names_english).to_string();
    snap.compact_time = snap.labels[row].clone();
    // Current prayer window: the last of the five whose time has come.
    let mut current = 5usize;
    for row in [0usize, 2, 3, 4, 5] {
        if snap.times[row] <= now_min {
            current = row;
        }
    }
    snap.current_row = current;
    snap
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cairo_times_look_right() {
        // Cairo, 1 January 2026, Egypt method, UTC+2.
        let t = compute((2026, 1, 1), 30.0444, 31.2357, 2.0, PrayerMethod::Egypt, false).unwrap();
        let h = |m: f64| m / 60.0;
        assert!((h(t[0]) - 5.3).abs() < 0.5, "fajr {}", h(t[0]));
        assert!((h(t[1]) - 6.8).abs() < 0.4, "sunrise {}", h(t[1]));
        assert!((h(t[2]) - 12.0).abs() < 0.3, "dhuhr {}", h(t[2]));
        assert!((h(t[3]) - 14.5).abs() < 0.6, "asr {}", h(t[3]));
        assert!((h(t[4]) - 17.05).abs() < 0.4, "maghrib {}", h(t[4]));
        assert!((h(t[5]) - 18.4).abs() < 0.6, "isha {}", h(t[5]));
    }

    #[test]
    fn makkah_isha_is_ninety_minutes_after_maghrib() {
        let t = compute((2026, 6, 1), 21.4225, 39.8262, 3.0, PrayerMethod::Makkah, false).unwrap();
        assert!(((t[5] - t[4]) - 90.0).abs() < 0.01);
    }

    #[test]
    fn hanafi_asr_is_later() {
        let std = compute((2026, 3, 1), 30.0, 31.0, 2.0, PrayerMethod::Egypt, false).unwrap();
        let hanafi = compute((2026, 3, 1), 30.0, 31.0, 2.0, PrayerMethod::Egypt, true).unwrap();
        assert!(hanafi[3] > std[3] + 20.0);
    }

    #[test]
    fn round_trip_civil_days() {
        for (y, m, d) in [(2026, 1, 1), (2024, 2, 29), (2026, 12, 31)] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d));
        }
    }

    #[test]
    fn city_names_line_up_with_cities() {
        assert_eq!(CITY_NAMES.len(), CITIES.len());
        for (i, c) in CITIES.iter().enumerate() {
            assert_eq!(CITY_NAMES[i], c.name_zh);
        }
    }

    #[test]
    fn names_switch_language() {
        assert_eq!(row_name(0, false), "الفجر");
        assert_eq!(row_name(0, true), "Fajr");
        assert_eq!(row_name(4, false), "المغرب");
    }
}
