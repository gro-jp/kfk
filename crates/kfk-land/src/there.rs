//! What GitHub has of the work that is to land there: the repository, the branch and its pull requests.
use crate::git::{of_origin, on_github, Git};
use crate::hub::{in_an_address, Hub};
use crate::row::Row;
use crate::whom::{LandAs, Sent};
use crate::State;
use anyhow::{anyhow, bail, Result};
use kfk_engine::{git_ran, git_says};
use serde_json::Value;
use std::collections::BTreeMap;

/// a pull request of a branch
struct Pull {
    number: i64,
    url: String,
    open: bool,
    draft: bool,
    merged: bool,
    head: String,
    base: String,
    /// it has the commit on record
    has: bool,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

impl Pull {
    fn says(&self, what: &str) -> String {
        format!("pull request {} {what}: {}", self.number, self.url)
    }
}

/// a commit that was merged into a branch, with whose pull request
struct Merged {
    base: String,
    head: String,
    why: String,
}
/// how work stands there, and what says so
fn is(state: State, why: String) -> Result<(State, String)> {
    Ok((state, why))
}

/// How work stands that is to land on `base` and is not merged there, by the pull requests of its branch, the newest
/// first; none where they say nothing.
fn stands(base: &str, pulls: &[Pull]) -> Option<(State, String)> {
    let on_base = |p: &&Pull| p.base == base;
    if let Some(p) = pulls.iter().filter(|p| p.open && p.has).find(on_base) {
        return Some((State::InReview, p.says(if p.draft { "is open as a draft" } else { "waits for your merge" })));
    }
    // (of the others an open one counts first)
    let p = pulls.iter().find(|p| p.open).or(pulls.first())?;
    let elsewhere = format!("into {}, and this lands on {base}", p.base);
    Some((State::Held, match (p.open, p.merged) {
        (true, _) if !on_base(&p) => p.says(&format!("is open {elsewhere}")),
        (true, _) => p.says(&format!("is open at {}, which does not have the commit on record", short(&p.head))),
        (_, true) if p.has => p.says(&format!("is merged {elsewhere}")),
        (_, true) => p.says("of this branch is merged, without the commit on record: what came since needs a branch of its own"),
        _ => p.says("was closed without a merge"),
    }))
}

/// a repository there, as one login sees it
pub(crate) struct There<'a> {
    hub: &'a Hub,
    login: &'a str,
    name: &'a str,
    /// its main branch
    main: String,
    /// what is to be known about it
    pub notes: Vec<String>,
}

impl There<'_> {
    /// The repository, where work can be sent to it; an error says why not. `said` is the setting as it stands, and `top`
    /// is where the repository is on this machine.
    pub fn open<'a>(hub: &'a Hub, who: &LandAs, said: &str, (login, name): (&'a str, &'a str), g: &Git, top: &str) -> Result<There<'a>> {
        let not = |why: String| Err(anyhow!("not sent: {why}"));
        let Some(r) = hub.get(login, &format!("repos/{name}")).map_err(unasked)? else {
            return not(format!("GitHub has no {name} that {login} can see"));
        };
        let now = text(&r["full_name"]);
        if !now.eq_ignore_ascii_case(name) {
            // (in the form it has, but for what an https address can hold: a token)
            let form = |old: &str| on_github(old).and_then(|name| old.rfind(&name)).filter(|_| !old.starts_with("https:")).map(|at| old[..at].to_string());
            let url = |old: &str| format!("{}{now}.git", form(old).unwrap_or("https://github.com/".into()));
            let set = |more: &str, old: &str| format!("git -C {} remote set-url {more}origin {}", kfk_util::word(top), url(old));
            let own = git_says(&g.repo, &["config", "--get-all", "remote.origin.pushurl"]).map(|_| format!(" && {}", set("--push ", &g.to[0]))).unwrap_or_default();
            return not(format!("GitHub calls it {now} now: {}{own}", set("", &g.from)));
        }
        if r["archived"] == true {
            return not("it is archived".into());
        }
        if r["permissions"]["push"] != true {
            return not(format!("{login} may not push there"));
        }
        if r["private"] != true && !who.names(name) {
            return not(format!("it is public, so it is to be named by itself: kfk config land_as '{said} {name}={login}'"));
        }
        // (what stays out does so under every name it had: GitHub knows what became of a repository that was renamed or
        // moved, and nothing here does. This login sees the one at hand, whatever it was called; if it sees nothing of
        // the old name, that of the old owner may.)
        for old in who.kept_out() {
            let mut now = hub.called(login, old).map_err(unasked)?;
            if let (None, Sent::As(other)) = (&now, who.of(old.split('/').next().unwrap_or_default())) {
                now = hub.called(other, old).map_err(unasked)?;
            }
            match now {
                Some(now) if now.eq_ignore_ascii_case(name) => return not(format!("land_as keeps {old} out, and GitHub calls that {name} now: say so there")),
                None if !who.names(name) => return not(format!("land_as keeps {old} out, and GitHub has none of that name to say what became of it: name {name} by itself if it is another one")),
                _ => {}
            }
        }
        let admin = r["permissions"]["admin"] == true && r["owner"]["type"] != "User";
        Ok(There { hub, login, name, main: text(&r["default_branch"]), notes: admin.then(|| format!("{login} is an administrator there")).into_iter().collect() })
    }
    fn at(&self, branch: &str) -> Result<Option<String>> {
        let said = self.hub.get(self.login, &format!("repos/{}/git/ref/heads/{}", self.name, in_an_address(branch)))?;
        Ok(said.map(|r| text(&r["object"]["sha"])))
    }

    /// whether a commit there is the one on record or has it: by git here where that knows both, and else by GitHub
    fn has(&self, g: &Git, commit: &str, sha: &str) -> Result<bool> {
        // (in a partial clone git would fetch what it lacks, as whoever it takes itself for)
        let here = || git_ran("git", &g.repo, &["--no-lazy-fetch", "merge-base", "--is-ancestor", commit, sha]).ok()?.0.filter(|code| [0, 1].contains(code));
        if commit == sha {
            return Ok(true);
        }
        // (nor does it know what a commit has whose history was cut off)
        let whole = || git_says(&g.repo, &["rev-parse", "--is-shallow-repository"]).is_some_and(|cut| cut == "false");
        if let Some(code) = here().filter(|code| *code == 0 || whole()) {
            return Ok(code == 0);
        }
        // (the second page of its commits is without the changes of each file)
        let said = self.hub.get(self.login, &format!("repos/{}/compare/{commit}...{sha}?per_page=1&page=2", self.name))?;
        Ok(said.is_some_and(|c| c["status"] == "ahead" || c["status"] == "identical"))
    }

    /// Say in each row that is ready or held how it stands there.
    pub fn look(&mut self, g: &Git, top: &str, rows: &mut BTreeMap<i64, Row>) {
        let mut bases: BTreeMap<String, Result<Option<String>, String>> = BTreeMap::new();
        let on: Vec<(i64, String, String, String)> = rows.values().map(|r| (r.id, r.milestone.clone(), r.branch.clone(), r.commit.clone())).collect();
        let mut merged: Vec<Merged> = vec![];
        for r in rows.values_mut().filter(|r| matches!(r.state, State::Ready | State::Held)) {
            // (one without a base is held for that)
            let Some(base) = r.base.clone() else { continue };
            let there = bases.entry(base.clone()).or_insert_with(|| self.at(&base).map_err(|e| e.to_string())).clone();
            match there.map_err(|e| anyhow!(e)).and_then(|there| self.row(g, r, &base, there.is_some(), &on, &mut merged)) {
                Ok((state, why)) => r.is_there(state, format!("GitHub: {why}")),
                Err(e) => r.hold(unasked(e).to_string()),
            }
        }
        // (whatever else was on a branch that was merged went in with it, whether it was on record there or came later)
        for r in rows.values_mut().filter(|r| !r.merged && matches!(r.state, State::Ready | State::InReview | State::Held)) {
            let into = merged.iter().filter(|m| Some(&m.base) == r.base.as_ref());
            let said: Vec<(Result<bool>, &String)> = into.map(|m| (self.has(g, &r.commit, &m.head), &m.why)).collect();
            if let Some((_, why)) = said.iter().find(|(has, _)| matches!(has, Ok(true))) {
                r.is_there(State::InMain, format!("GitHub: with {why}"));
            } else if let Some(e) = said.into_iter().find_map(|(has, _)| has.err()) {
                r.hold(unasked(e).to_string());
            }
        }
        for (base, there) in bases {
            if there.is_ok_and(|sha| sha.is_some() && sha != g.is(&of_origin(&base))) {
                self.notes.push(format!("{base} has moved on GitHub since it was fetched here: git -C {} fetch origin", kfk_util::word(top)));
            }
        }
    }
    /// `on` are all that is on record here: whose, which, on which branch and at which commit. What was merged from the
    /// branch, with this work or before it, is put with `merged`.
    fn row(&self, g: &Git, r: &mut Row, base: &str, base_is_there: bool, on: &[(i64, String, String, String)], merged: &mut Vec<Merged>) -> Result<(State, String)> {
        let owner = self.name.split('/').next().unwrap_or_default();
        // (a colon as it is would have gh put the name of a repository for `:repo`)
        let said = self.hub.get(self.login, &format!("repos/{}/pulls?state=all&per_page=100&head={owner}%3A{}", self.name, in_an_address(&r.branch)))?;
        let Some(all) = said.as_ref().and_then(Value::as_array) else {
            bail!("it does not show {} the pull requests of {}", self.login, self.name);
        };
        let mut pulls = vec![];
        for p in all {
            let head = text(&p["head"]["sha"]);
            let has = self.has(g, &r.commit, &head)?;
            pulls.push(Pull {
                number: p["number"].as_i64().unwrap_or_default(), url: text(&p["html_url"]), open: p["state"] == "open", draft: p["draft"] == true, merged: p["merged_at"].is_string(), head,
                base: text(&p["base"]["ref"]), has,
            });
        }
        pulls.sort_by_key(|p| std::cmp::Reverse(p.number));
        let in_base = |p: &&Pull| p.merged && p.base == base;
        merged.extend(pulls.iter().filter(in_base).map(|p| Merged { base: base.into(), head: p.head.clone(), why: format!("{}: {}", r.milestone, p.says("is merged")) }));
        if let Some(p) = pulls.iter().filter(in_base).find(|p| p.has) {
            return is(State::InMain, p.says("is merged"));
        }
        if !base_is_there {
            return is(State::Held, format!("there is no branch {base} to land on"));
        }
        if [self.main.as_str(), base].contains(&r.branch.as_str()) {
            return is(State::Held, format!("{} is the main branch there: work is not sent to it itself", r.branch));
        }
        if let Some((state, why)) = stands(base, &pulls) {
            return is(state, why);
        }
        let Some(head) = self.at(&r.branch)? else { return is(State::Ready, "the branch is not there yet".into()) };
        if head == r.commit {
            return is(State::Ready, "the branch is there at this commit, without a pull request".into());
        }
        if !self.has(g, &r.commit, &head)? {
            return is(State::Held, format!("the branch is there at {}, which does not have the commit on record", short(&head)));
        }
        // (what is on one branch lands together, or not at all)
        if let Some((id, label, _, _)) = on.iter().find(|(id, _, branch, commit)| *id != r.id && *branch == r.branch && *commit == head) {
            r.records.push(*id);
            return is(State::Ready, format!("the branch is there at what {label} has on record, without a pull request"));
        }
        is(State::Held, format!("the branch is there at {}, with more than the commit on record", short(&head)))
    }
}

fn unasked(e: anyhow::Error) -> anyhow::Error {
    anyhow!("GitHub could not be asked: {e}")
}
