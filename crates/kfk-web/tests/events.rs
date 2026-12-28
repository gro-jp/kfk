//! What happened is listed on the History page and on a ticket's by the name of its kind. The kinds are words that kfk
//! writes in many places, so the places are read here: one that is new gets its name in the same change.

use kfk_web::i18n::{tr, Lang};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn sources(dir: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    all.flat_map(|p| if p.is_dir() { sources(&p) } else { vec![p] }).filter(|p| p.extension().is_some_and(|e| e == "rs")).collect()
}

/// the second argument of a call, as it is written, from what comes after its opening bracket
fn second(call: &str) -> &str {
    let (mut depth, mut quoted, mut escaped, mut from) = (0, false, false, None);
    for (at, c) in call.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ',' | ')' if depth == 0 => match from {
                Some(from) => return call[from..at].trim(),
                None => from = Some(at + 1),
            },
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    panic!("a call that does not end: {}", &call[..call.len().min(80)])
}

const STATUSES: [&str; 6] = ["todo", "running", "done", "failed", "blocked", "cancelled"];

/// each kind of event that kfk records, with a place that does
fn kinds() -> BTreeMap<String, String> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut kinds = BTreeMap::new();
    for krate in std::fs::read_dir(crates).unwrap().map(|e| e.unwrap().path().join("src")).filter(|src| src.is_dir()) {
        for file in sources(&krate) {
            let text = std::fs::read_to_string(&file).unwrap();
            let place = file.strip_prefix(crates).unwrap().display().to_string();
            let code = text.split("#[cfg(test)]").next().unwrap();
            // (`event` hands its own `kind` on to `record`)
            for kind in [".event(", ".record("].iter().flat_map(|call| code.split(call).skip(1)).map(second).filter(|kind| *kind != "kind") {
                let words: Vec<&str> = match kind.strip_prefix('"').and_then(|k| k.strip_suffix('"')) {
                    Some(word) => vec![word],
                    // (how a task stands is recorded by that word)
                    None if kind.contains("status") => STATUSES.into_iter().chain(kind.split('"').skip(1).step_by(2)).collect(),
                    None => panic!("{place}: this test cannot tell which kind of event {kind} is"),
                };
                words.into_iter().for_each(|w| { kinds.entry(w.to_string()).or_insert(place.clone()); });
            }
        }
    }
    kinds
}

#[test]
fn every_kind_of_event_that_kfk_records_has_a_name_in_each_language() {
    let kinds = kinds();
    for known in ["node-start", "requeued", "late-verdict", "config", "branch"] {
        assert!(kinds.contains_key(known), "{known} is not among {kinds:?}");
    }
    let unnamed: BTreeSet<String> = [Lang::Ja, Lang::Tr].into_iter()
        .flat_map(|lang| lang.with(|| kinds.iter().filter(|(kind, _)| tr(kind) == *kind).map(|(kind, place)| format!("{kind} ({place})")).collect::<Vec<_>>())).collect();
    assert!(unnamed.is_empty(), "no name in crates/kfk-web/src/i18n/tickets.tsv for {unnamed:?}");
}
