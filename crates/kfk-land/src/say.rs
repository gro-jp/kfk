//! the list in lines, as `kfk land` prints it
use crate::list::commits;
use crate::{List, Repo, Row, State};
use kfk_util::ago;

impl List {
    pub fn lines(&self, now: f64) -> Vec<String> {
        let mut out: Vec<String> = self.repos.iter().flat_map(|r| r.lines(now)).collect();
        if !self.unrecorded.is_empty() {
            out.push(format!("no branch on record, and work that is not in the main branch: {}", self.unrecorded.len()));
        }
        for u in &self.unrecorded {
            out.push(format!("  {}  {}{}", u.milestone, short(&u.title), if u.owner.is_empty() { String::new() } else { format!(" ({})", u.owner) }));
            out.push(format!("      {}{}", u.command, if u.several.is_empty() { String::new() } else { format!("    # its result names {}", u.several.join(", ")) }));
        }
        if out.is_empty() {
            out.push("no finished work is waiting to land".into());
        }
        out.push("kfk sends nothing: the push, the pull request and the merge are yours.".into());
        out
    }
}

impl Repo {
    fn lines(&self, now: f64) -> Vec<String> {
        let main = self.base.as_ref().map(|b| format!(" ({b} as fetched {})", self.fetched.map(|at| format!("{} ago", ago(Some(at), now))).unwrap_or("when it was cloned".into()))).unwrap_or_default();
        let mut out = vec![format!("{}{}{main}", self.top, self.name.as_ref().map(|n| format!(" -> {n}")).unwrap_or_default())];
        // (what is in the main branch is only counted, unless nothing else was asked for)
        let (landed, rest): (Vec<&Row>, Vec<&Row>) = self.rows.iter().partition(|r| r.state == State::InMain);
        for r in rest {
            let n = if r.commits == 0 { String::new() } else { format!(", {}", commits(r.commits)) };
            out.push(format!("  {:<9}  {}  {} at {}{n} | {}", r.state.words(), r.milestone, r.branch, r.commit, short(&r.title)));
            out.extend(r.notes.iter().map(|n| format!("             {n}")));
            out.extend(r.log.iter().map(|c| format!("             {c}")));
        }
        if !landed.is_empty() {
            out.push(format!("  {:<9}  {}", State::InMain.words(), landed.iter().map(|r| r.milestone.as_str()).collect::<Vec<_>>().join(", ")));
        }
        out
    }
}

fn short(title: &str) -> String {
    if title.chars().count() <= 60 { title.to_string() } else { format!("{}...", title.chars().take(57).collect::<String>()) }
}
