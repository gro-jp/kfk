//! what a chart is made of, and the arithmetic of drawing one: the time along it, the steps of its value axis, which
//! columns carry a label, a line with gaps. Nothing here reads the store or writes HTML.
mod scale;
mod time;
pub use scale::*;
pub use time::*;

use crate::i18n::format::short;
use crate::i18n::{number, percent};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// columns whose series add up
    Stacked,
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    /// what is counted: tokens, tasks, attempts
    Whole,
    /// an average, to one decimal
    Tenth,
    /// a share of something that has an end: its axis goes to 100, however little is used
    Percent,
}

impl Unit {
    /// a value in the table, and so beside the pointer; `–` where there is none to have, which is not nought
    pub fn exact(self, v: Option<f64>) -> String {
        match (self, v) {
            (_, None) => "–".into(),
            (Unit::Whole, Some(v)) => number(v.round() as i64),
            (Unit::Tenth, Some(v)) => short(v, 0.0),
            (Unit::Percent, Some(v)) => percent(v, 0),
        }
    }
    /// a step of the value axis
    pub fn tick(self, v: f64, top: f64) -> String {
        if self == Unit::Percent { percent(v, 0) } else { short(v, top) }
    }
    pub fn scale(self, peak: f64) -> Scale {
        match self {
            Unit::Whole => Scale::over(peak, 1.0),
            Unit::Tenth => Scale::over(peak, 0.1),
            Unit::Percent => Scale::over(100.0, 1.0),
        }
    }
}

/// One series. `key` is the class `c-<key>` that gives it its colour (analytics.css): one colour has one meaning on
/// every chart. `name` is a key of the catalogs.
pub struct Series {
    pub key: &'static str,
    pub name: &'static str,
    /// what it comes to in the whole period, for the legend
    pub whole: String,
    pub values: Vec<Option<f64>>,
}

pub struct Chart {
    pub key: &'static str,
    /// a key of the catalogs
    pub title: &'static str,
    /// what a reader has to know of it, in sentences, in the page's language
    pub says: Vec<String>,
    pub form: Form,
    pub unit: Unit,
    /// at least one, each with a value (or none) for every column
    pub series: Vec<Series>,
    /// a line across the plot, for the most agents there may be now
    pub limit: Option<f64>,
    /// one more column of the table, which is not drawn: its name and its numbers
    pub beside: Option<(&'static str, Vec<i64>)>,
    /// what is said in its place when there is nothing to draw (a key of the catalogs)
    pub empty: &'static str,
}

impl Chart {
    /// what the series come to in one column
    pub fn total(&self, i: usize) -> f64 {
        self.series.iter().filter_map(|s| s.values[i]).sum()
    }
    /// There is nothing to draw: nothing was counted. Of a share, nought is as good a reading as any other: there it
    /// takes that nothing is known.
    pub fn bare(&self) -> bool {
        if self.unit == Unit::Percent { self.series.iter().all(|s| s.values.iter().all(Option::is_none)) } else { self.peak() <= 0.0 }
    }
    /// the highest that a column or a line reaches
    pub fn peak(&self) -> f64 {
        let highest = |i: usize| self.series.iter().filter_map(|s| s.values[i]).fold(0.0, f64::max);
        let reach = |i: usize| if self.form == Form::Stacked { self.total(i) } else { highest(i) };
        (0..self.series[0].values.len()).map(reach).fold(0.0, f64::max)
    }
}
