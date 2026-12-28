//! the list in lines, as `kfk land` prints it
use crate::list::commits;
use crate::whom::Sent;
use crate::{List, Repo, Row, State};
use kfk_util::ago;
use std::collections::BTreeMap;

impl List {
    pub fn lines(&self, now: f64) -> Vec<String> {
        let mut out: Vec<String> = self.repos.iter().flat_map(|r| r.lines(now)).collect();
        if !self.unrecorded.is_empty() {
            out.push(format!("no branch on record, and work that is not in the main branch: {}", self.unrecorded.len()));
        }
        for u in &self.unrecorded {
            out.push(format!("  {}  {}{}", u.milestone, short(&u.title), if u.owner.is_empty() { String::new() } else { format!(" ({})", u.owner) }));
            out.extend(u.notes.iter().chain([&u.command]).map(|n| format!("             {n}")));
        }
        if !self.unasked.is_empty() {
            out.push("git could not be asked about the work of:".into());
            out.extend(self.unasked.iter().map(|u| format!("  {u}")));
        }
        out.extend(self.nothing.clone());
        if out.is_empty() {
            out.push("no finished work is waiting to land".into());
        }
        if self.older > 0 {
            out.push(format!("not looked at: {} milestone{} without a branch on record, finished before kfk noted where tasks begin (kfk land --all)", self.older, if self.older == 1 { "" } else { "s" }));
        }
        out.push("kfk sends nothing: the push, the pull request and the merge are yours.".into());
        out
    }
}

impl Repo {
    fn lines(&self, now: f64) -> Vec<String> {
        let fetched = self.fetched.map(|at| format!("as fetched {} ago", ago(Some(at), now))).unwrap_or("and when it was fetched is not known".into());
        let main = self.base.as_ref().map(|b| format!(" ({b} {fetched})")).unwrap_or_default();
        let whom = self.login.as_ref().map(|login| Sent::As(login).words()).or_else(|| self.out.clone()).unwrap_or_default();
        // (a reason of some length has a line of its own)
        let (whom, why) = if whom.contains(": ") { (String::new(), Some(whom)) } else { (whom, None) };
        let whom = if whom.is_empty() { whom } else { format!(", {whom}") };
        let mut out = vec![format!("{}{}{main}{whom}", self.top, self.name.as_ref().map(|n| format!(" -> {n}")).unwrap_or_default())];
        out.extend(why.iter().chain(&self.notes).map(|n| format!("             {n}")));
        // (what is in the main branch is only named)
        let mut landed: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for r in &self.rows {
            if r.state == State::InMain {
                landed.entry(r.base.as_deref().unwrap_or("main")).or_default().push(&r.milestone);
            } else {
                out.extend(self.row(r));
            }
        }
        out.extend(landed.iter().map(|(base, all)| format!("  {:<9}  {}", format!("{} {base}", State::InMain.words()), all.join(", "))));
        out
    }
    fn row(&self, r: &Row) -> Vec<String> {
        let n = if r.commits == 0 { String::new() } else { format!(", {}", commits(r.commits)) };
        let to = r.base.as_ref().filter(|b| Some(*b) != self.base.as_ref()).map(|b| format!(" -> {b}")).unwrap_or_default();
        let at = r.commit.get(..7).unwrap_or(&r.commit);
        let mut out = vec![format!("  {:<9}  {}  {} at {at}{n}{to} | {}", r.state.words(), r.milestone, r.branch, short(&r.title))];
        out.extend(r.notes.iter().chain(&r.log).map(|n| format!("             {n}")));
        out
    }
}

fn short(title: &str) -> String {
    if title.chars().count() <= 60 { title.to_string() } else { format!("{}...", title.chars().take(57).collect::<String>()) }
}
