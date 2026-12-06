//! the grid: every ticket and every field, filtered, sorted and cut to a page by the server
use super::{label_key, level, Forest, Item};
use crate::lane::Lane;
use crate::i18n::{number, tr};
use crate::i18n::format::{date, qty};
use std::collections::HashMap;

/// (heading, numeric): the columns, in order; a numeric column is right-aligned
pub const COLUMNS: [(&str, bool); 25] = [("Ticket", false), ("Kind", false), ("Title", false), ("State", false), ("Status", false), ("Paused", false), ("Owner", false), ("In", false), ("Goal", false), ("Milestone", false),
    ("Class", false), ("Model", false), ("Effort", false), ("Tries", true), ("Attempts", true), ("Weighted", true), ("Holds", true), ("Depends on", false), ("Created", false), ("Updated", false),
    ("Spec", false), ("Done when", false), ("Test cases", false), ("Eval criteria", false), ("Check", false)];

/// how many rows the grid shows at first, and how many more each "show more" adds
pub const STEP: usize = 200;

/// what the reader asked of the grid, as the address says it
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    /// words that must all be in a row, in any of its fields
    pub q: String,
    /// one lane's tickets and no others
    pub only: Option<Lane>,
    /// the column to sort by (none: the order the tickets were made in), and whether downwards
    pub sort: Option<usize>,
    pub down: bool,
    /// how many rows to show; `usize::MAX` for all of them
    pub n: usize,
}

/// a value inside the query of an address
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

impl Ask {
    pub fn read(q: &HashMap<String, String>) -> Ask {
        let get = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
        Ask {
            q: get("q").split_whitespace().collect::<Vec<_>>().join(" "),
            only: Lane::named(get("lane")),
            sort: get("sort").parse::<usize>().ok().filter(|c| *c < COLUMNS.len()),
            down: get("dir") == "desc",
            n: if get("n") == "all" { usize::MAX } else { get("n").parse::<usize>().ok().filter(|n| *n > 0).unwrap_or(STEP) },
        }
    }
    /// this view as the query of an address: empty, or `?…`
    pub fn query(&self) -> String {
        let mut v = vec![];
        if !self.q.is_empty() {
            v.push(format!("q={}", enc(&self.q)));
        }
        v.extend(self.only.map(|l| format!("lane={}", l.slug())));
        v.extend(self.sort.map(|c| format!("sort={c}{}", if self.down { "&dir=desc" } else { "" })));
        match self.n {
            STEP => {}
            usize::MAX => v.push("n=all".into()),
            n => v.push(format!("n={n}")),
        }
        if v.is_empty() { String::new() } else { format!("?{}", v.join("&")) }
    }
    /// the same tickets sorted by a column, from the first row again: upwards, or downwards when that is how they
    /// are sorted now
    pub fn by(&self, col: usize) -> Ask {
        Ask { sort: Some(col), down: self.sort == Some(col) && !self.down, n: STEP, ..self.clone() }
    }
    /// the same view with `n` rows
    pub fn show(&self, n: usize) -> Ask {
        Ask { n, ..self.clone() }
    }
}

pub struct GridView<'a> {
    pub ask: Ask,
    /// the rows to show, in order
    pub rows: Vec<&'a Item>,
    /// how many tickets the filter and the lane leave, and how many tickets there are
    pub matching: usize,
    pub total: usize,
    /// every ticket's label by its id, for the tickets a row depends on
    pub labels: HashMap<i64, &'a str>,
}

/// what a row is sorted by: a number, or text
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Num(i64),
    Text(String),
}

fn held(i: &Item) -> &'static str {
    if i.task.paused { "paused" } else if i.held { "held" } else { "" }
}

fn deps(i: &Item, labels: &HashMap<i64, &str>) -> String {
    i.task.dep_ids().iter().map(|d| labels.get(d).copied().unwrap_or_default()).collect::<Vec<_>>().join(" ")
}

/// the value of a row in a column of `COLUMNS`, to sort by: labels the way a person counts, kinds by level, states
/// in the order of the board, text without regard to case
fn key(col: usize, i: &Item, labels: &HashMap<i64, &str>) -> Key {
    let t = &i.task;
    let text = |s: &str| Key::Text(fold(s));
    let label = |l: &Option<String>| Key::Text(l.as_deref().map(label_key).unwrap_or_default());
    match col {
        0 => Key::Text(label_key(&t.label)),
        1 => Key::Num(level(&t.kind) as i64),
        2 => text(&t.title),
        3 => Key::Num(i.lane as i64),
        4 => text(tr(&t.status)),
        5 => text(tr(held(i))),
        6 => text(&t.owner),
        7 => label(&i.parent),
        8 => label(&i.goal),
        9 => label(&i.milestone),
        10 => text(&t.class),
        11 => text(&t.model),
        12 => text(&t.effort),
        13 => Key::Num(t.attempts),
        14 => Key::Num(i.runs),
        15 => Key::Num(i.weighted),
        16 => Key::Num(i.total as i64),
        17 => Key::Text(t.dep_ids().iter().map(|d| label_key(labels.get(d).copied().unwrap_or_default())).collect::<Vec<_>>().join(" ")),
        18 => Key::Num(t.created as i64),
        19 => Key::Num(t.updated as i64),
        20 => text(&t.spec),
        21 => text(&t.dod),
        22 => text(&t.tests),
        23 => text(&t.eval),
        _ => text(&t.chk),
    }
}

/// when a ticket was made or changed, as the grid writes it
pub fn written(ts: f64) -> String {
    if ts > 0.0 { date(ts) } else { String::new() }
}

/// Text as the filter and the sort compare it: in lower case, with the four letters I, İ, ı and i as one, whatever
/// the language of the page. Turkish pairs I with ı and İ with i, English pairs I with i, and ticket titles come in
/// either: so `ci` finds "Fix CI", and `işik` and `IŞIK` find "Işık".
fn fold(value: &str) -> String {
    value.chars().flat_map(|c| match c { 'I' | 'İ' | 'ı' => 'i'.to_lowercase(), c => c.to_lowercase() }).filter(|c| *c != '\u{307}').collect()
}

/// Everything a row says, as the grid shows it, in lower case: what the filter looks in. Every column is in it:
/// the numbers and the dates too, written as the cells write them.
fn words(i: &Item, labels: &HashMap<i64, &str>) -> String {
    let (t, opt) = (&i.task, |l: &Option<String>| l.clone().unwrap_or_default());
    let holds = if i.total > 0 { format!("{}/{}", number(i.done as i64), number(i.total as i64)) } else { String::new() };
    let weighted = if i.weighted > 0 { qty(i.weighted) } else { String::new() };
    fold(&[t.label.as_str(), tr(kfk_store::kind_name(&t.kind)), &t.title, tr(i.lane.label()), tr(&t.status), tr(held(i)), &t.owner, &opt(&i.parent), &opt(&i.goal), &opt(&i.milestone), &t.class, &t.model, &t.effort,
     &number(t.attempts), &number(i.runs), &weighted, &holds, &deps(i, labels), &written(t.created), &written(t.updated), &t.spec, &t.dod, &t.tests, &t.eval, &t.chk]
        .join("\n"))
}

/// The grid as it was asked for: the tickets of the lane, if one was named, that hold every word of the filter;
/// sorted; and of those the first `n`.
pub fn grid<'a>(f: &'a Forest, ask: &Ask) -> GridView<'a> {
    let labels: HashMap<i64, &str> = f.items.iter().map(|i| (i.task.id, i.task.label.as_str())).collect();
    let want: Vec<String> = fold(&ask.q).split_whitespace().map(str::to_string).collect();
    let mut rows: Vec<&Item> = f.items.iter().filter(|i| ask.only.map(|l| i.lane == l).unwrap_or(true)).collect();
    if !want.is_empty() {
        rows.retain(|i| {
            let has = words(i, &labels);
            want.iter().all(|w| has.contains(w.as_str()))
        });
    }
    if let Some(col) = ask.sort {
        rows.sort_by_cached_key(|i| (key(col, i, &labels), label_key(&i.task.label)));
        if ask.down {
            rows.reverse();
        }
    }
    let matching = rows.len();
    rows.truncate(ask.n);
    GridView { ask: ask.clone(), rows, matching, total: f.items.len(), labels }
}
