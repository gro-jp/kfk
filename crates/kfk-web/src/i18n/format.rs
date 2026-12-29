//! Locale-specific formats shared by the views and the grid filter.
use super::{lang, msg, number, Lang};
use kfk_util::{ktok, stamp};

/// The grid and its filter share exactly the same local date and time.
pub fn date(ts: f64) -> String {
    stamp(ts, match lang() { Lang::En => "%Y-%m-%d %H:%M", Lang::Ja => "%Y年%-m月%-d日 %H:%M", Lang::Tr => "%d.%m.%Y %H:%M" })
}

/// A day without its time, as `date` writes it.
pub fn day(ts: f64) -> String {
    stamp(ts, match lang() { Lang::En => "%Y-%m-%d", Lang::Ja => "%Y年%-m月%-d日", Lang::Tr => "%d.%m.%Y" })
}

/// A day on the axis of a chart; the year stands in the chart's table.
pub fn day_short(ts: f64) -> String {
    stamp(ts, match lang() { Lang::En => "%b %-d", Lang::Ja => "%-m月%-d日", Lang::Tr => "%d.%m" })
}

/// A value on an axis whose highest one is `top`, in the units of `qty`: one unit for the whole axis, one decimal
/// where it has one (`qty` cuts 1,500 to 1k). Below ten thousand it is written out: 2,000 says more than 2k.
pub fn short(n: f64, top: f64) -> String {
    let units: [(f64, &str); 2] = match lang() {
        Lang::En => [(1e6, "M"), (1e3, "k")],
        Lang::Ja => [(1e8, "億"), (1e4, "万")],
        Lang::Tr => [(1e6, " Mn"), (1e3, " bin")],
    };
    let (size, word) = units.into_iter().find(|(size, _)| top >= size.max(1e4)).unwrap_or((1.0, ""));
    let tenths = (10.0 * n / size).round() as i64;
    match (number(tenths / 10), tenths % 10) {
        (whole, 0) => format!("{whole}{}", if tenths == 0 { "" } else { word }),
        (whole, part) => format!("{whole}{}{part}{word}", if lang() == Lang::Tr { ',' } else { '.' }),
    }
}

pub fn relative(seconds: i64) -> String {
    let (divisor, key) = match seconds {
        86400.. => (86400, "{count}d ago"),
        3600.. => (3600, "{count}h ago"),
        60.. => (60, "{count}m ago"),
        _ => (1, "{count}s ago"),
    };
    msg(key, &[("count", &number(seconds.max(0) / divisor))])
}

pub fn dur(secs: f64) -> String {
    let s = secs.max(0.0) as i64;
    if s >= 3600 {
        msg("{hours}h {minutes}m", &[("hours", &number(s / 3600)), ("minutes", &format!("{:02}", s / 60 % 60))])
    } else {
        msg("{minutes}m {seconds}s", &[("minutes", &number(s / 60)), ("seconds", &format!("{:02}", s % 60))])
    }
}

/// A compact token amount, in the units readers use for large numbers.
pub fn qty(n: i64) -> String {
    match lang() {
        Lang::En => ktok(n),
        Lang::Ja if n >= 100_000_000 => format!("{:.1}億", n as f64 / 1e8),
        Lang::Ja if n >= 10_000 => format!("{:.1}万", n as f64 / 1e4),
        Lang::Tr if n >= 1_000_000 => format!("{:.1} Mn", n as f64 / 1e6).replace('.', ","),
        Lang::Tr if n >= 1_000 => format!("{} bin", number(n / 1000)),
        _ => number(n),
    }
}
