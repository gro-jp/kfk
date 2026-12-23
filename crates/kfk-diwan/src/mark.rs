//! The mark a usage-limit notice leaves on the account a node leaves: full for the notice's model family (for every
//! family, the general notice) until the notice's reset. Without it the next seat or agent of that family could be
//! put on the same account at once.
use crate::Notice;
use kfk_usage::{fam, notice_key, Win, Wins, FAMILIES};

/// When the reset cannot be read safely: an hour keeps the account out of the next choices without holding it long
/// on a wrong guess; a window Claude reports later says more.
pub const FALLBACK_S: i64 = 3600;
/// A weekly window resets within 7 days; one day more of margin, and no misread date holds an account longer.
pub const CAP_S: i64 = 8 * 86400;

/// the window(s) to record for notice `n` seen on a seat running `seat_model`, at `now` (unix seconds), on a machine
/// `offset` seconds east of UTC
pub fn notice_mark(n: &Notice, seat_model: &str, now: f64, offset: i64) -> Wins {
    let family = n.model.as_ref().map(|m| {
        let m = m.to_lowercase();
        if FAMILIES.contains(&fam(&m)) { fam(&m).to_string() } else { fam(seat_model).to_string() }
    });
    let t = now as i64;
    let reset = n.resets.as_deref().and_then(|r| reset_at(r, t, offset)).unwrap_or(t + FALLBACK_S).min(t + CAP_S);
    let w = Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(reset as f64) };
    [(notice_key(family.as_deref()), w)].into_iter().collect()
}

/// A reset in Claude Code's words ("Dec 9 at 6pm (Asia/Tokyo)", "6pm (Asia/Tokyo)", "3:30pm", "18:00") as unix
/// seconds. Claude Code shows it in its own local zone, which is this machine's: the zone named in parentheses is
/// not looked up, `offset` places it. A time already past today is tomorrow; a date before today is next year; a
/// time already past on today's date is no reset at all. None when it cannot be read safely.
pub fn reset_at(text: &str, now: i64, offset: i64) -> Option<i64> {
    let low = text.to_ascii_lowercase();
    let bare = low.split_once('(').map_or(low.as_str(), |p| p.0).replace(',', " ").replace(" am", "am").replace(" pm", "pm");
    let words: Vec<&str> = bare.split_whitespace().filter(|w| *w != "at").collect();
    let today = (now + offset).div_euclid(86400);
    let (date, time) = match words.as_slice() {
        [t] => (None, *t),
        [mon, day, t] => (Some((month(mon)?, day.parse::<u32>().ok()?)), *t),
        _ => return None,
    };
    let tod = clock(time)?;
    let Some((mon, day)) = date else {
        let at = today * 86400 + tod - offset;
        return Some(if at <= now { at + 86400 } else { at });
    };
    let (y, m, d) = civil(today);
    let at = days(if (mon, day) < (m, d) { y + 1 } else { y }, mon, day)? * 86400 + tod - offset;
    (at > now).then_some(at)
}

fn month(w: &str) -> Option<u32> {
    let names = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    names.iter().position(|m| w.starts_with(m)).map(|i| i as u32 + 1)
}

/// seconds after midnight of "6pm", "6:30pm", "12am" or a 24-hour "18:00"
fn clock(t: &str) -> Option<i64> {
    let (num, half) = match (t.strip_suffix("am"), t.strip_suffix("pm")) {
        (Some(n), _) => (n, Some(0)),
        (_, Some(n)) => (n, Some(12)),
        _ => (t, None),
    };
    let (h, m) = num.split_once(':').map_or((num, None), |(h, m)| (h, Some(m)));
    let h = h.parse::<u8>().ok()? as i64;
    let m = match m {
        None => 0,
        Some(m) if m.len() == 2 => m.parse::<u8>().ok()? as i64,
        Some(_) => return None,
    };
    let h = match half {
        Some(p) if (1..=12).contains(&h) => h % 12 + p,
        None if num.contains(':') && h < 24 => h,
        _ => return None,
    };
    (m < 60).then_some(h * 3600 + m * 60)
}

/// days since 1970-01-01 of a date; None for a day the month does not have
fn days(y: i64, m: u32, d: u32) -> Option<i64> {
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let len = [31, 28 + leap as u32, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize - 1];
    if d == 0 || d > len {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let (era, mp) = (y.div_euclid(400), (m as i64 + 9) % 12);
    let yoe = y - era * 400;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * mp + 2) / 5 + d as i64 - 1 - 719468)
}

/// the date of a day since 1970-01-01
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + (m <= 2) as i64, m, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
