//! the value axis, the labels of the time axis, and the path of a line

/// the most steps a value axis is cut into
const MOST: f64 = 5.0;

/// A value axis from nought: `steps` steps of `step`.
#[derive(Debug, PartialEq)]
pub struct Scale {
    pub step: f64,
    pub steps: usize,
}

impl Scale {
    /// The smallest step of 1, 2 or 5 (and a power of ten) that comes to `peak` in `MOST` steps. `least` is the
    /// smallest step that has a meaning: 1 for what is counted.
    pub fn over(peak: f64, least: f64) -> Scale {
        let peak = peak.max(least);
        let power = 10f64.powf((peak / MOST).log10().floor());
        let step = [1.0, 2.0, 5.0, 10.0].map(|m| m * power).into_iter().find(|s| s * MOST >= peak * (1.0 - 1e-9)).unwrap_or(peak).max(least);
        // (a hair less, or 0.3 in steps of 0.1 would take four)
        Scale { step, steps: ((peak / step - 1e-9).ceil() as usize).max(1) }
    }
    pub fn top(&self) -> f64 {
        self.step * self.steps as f64
    }
    pub fn ticks(&self) -> Vec<f64> {
        (0..=self.steps).map(|i| self.step * i as f64).collect()
    }
    /// how high a value stands, in percent of the plot
    pub fn height(&self, v: f64) -> f64 {
        100.0 * v / self.top()
    }
}

/// How many labels may stand along the time axis: as many as have room, in one of these numbers. The server cannot
/// know how wide the plot is, so each label carries the class `fit-<number>`, and the style sheet shows it where so
/// many have room.
pub const FITS: [usize; 7] = [1, 2, 3, 4, 6, 8, 12];

/// For each of `n` columns the number of labels there are when its own is shown; none for a column that never has one.
/// The columns are taken by halves from `anchor` on (every 16th, 8th, 4th …), so what is shown is evenly spread at any
/// width, and a wider plot adds labels between those that a narrow one has.
pub fn fits(n: usize, anchor: usize) -> Vec<Option<usize>> {
    let one = |i: usize| {
        let away = i.abs_diff(anchor);
        let every = if away == 0 { n } else { 1 << away.trailing_zeros() };
        FITS.into_iter().find(|f| f * every >= n)
    };
    (0..n).map(one).collect()
}

/// A line through the middle of each column, on a canvas one wide for each column and 100 high. Where a value is
/// missing the pen is lifted: nothing is drawn across a gap.
pub fn path(values: &[Option<f64>], scale: &Scale) -> String {
    let (mut d, mut pen) = (String::new(), 'M');
    for (i, value) in values.iter().enumerate() {
        pen = match value {
            Some(v) => {
                d.push_str(&format!("{pen}{i}.5 {:.2}", 100.0 - scale.height(*v)));
                'L'
            }
            None => 'M',
        };
    }
    d
}

/// The values that get a dot: the newest, and each that stands between two gaps, where a line has no length.
pub fn dots(values: &[Option<f64>]) -> Vec<(usize, f64)> {
    let newest = values.iter().rposition(Option::is_some);
    let there = |i: Option<usize>| i.and_then(|i| values.get(i)).is_some_and(Option::is_some);
    let dot = |i: usize| Some(i) == newest || !there(i.checked_sub(1)) && !there(Some(i + 1));
    values.iter().enumerate().filter(|(i, _)| dot(*i)).filter_map(|(i, v)| Some((i, (*v)?))).collect()
}
