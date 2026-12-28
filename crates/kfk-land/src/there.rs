//! What GitHub has of the work that is to land there: the repository, the branch and its pull requests.
use crate::git::{of_origin, Git};
use crate::hub::{in_an_address, Hub};
use crate::row::Row;
use crate::whom::LandAs;
use crate::State;
use anyhow::{anyhow, Result};
use kfk_engine::git_ran;
use serde_json::Value;
use std::collections::BTreeMap;

/// a pull request of a branch
struct Pull {
    number: i64,
    url: String,
    open: bool,
    merged: bool,
    head: String,
    base: String,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}
fn pulls(said: &Value) -> Vec<Pull> {
    let one = |p: &Value| Pull {
        number: p["number"].as_i64().unwrap_or_default(), url: text(&p["html_url"]), open: p["state"] == "open", merged: p["merged_at"].is_string(), head: text(&p["head"]["sha"]), base: text(&p["base"]["ref"]),
    };
    let mut all: Vec<Pull> = said.as_array().into_iter().flatten().map(one).collect();
    all.sort_by_key(|p| std::cmp::Reverse(p.number));
    all
}

/// How work stands that is to land on `base`, by the pull requests of its branch and by what that is at there. `has`
/// tells whether a commit there is the one on record or has it.
fn stands(base: &str, head: Option<&str>, at_it: bool, pulls: &[Pull], has: &dyn Fn(&str) -> bool) -> (State, String) {
    let with = |p: &&Pull| has(&p.head);
    let on_base = |p: &&Pull| p.base == base;
    let say = |p: &Pull, what: String| format!("pull request {} {what}: {}", p.number, p.url);
    if let Some(p) = pulls.iter().filter(|p| p.merged).filter(with).find(on_base) {
        return (State::InMain, say(p, "is merged".into()));
    }
    let mut open = pulls.iter().filter(|p| p.open);
    if let Some(p) = open.clone().filter(with).find(on_base) {
        return (State::InReview, say(p, "waits for your merge".into()));
    }
    let elsewhere = |p: &Pull| format!("into {}, and this lands on {base}", p.base);
    // (of those that are left the open ones count first, and then the newest)
    (State::Held, match open.next().or(pulls.first()) {
        Some(p) if p.open && !on_base(&p) => say(p, format!("is open {}", elsewhere(p))),
        Some(p) if p.open => say(p, format!("is open at {}, which does not have the commit on record", short(&p.head))),
        Some(p) if p.merged && with(&p) => say(p, format!("is merged {}", elsewhere(p))),
        Some(p) if p.merged => say(p, "of this branch is merged, without the commit on record: what came since needs a branch of its own".into()),
        Some(p) => say(p, "was closed without a merge".into()),
        None if at_it => return (State::Ready, "the branch is there at this commit, without a pull request".into()),
        None => match head {
            Some(sha) => format!("the branch is there at {}, which is not the commit on record", short(sha)),
            None => return (State::Ready, "the branch is not there yet".into()),
        },
    })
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
    /// The repository, where work can be sent to it; an error says why not. `top` is where it is on this machine.
    pub fn open<'a>(hub: &'a Hub, who: &LandAs, said: &str, login: &'a str, name: &'a str, top: &str) -> Result<There<'a>> {
        let not = |why: String| Err(anyhow!("not sent: {why}"));
        let Some(r) = hub.get(login, &format!("repos/{name}")).map_err(unasked)? else {
            return not(format!("GitHub has no {name} that {login} can see"));
        };
        let now = text(&r["full_name"]);
        if !now.eq_ignore_ascii_case(name) {
            return not(format!("GitHub calls it {now} now: git -C {} remote set-url --push origin https://github.com/{now}.git", kfk_util::word(top)));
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
        let admin = r["permissions"]["admin"] == true && r["owner"]["type"] != "User";
        Ok(There { hub, login, name, main: text(&r["default_branch"]), notes: admin.then(|| format!("{login} is an administrator there")).into_iter().collect() })
    }
    fn at(&self, branch: &str) -> Result<Option<String>> {
        let said = self.hub.get(self.login, &format!("repos/{}/git/ref/heads/{}", self.name, in_an_address(branch)))?;
        Ok(said.map(|r| text(&r["object"]["sha"])))
    }

    /// Say in each row that is ready or held how it stands there.
    pub fn look(&mut self, g: &Git, top: &str, rows: &mut BTreeMap<i64, Row>) {
        let mut bases: BTreeMap<String, Result<Option<String>, String>> = BTreeMap::new();
        for r in rows.values_mut().filter(|r| matches!(r.state, State::Ready | State::Held)) {
            // (one without a base is held for that)
            let Some(base) = r.base.clone() else { continue };
            let there = bases.entry(base.clone()).or_insert_with(|| self.at(&base).map_err(|e| e.to_string())).clone();
            match there.map_err(|e| anyhow!(e)).and_then(|there| self.row(g, r, &base, there.is_some())) {
                Ok((state, why)) => r.is_there(state, format!("GitHub: {why}")),
                Err(e) => r.hold(unasked(e).to_string()),
            }
        }
        for (base, there) in bases {
            if there.is_ok_and(|sha| sha.is_some() && sha != g.is(&of_origin(&base))) {
                self.notes.push(format!("{base} has moved on GitHub since it was fetched here: git -C {} fetch origin", kfk_util::word(top)));
            }
        }
    }
    fn row(&self, g: &Git, r: &Row, base: &str, base_is_there: bool) -> Result<(State, String)> {
        if !base_is_there {
            return Ok((State::Held, format!("there is no branch {base} to land on")));
        }
        if [self.main.as_str(), base].contains(&r.branch.as_str()) {
            return Ok((State::Held, format!("{} is the main branch there: work is not sent to it itself", r.branch)));
        }
        let owner = self.name.split('/').next().unwrap_or_default();
        let all = self.hub.get(self.login, &format!("repos/{}/pulls?state=all&per_page=100&head={owner}:{}", self.name, in_an_address(&r.branch)))?;
        let head = self.at(&r.branch)?;
        let has = |sha: &str| sha == r.commit || git_ran("git", &g.repo, &["merge-base", "--is-ancestor", &r.commit, sha]).is_ok_and(|(code, _, _)| code == Some(0));
        Ok(stands(base, head.as_deref(), head.as_ref() == Some(&r.commit), &pulls(&all.unwrap_or_default()), &has))
    }
}

fn unasked(e: anyhow::Error) -> anyhow::Error {
    anyhow!("GitHub could not be asked: {e}")
}
