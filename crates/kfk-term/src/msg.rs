//! what the browser sends besides keystrokes: the size of its terminal

pub const DEFAULT: (u16, u16) = (120, 32);

/// The fewest columns and rows a terminal has. A node has one screen, at the size of whoever was active on it last,
/// and keeps that size when they leave: a terminal in a small window would make the node itself small. diwan reads
/// that screen for what Claude Code waits for, and finds a phrase only where it stands whole on one line. In the
/// screens that were measured, the longest line that holds one has 75 columns.
pub const LEAST: (u16, u16) = (80, 24);

/// columns and rows a terminal can sensibly have
pub fn size(cols: Option<u64>, rows: Option<u64>) -> (u16, u16) {
    let within = |n: Option<u64>, least: u16, most: u64, or: u16| n.map_or(or, |n| n.clamp(least.into(), most) as u16);
    (within(cols, LEAST.0, 500, DEFAULT.0), within(rows, LEAST.1, 300, DEFAULT.1))
}

/// a text frame `{"cols":120,"rows":32}`; anything else is not a resize
pub fn resize(text: &str) -> Option<(u16, u16)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(size(Some(v.get("cols")?.as_u64()?), Some(v.get("rows")?.as_u64()?)))
}
