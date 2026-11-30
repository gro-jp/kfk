//! which tickets of the goals tree are open: the reader's choice, said with every request for the tree
use std::collections::BTreeSet;

/// What is open in the goals tree. What a closed ticket holds is not sent, so a page costs what it shows, not what
/// there is. In an address: `open=G-1,M-2` (these and no others), or `open=*&shut=M-3` (everything but these).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Open {
    all: bool,
    ids: BTreeSet<String>,
}

/// the labels in a comma-separated list; anything that cannot be a label is left out
fn labels(list: Option<&str>) -> BTreeSet<String> {
    let label = |l: &&str| !l.is_empty() && l.len() <= 24 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    list.unwrap_or("").split(',').map(str::trim).filter(label).take(20_000).map(str::to_string).collect()
}

impl Open {
    pub fn read(open: Option<&str>, shut: Option<&str>) -> Open {
        match open {
            Some("*") => Open { all: true, ids: labels(shut) },
            _ => Open { all: false, ids: labels(open) },
        }
    }
    pub fn has(&self, label: &str) -> bool {
        self.all != self.ids.contains(label)
    }
    /// as the query of an address; empty when nothing is open
    pub fn query(&self) -> String {
        let ids = self.ids.iter().map(String::as_str).collect::<Vec<_>>().join(",");
        match (self.all, ids.is_empty()) {
            (true, true) => "open=*".into(),
            (true, false) => format!("open=*&shut={ids}"),
            (false, true) => String::new(),
            (false, false) => format!("open={ids}"),
        }
    }
    /// the same with one more ticket open, as the query of an address
    pub fn with(&self, label: &str) -> String {
        let mut o = self.clone();
        if o.all {
            o.ids.remove(label);
        } else {
            o.ids.insert(label.to_string());
        }
        o.query()
    }
}
