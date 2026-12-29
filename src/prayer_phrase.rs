//! What Xiaoyu says when a prayer reminder comes: a pile of short lines in
//! Egyptian Arabic, and the same in English in her own voice. The line picks
//! itself from the prayer, whether the time has come or is still minutes
//! away, and how many minutes are left.

use crate::prayer::{row_name, PRAYER_ROWS};
use crate::xiaoyu::expression::Expression;

/// A line for Xiaoyu to say, with the face that goes with it.
pub struct ReminderLine {
    pub text: String,
    pub expr: Expression,
}

/// Lines for the moment the prayer time arrives, one pool per prayer:
/// Fajr, Dhuhr, Asr, Maghrib, Isha.
const AT_TIME_AR: [&[&str]; 5] = [
    &[
        "الفجر دخل يا نجم! قوم اغتسل وابدأ يومك بخير",
        "صحيت؟ الفجر أذّن! يلا قوم اتوضى بسرعة",
        "الفجر نور! قوم صلّي وادعيلي معاك",
        "صباح الخير! الفجر دخل، متفوتهوش",
        "قوم يا نجم، الفجر أذّن وأنت لسه نايم!",
        "الفجر جه! يومك هيبقى أحلى بصلاتين",
    ],
    &[
        "الظهر أذّن! خد بريك واتوضى",
        "وقت الظهر! سيب اللي في إيدك وصلّي",
        "الظهر دخل يا باشا، قوم صلّي وارتاح شوية",
        "الظهر وقت الصلاة! متأجلهاش",
        "الظهر أذّن، قوم اغتسل وارجع أنشط من الأول",
        "يا نجم، الظهر دخل! خد نفسك وصلّي",
    ],
    &[
        "العصر أذّن! قوم صلّي قبل ما يفوتك الوقت",
        "وقت العصر! خد نفسك وصلّي",
        "العصر دخل! يلا بينا نصلي",
        "العصر جه يا نجم، متخليهوش يفوتك",
        "قوم صلّي العصر وارتاح شوية بعدها",
        "العصر أذّن! خطوة صغيرة وتبقى خلصت",
    ],
    &[
        "المغرب أذّن! وقت الغروب ده أحلى وقت للصلاة",
        "المغرب دخل! قوم صلّي وبعدها العشا",
        "وقت المغرب! نوّر بيتك بالصلاة",
        "المغرب أذّن يا نجم، قوم صلّي",
        "يا حلاوة المغرب! قوم صلّي قبل العشا",
        "المغرب جه! قوم صلّي وادعي للي تحبهم",
    ],
    &[
        "العشاء أذّن! قوم صلّي وارتاح",
        "وقت العشاء! ختام يومك بالصلاة",
        "العشاء دخل، يلا نصلي ونروح ننام",
        "العشاء أذّن! قوم صلّي وبعدها نوم هادي",
        "يا نجم، العشاء دخل! اقفل يومك بصلاة",
        "العشاء جه! صلّي وشكر ربنا على اليوم",
    ],
];

const AT_TIME_EN: [&[&str]; 5] = [
    &[
        "Fajr is here! Up you get, sleepyhead",
        "The dawn call is out — rise and shine!",
        "Fajr time! Come on, up and off to pray",
        "Morning! Fajr came in, don't miss it",
        "Hey sleepyhead, Fajr is calling you!",
        "Fajr's here! Start the day the good way",
    ],
    &[
        "Dhuhr is called! Take a pause and pray",
        "Noon break — go pray, I'll wait right here",
        "Dhuhr time! Step away for a bit",
        "Hey, it's Dhuhr. Stretch, then pray",
        "Dhuhr's here! A quick wash and off you go",
        "Noon already? Dhuhr is in, go pray!",
    ],
    &[
        "Asr is here! Go pray before it slips",
        "Afternoon prayer — off you go",
        "Asr is called! Quick break for prayer",
        "Time for Asr, don't leave it late",
        "Asr's in! One prayer and you're set",
        "Hey, Asr just came in. Go on, I'm waiting",
    ],
    &[
        "Maghrib is here! The sunset prayer",
        "Maghrib time — pray before Isha",
        "It's Maghrib! Light up your evening",
        "Maghrib is called, go pray",
        "Sunset already? Maghrib's in!",
        "Maghrib time! Go pray, then tell me how it went",
    ],
    &[
        "Isha is here! Wind down with a prayer",
        "Isha time — finish the day well",
        "It's Isha. Go pray, then rest",
        "Isha is called! Sleep early after, okay?",
        "Last prayer of the day — Isha is in",
        "Isha's here! Pray, then have a calm night",
    ],
];

/// Lines for the early reminder, in three buckets by how much time is left:
/// plenty (25 min or more), soon (10..24), and any second now (under 10).
/// `{p}` is the prayer's name and `{n}` the minutes left.
const BEFORE_AR: [&[&str]; 3] = [
    &[
        "فاضل {n} دقيقة على {p}، جهّز نفسك بهدوء",
        "عندك {n} دقيقة قبل {p}، قوم اتوضى",
        "قبل {p} بـ {n} دقيقة، استعد يا نجم",
        "استعد! {p} بعد {n} دقيقة",
    ],
    &[
        "فاضل {n} دقيقة على {p}، قوم اتوضى",
        "قربنا! {p} بعد {n} دقيقة",
        "{n} دقيقة بس وتأذّن {p}، جهّز نفسك",
        "خد نفسك، {p} بعد {n} دقيقة",
    ],
    &[
        "فاضل {n} دقيقة بس على {p}! يلا بسرعة",
        "الوقت قرب! {p} بعد {n} دقيقة",
        "{n} دقيقة وتأذّن {p}، متتأخرش",
        "قربت خالص! {p} بعد {n} دقيقة",
    ],
];

const BEFORE_EN: [&[&str]; 3] = [
    &[
        "{n} minutes to {p} — ease into it",
        "{p} in {n} minutes, get ready",
        "You've got {n} minutes before {p}",
        "{p} is {n} minutes away, no rush yet",
    ],
    &[
        "{n} minutes to {p} — go wash up",
        "Almost there! {p} in {n} minutes",
        "Just {n} minutes till {p}",
        "Heads up: {p} in {n} minutes",
    ],
    &[
        "Only {n} minutes left before {p}!",
        "So close — {p} in {n} minutes",
        "{n} minutes and {p} is called!",
        "Hurry, {p} is {n} minutes away!",
    ],
];

/// Lines for when the music was playing and the reminder turns it off:
/// `{p}` is the prayer's name.
const MUSIC_OFF_AR: [&str; 4] = [
    "الأغنية قفلت، {p} قرّب! يلا نصلي",
    "وقّفتلك الأغنية عشان {p}، قوم صلّي",
    "سيب الأغنية دلوقتي، فاضل دقيقة على {p}",
    "قفلت الأغاني، {p} أذّن! يلا بينا نصلي",
];

const MUSIC_OFF_EN: [&str; 4] = [
    "Music's off — {p} is here, go pray!",
    "I paused the song, {p} is a minute away",
    "Song stopped! {p} is calling you",
    "Music off, time for {p} — go on",
];

/// Xiaoyu's line when she turned the music off for the prayer.
pub fn music_off_line(english: bool, row: usize, salt: u64) -> ReminderLine {
    let pool = if english { &MUSIC_OFF_EN[..] } else { &MUSIC_OFF_AR[..] };
    let text = pool[(salt as usize) % pool.len()].replace("{p}", row_name(row, english));
    let expr = match (salt / 3) % 3 {
        0 => Expression::BigSmile,
        1 => Expression::Sparkle,
        _ => Expression::Playful,
    };
    ReminderLine { text, expr }
}

fn bucket(minutes: u32) -> usize {
    if minutes >= 25 {
        0
    } else if minutes >= 10 {
        1
    } else {
        2
    }
}

/// The index of the five prayers (0..5) for a row of the prayer table.
/// Sunrise (row 1) is not a prayer, so it borrows the one after it.
fn prayer_slot(row: usize) -> usize {
    match row.min(PRAYER_ROWS - 1) {
        0 => 0,             // Fajr
        1 => 1,             // Sunrise → Dhuhr's voice
        2 => 1,             // Dhuhr
        3 => 2,             // Asr
        4 => 3,             // Maghrib
        _ => 4,             // Isha
    }
}

/// Xiaoyu's line for a reminder. `salt` varies the pick, so two reminders in
/// a row do not say the same thing.
pub fn reminder_line(
    english: bool,
    row: usize,
    at_time: bool,
    minutes_before: u32,
    salt: u64,
) -> ReminderLine {
    let slot = prayer_slot(row);
    let pool: &[&str] = if at_time {
        if english {
            AT_TIME_EN[slot]
        } else {
            AT_TIME_AR[slot]
        }
    } else {
        let b = bucket(minutes_before);
        if english {
            BEFORE_EN[b]
        } else {
            BEFORE_AR[b]
        }
    };
    let text = if at_time {
        pool[(salt as usize) % pool.len()].to_string()
    } else {
        let name = row_name(row, english);
        pool[(salt as usize) % pool.len()]
            .replace("{p}", name)
            .replace("{n}", &minutes_before.to_string())
    };
    let expr = if at_time {
        match (salt / 3) % 4 {
            0 => Expression::BigSmile,
            1 => Expression::Sparkle,
            2 => Expression::Happy,
            _ => Expression::Playful,
        }
    } else if minutes_before < 10 {
        Expression::Surprised
    } else {
        match (salt / 3) % 3 {
            0 => Expression::Happy,
            1 => Expression::Curious,
            _ => Expression::Shy,
        }
    };
    ReminderLine { text, expr }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prayer_and_bucket_has_lines_in_both_languages() {
        for english in [false, true] {
            for row in 0..PRAYER_ROWS {
                let at = reminder_line(english, row, true, 0, 0);
                assert!(!at.text.is_empty());
                assert!(!at.text.contains('{'), "{}", at.text);
                for minutes in [1u32, 5, 15, 30] {
                    let before = reminder_line(english, row, false, minutes, 1);
                    assert!(!before.text.contains('{'), "{}", before.text);
                    assert!(before.text.contains(&minutes.to_string()), "{}", before.text);
                }
            }
        }
    }

    #[test]
    fn music_off_lines_name_the_prayer_in_both_languages() {
        for english in [false, true] {
            for salt in 0..8u64 {
                let line = music_off_line(english, 0, salt);
                assert!(!line.text.contains('{'), "{}", line.text);
                assert!(line.text.contains(if english { "Fajr" } else { "الفجر" }), "{}", line.text);
            }
        }
    }

    #[test]
    fn lines_vary_with_the_salt_and_never_repeat_a_placeholder() {
        let a = reminder_line(false, 0, false, 15, 0);
        let b = reminder_line(false, 0, false, 15, 1);
        assert_ne!(a.text, b.text);
        assert!(a.text.contains("الفجر"));
        assert!(reminder_line(true, 0, false, 15, 0).text.contains("Fajr"));
    }
}
