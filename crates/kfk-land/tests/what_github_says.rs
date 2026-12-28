//! what GitHub says of the work that is to land there, by a stand-in for `gh` that answers from files
mod common;
use common::*;
use serde_json::{json, Value};

/// A stand-in that knows the logins of its files `token-<login>`, answers a path from the file of its name and has
/// everything else for not there. What it was asked, and with what in its environment, is in `asked` and `env`.
struct Hub {
    dir: String,
    r: String,
    s: Store,
}
///
/// Like `gh` it puts something else for `:repo` and its like in a path; here that is no answer.
const GH: &str = r#"#!/bin/sh
from=$PWD
cd "$(dirname "$0")"
echo "$*" >> asked
echo "$from $GH_TELEMETRY" > how
env | sed 's/=.*//' | sort -u > env
if [ "$1 $2" = "auth token" ]; then
  [ -f "token-$4" ] && cat "token-$4" && exit
  echo "no oauth token found for github.com account $4" >&2; exit 1
fi
[ -f down ] && { cat down >&2; exit 1; }
eval "at=\${$#}"
case "$at" in *:owner*|*:repo*|*:branch*|*{*) echo "unable to expand placeholder in path" >&2; exit 1;; esac
[ -f forbidden ] && [ "$at" != user ] && { cat forbidden >&2; exit 1; }
[ "$at" = user ] && at="user-$GH_TOKEN"
at=$(echo "$at" | tr '/?&=:' '_____')
[ -f "as-${GH_TOKEN}_$at" ] && at="as-${GH_TOKEN}_$at"
[ -f "$at" ] && cat "$at" && exit
echo '{"message":"Not Found","status":"404"}'; echo "gh: Not Found (HTTP 404)" >&2; exit 1
"#;

impl Hub {
    /// with a checkout of acme/app, whose work is sent as `me`
    fn new() -> Hub {
        let s = Store::temp();
        let r = checkout(&s, "app");
        ran(&r, &["remote", "set-url", "origin", "https://github.com/acme/app.git"]);
        let dir = format!("{}/gh", s.kh);
        fs::create_dir_all(&dir).unwrap();
        fs::write(format!("{dir}/gh"), GH).unwrap();
        fs::set_permissions(format!("{dir}/gh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let h = Hub { dir, r, s };
        h.file("token-me", "s3cret-of-me\n");
        h.file("user-s3cret-of-me", &json!({ "login": "Me" }).to_string());
        h.repo(json!({}));
        h.at("main", &h.sha("main"));
        s_as(&h.s, "acme=me", &h.r);
        h
    }
    fn file(&self, name: &str, text: &str) {
        fs::write(format!("{}/{name}", self.dir), text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(format!("{}/{name}", self.dir)).unwrap_or_default()
    }
    fn sha(&self, rev: &str) -> String {
        ran(&self.r, &["rev-parse", rev])
    }
    /// the repository there, with something else about it
    fn repo(&self, other: Value) {
        let mut repo = json!({ "full_name": "acme/app", "default_branch": "main", "private": true, "archived": false, "owner": { "type": "Organization" }, "permissions": { "push": true, "admin": false } });
        repo.as_object_mut().unwrap().extend(other.as_object().unwrap().clone());
        self.file("repos_acme_app", &repo.to_string());
    }
    /// a branch there is at a commit
    fn at(&self, branch: &str, sha: &str) {
        self.file(&format!("repos_acme_app_git_ref_heads_{}", branch.replace('/', "_")), &json!({ "object": { "sha": sha } }).to_string());
    }
    /// the pull requests of the branch feat/x: number, state, whether merged, at which commit, into what
    fn pulls(&self, all: &[(i64, &str, bool, &str, &str)]) {
        let all: Vec<Value> = all.iter().map(|(n, state, merged, sha, base)| json!({ "number": n, "state": state, "merged_at": merged.then_some("2026-12-28T00:00:00Z"), "html_url": url(*n), "head": { "sha": sha }, "base": { "ref": base } })).collect();
        self.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_x", &json!(all).to_string());
    }
    /// what GitHub says of one commit as seen from another
    fn compares(&self, from: &str, to: &str, status: &str) {
        self.file(&format!("repos_acme_app_compare_{from}...{to}_per_page_1_page_2"), &json!({ "status": status }).to_string());
    }
    fn hub(&self) -> kfk_land::Hub {
        kfk_land::Hub::new(&format!("{}/gh", self.dir))
    }
    fn list(&self) -> List {
        list(&self.s, None, false, Some(&self.hub()), &|_, _| false).unwrap()
    }
    /// a milestone that is done, on record on feat/x
    fn ready(&self) -> Task {
        let m = milestone(&self.s, &self.r);
        let t = done(&self.s, &m, &self.r);
        ran(&self.r, &["branch", "feat/x", &of(&t)]);
        close(&self.s, &m, "feat/x");
        self.pulls(&[]);
        m
    }
    fn stands(&self, m: &Task) -> (State, Vec<String>) {
        self.list().repos[0].rows.iter().find(|r| r.milestone == m.label).map(|r| (r.state, r.notes.clone())).unwrap()
    }
    /// of the repository: as whom, or why not, and what else
    fn whole(&self) -> (Option<String>, Option<String>, Vec<String>) {
        let r = &self.list().repos[0];
        (r.login.clone(), r.out.clone(), r.notes.clone())
    }
}
fn url(n: i64) -> String {
    format!("https://github.com/acme/app/pull/{n}")
}
fn s_as(s: &Store, to: &str, r: &str) {
    if s.tasks(&Default::default()).unwrap().is_empty() {
        ticket(s, "goal", "one that names it", None, r);
    }
    set_land_as(s, to, false).unwrap();
}
fn note(state: State, why: &str) -> (State, Vec<String>) {
    (state, vec![format!("GitHub: {why}")])
}

#[test]
fn work_that_is_ready_is_looked_for_there_and_only_asked_about() {
    let h = Hub::new();
    let m = h.ready();
    std::env::set_var("KFK_TEST_OF_THE_CALLER", "x");
    std::env::set_var("GITHUB_TOKEN", "another");
    assert_eq!(h.stands(&m), note(State::Ready, "the branch is not there yet"));
    assert_eq!(h.whole(), (Some("me".into()), None, vec![]));
    h.at("feat/x", &h.sha("feat/x"));
    assert_eq!(h.stands(&m), note(State::Ready, "the branch is there at this commit, without a pull request"));
    // the login is asked for its token by its name, and every question is one that changes nothing
    let asked = h.read("asked");
    let (tokens, rest): (Vec<&str>, Vec<&str>) = asked.lines().partition(|l| l.starts_with("auth "));
    assert!(!tokens.is_empty() && tokens.iter().all(|l| *l == "auth token --user me --hostname github.com"), "{tokens:?}");
    assert!(rest.len() >= 5 && rest.iter().all(|l| l.starts_with("api --hostname github.com --method GET ")), "{rest:?}");
    assert!(!asked.contains("s3cret"), "a token is in no argument");
    // and gh is given nothing of what the caller has in its environment but what it needs
    let env = h.read("env");
    assert_eq!(h.read("how"), "/ false\n", "(nor is it asked from a directory that means something to it, or let report on its use)");
    assert!(env.lines().any(|l| l == "GH_TOKEN") && !env.contains("KFK_TEST_OF_THE_CALLER") && !env.contains("GITHUB_TOKEN"), "{env}");
    // without the question nothing is asked, also where it is known as whom
    h.file("asked", "");
    assert_eq!(stands(&h.s, &m), ready());
    assert_eq!(h.read("asked"), "");
}

#[test]
fn a_pull_request_says_how_the_work_stands() {
    let h = Hub::new();
    let m = h.ready();
    let (at, other) = (h.sha("feat/x"), "0123456789".repeat(4));
    h.at("feat/x", &at);
    let says = |pulls: &[(i64, &str, bool, &str, &str)], want: (State, Vec<String>)| { h.pulls(pulls); assert_eq!(h.stands(&m), want, "{pulls:?}") };
    says(&[(7, "open", false, &at, "main")], note(State::InReview, &format!("pull request 7 waits for your merge: {}", url(7))));
    says(&[(7, "open", false, &at, "next")], note(State::Held, &format!("pull request 7 is open into next, and this lands on main: {}", url(7))));
    says(&[(7, "open", false, &other, "main")], note(State::Held, &format!("pull request 7 is open at 0123456, which does not have the commit on record: {}", url(7))));
    says(&[(7, "closed", false, &at, "main")], note(State::Held, &format!("pull request 7 was closed without a merge: {}", url(7))));
    says(&[(7, "closed", true, &other, "main")], note(State::Held, &format!("pull request 7 of this branch is merged, without the commit on record: what came since needs a branch of its own: {}", url(7))));
    says(&[(7, "closed", true, &at, "next")], note(State::Held, &format!("pull request 7 is merged into next, and this lands on main: {}", url(7))));
    // one that was closed is over once there is another
    says(&[(7, "closed", false, &at, "main"), (9, "open", false, &at, "main"), (8, "closed", true, &other, "main")], note(State::InReview, &format!("pull request 9 waits for your merge: {}", url(9))));
    says(&[(7, "closed", true, &at, "main"), (8, "closed", false, &at, "main")], note(State::InMain, &format!("pull request 7 is merged: {}", url(7))));
    says(&[], note(State::Ready, "the branch is there at this commit, without a pull request"));
    h.at("feat/x", &other);
    assert_eq!(h.stands(&m), note(State::Held, "the branch is there at 0123456, which does not have the commit on record"));
}

#[test]
fn a_draft_does_not_wait_for_a_merge() {
    let h = Hub::new();
    let m = h.ready();
    let draft = json!([{ "number": 7, "state": "open", "draft": true, "merged_at": null, "html_url": url(7), "head": { "sha": h.sha("feat/x") }, "base": { "ref": "main" } }]);
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_x", &draft.to_string());
    assert_eq!(h.stands(&m), note(State::InReview, &format!("pull request 7 is open as a draft: {}", url(7))));
}

#[test]
fn a_commit_that_is_not_here_is_asked_about_there() {
    let h = Hub::new();
    let m = h.ready();
    let (at, updated) = (h.sha("feat/x"), "0123456789".repeat(4));
    // (main was merged into the branch on GitHub, by its button for that)
    h.compares(&at, &updated, "ahead");
    h.pulls(&[(7, "open", false, &updated, "main")]);
    assert_eq!(h.stands(&m).0, State::InReview);
    h.pulls(&[(7, "closed", true, &updated, "main")]);
    assert_eq!(h.stands(&m).0, State::InMain);
    for (status, has) in [("identical", true), ("behind", false), ("diverged", false)] {
        h.compares(&at, &updated, status);
        assert_eq!(h.stands(&m).0 == State::InMain, has, "{status}");
    }
    // a commit that is here is not asked about, and no partial clone fetches one for it
    let more = integrate(&h.s, &h.r, "more", "feat/x");
    commit(&more, "more.txt", "x", "more");
    h.pulls(&[(7, "open", false, &h.sha("more"), "main")]);
    h.file("asked", "");
    assert_eq!((h.stands(&m).0, h.read("asked").contains("compare")), (State::InReview, false));
}

#[test]
fn a_merge_lifts_what_it_settles_and_not_what_is_missing() {
    let h = Hub::new();
    let m = milestone(&h.s, &h.r);
    let (a, _b) = (done(&h.s, &m, &h.r), done(&h.s, &m, &h.r));
    ran(&h.r, &["branch", "feat/x", &of(&a)]);
    close(&h.s, &m, "feat/x");
    h.at("feat/x", &h.sha("feat/x"));
    h.pulls(&[(7, "closed", true, &h.sha("feat/x"), "main")]);
    let merged = format!("GitHub: pull request 7 is merged: {}", url(7));
    assert_eq!(h.stands(&m), (State::Held, vec![lacks(&h.r, "T-2", "feat/x").1[0].clone(), merged.clone()]));
    // nor what its tickets say
    let h = Hub::new();
    let m = h.ready();
    let t = ticket(&h.s, "", "another", Some(m.id), &h.r);
    h.s.set_status(t.id, "failed", None).unwrap();
    h.pulls(&[(7, "closed", true, &h.sha("feat/x"), "main")]);
    let (state, why) = h.stands(&m);
    assert_eq!((state, why.len(), &why[1]), (State::Held, 2, &merged), "{why:?}");
}

#[test]
fn two_milestones_on_one_branch_go_together_once_it_is_there() {
    let h = Hub::new();
    let m = h.ready();
    let m2 = milestone(&h.s, &h.r);
    ran(&h.r, &["checkout", "-q", "feat/x"]);
    let t = done(&h.s, &m2, &h.r);
    ran(&h.r, &["checkout", "-q", "main"]);
    ran(&h.r, &["branch", "-f", "feat/x", &of(&t)]);
    close(&h.s, &m2, "feat/x");
    h.at("feat/x", &h.sha("feat/x"));
    let both = |of_m: (State, Vec<String>), of_m2: State| {
        assert_eq!((h.stands(&m).0, h.stands(&m).1.last().cloned(), h.stands(&m2).0), (of_m.0, of_m.1.last().cloned(), of_m2));
        let alone = list(&h.s, Some(&h.s.task(m.id).unwrap()), false, Some(&h.hub()), &|_, _| false).unwrap();
        assert_eq!((alone.repos[0].rows.len(), alone.repos[0].rows[0].state, &alone.repos[0].rows[0].notes), (1, of_m.0, &h.stands(&m).1), "the same is said of one that is asked for by name");
    };
    both(note(State::Ready, "the branch is there at what M-2 has on record, without a pull request"), State::Ready);
    h.s.set_status(m2.id, "todo", None).unwrap();
    both((State::Held, vec!["work of M-2 on it, which is not to land yet: what it has on record".into()]), State::NotYet);
}

#[test]
fn what_is_merged_with_the_branch_of_another_is_merged_too() {
    let h = Hub::new();
    let m = h.ready();
    let m2 = milestone(&h.s, &h.r);
    ran(&h.r, &["checkout", "-q", "feat/x"]);
    let t = done(&h.s, &m2, &h.r);
    ran(&h.r, &["checkout", "-q", "main"]);
    ran(&h.r, &["branch", "feat/y", &of(&t)]);
    close(&h.s, &m2, "feat/y");
    let of_y = json!([{ "number": 8, "state": "closed", "merged_at": "2026-12-28T00:00:00Z", "html_url": url(8), "head": { "sha": h.sha("feat/y") }, "base": { "ref": "main" } }]);
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_y", &of_y.to_string());
    assert_eq!(h.stands(&m2), note(State::InMain, &format!("pull request 8 is merged: {}", url(8))));
    assert_eq!(h.stands(&m), (State::InMain, vec!["GitHub: the branch is not there yet".into(), format!("GitHub: with M-2: pull request 8 is merged: {}", url(8))]));
    let alone = list(&h.s, Some(&h.s.task(m.id).unwrap()), false, Some(&h.hub()), &|_, _| false).unwrap();
    assert_eq!(alone.repos[0].rows[0].state, State::InMain);
    // also where it came to that branch only after that was put on record
    let on = integrate(&h.s, &h.r, "feat/w", "main");
    let m3 = milestone(&h.s, &h.r);
    let t = done(&h.s, &m3, &h.r);
    merge(&on, &of(&t));
    close(&h.s, &m3, "feat/w");
    merge(&on, "feat/x");
    let of_w = json!([{ "number": 9, "state": "closed", "merged_at": "2026-12-28T00:00:00Z", "html_url": url(9), "head": { "sha": h.sha("feat/w") }, "base": { "ref": "main" } }]);
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_w", &of_w.to_string());
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_y", "[]");
    let with = |of: &Task| (h.stands(of).0, h.stands(of).1.last().cloned().unwrap());
    let merged = (State::InMain, format!("GitHub: with M-3: pull request 9 is merged: {}", url(9)));
    assert_eq!(with(&m), merged);
    // and also where that branch went on since, and its milestone is no longer in what was merged
    commit(&on, "later.txt", "x", "later");
    branch_on_record(&h.s, &m3, "feat/w", None).unwrap();
    assert_eq!((h.stands(&m3).0, with(&m)), (State::Held, merged));
    // where GitHub does not say what is in what was merged, that is not taken for a no
    let of_w = json!([{ "number": 9, "state": "closed", "merged_at": "2026-12-28T00:00:00Z", "html_url": url(9), "head": { "sha": "0123456789".repeat(4) }, "base": { "ref": "main" } }]);
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_w", &of_w.to_string());
    assert_eq!(h.stands(&m).0, State::Ready, "(it knows no such commit)");
    h.file(&format!("repos_acme_app_compare_{}...{}_per_page_1_page_2", h.sha("feat/x"), "0123456789".repeat(4)), "{");
    assert_eq!(with(&m), (State::Held, "GitHub could not be asked: gh answered with something that is not JSON".into()));
}

#[test]
fn a_pull_request_with_more_on_it_has_the_commit_on_record_too() {
    let h = Hub::new();
    let m = h.ready();
    let at = integrate(&h.s, &h.r, "more", "feat/x");
    commit(&at, "more.txt", "x", "more");
    h.at("feat/x", &h.sha("more"));
    assert_eq!(h.stands(&m).0, State::Held, "(a push would take that away)");
    h.pulls(&[(7, "open", false, &h.sha("more"), "main")]);
    assert_eq!(h.stands(&m).0, State::InReview);
    h.pulls(&[(7, "closed", true, &h.sha("more"), "main")]);
    assert_eq!(h.stands(&m).0, State::InMain);
}

#[test]
fn what_is_held_here_is_held_whatever_github_says_unless_it_is_merged() {
    let h = Hub::new();
    private(&h.r, "x");
    let m = h.ready();
    let at = h.sha("feat/x");
    let (state, why) = stands(&h.s, &m);
    assert_eq!((state, why.len()), (State::Held, 1));
    h.pulls(&[(7, "open", false, &at, "main")]);
    assert_eq!(h.stands(&m), (State::Held, vec![why[0].clone(), format!("GitHub: pull request 7 waits for your merge: {}", url(7))]));
    h.pulls(&[(7, "closed", true, &at, "main")]);
    assert_eq!(h.stands(&m).0, State::InMain);
    // what is not done is not asked about
    h.s.set_status(m.id, "todo", None).unwrap();
    h.file("asked", "");
    assert_eq!((h.stands(&m).0, h.read("asked")), (State::NotYet, String::new()));
}

#[test]
fn work_whose_pull_request_was_closed_holds_the_work_it_is_on() {
    let h = Hub::new();
    let m = h.ready();
    let m2 = milestone(&h.s, &h.r);
    ran(&h.r, &["checkout", "-q", "feat/x"]);
    let t = done(&h.s, &m2, &h.r);
    ran(&h.r, &["branch", "feat/y", &of(&t)]);
    close(&h.s, &m2, "feat/y");
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_y", "[]");
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::Ready, State::Ready));
    h.pulls(&[(7, "open", false, &h.sha("feat/x"), "main")]);
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::InReview, State::Ready), "(it lands with that one)");
    assert!(said(&h.list()).contains(&format!("\n  in review  M-1  feat/x at {}, 1 commit | invoices\n             GitHub: pull request 7 waits", short(&h.r, "feat/x"))));
    h.pulls(&[(7, "closed", false, &h.sha("feat/x"), "main")]);
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::Held, State::Held));
    assert_eq!(h.stands(&m2).1[1], "work of M-1 on it, which is not to land yet: T-1");
}

#[test]
fn a_repository_that_nothing_can_be_sent_to_says_why() {
    let h = Hub::new();
    let m = h.ready();
    let out = |why: &str| { assert_eq!(h.whole(), (None, Some(why.to_string()), vec![])); assert_eq!(h.stands(&m), ready()) };
    h.repo(json!({ "archived": true }));
    out("not sent: it is archived");
    h.repo(json!({ "permissions": { "push": false } }));
    out("not sent: me may not push there");
    h.repo(json!({ "private": false }));
    out("not sent: it is public, so it is to be named by itself: kfk config land_as 'acme=me acme/app=me'");
    s_as(&h.s, "acme=me acme/app=me", &h.r);
    assert_eq!(h.whole(), (Some("me".into()), None, vec![]));
    fs::remove_file(format!("{}/repos_acme_app", h.dir)).unwrap();
    out("not sent: GitHub has no acme/app that me can see");
    h.file("repos_acme_app", "what is this");
    out("GitHub could not be asked: gh answered with something that is not JSON");
    h.file("down", "Get \"https://api.github.com/user\": dial tcp: no route to host, says s3cret-of-me\n");
    out("GitHub could not be asked: Get \"https://api.github.com/user\": dial tcp: no route to host, says <token>");
    fs::remove_file(format!("{}/token-me", h.dir)).unwrap();
    out("GitHub could not be asked: gh knows no login me on this machine (gh auth login)");
    h.file("token-me", "s3cret-of-you");
    fs::remove_file(format!("{}/down", h.dir)).unwrap();
    h.file("user-s3cret-of-you", "{\"login\":\"you\"}");
    out("GitHub could not be asked: what gh keeps for me is a token of you");
    s_as(&h.s, "acme=no", &h.r);
    h.file("asked", "");
    out("stays out");
    assert_eq!(h.read("asked"), "", "what stays out is not asked about");
    let none = list(&h.s, None, false, Some(&kfk_land::Hub::new("/nonexistent/gh")), &|_, _| false).unwrap();
    assert_eq!(none.repos[0].out.as_deref(), Some("stays out"));
    s_as(&h.s, "acme=me", &h.r);
    let none = list(&h.s, None, false, Some(&kfk_land::Hub::new("/nonexistent/gh")), &|_, _| false).unwrap();
    assert!(none.repos[0].out.as_ref().unwrap().starts_with("GitHub could not be asked: /nonexistent/gh cannot be run, and kfk asks through it (https://cli.github.com): "));
}

#[test]
fn what_else_there_is_to_know_is_said_beside_the_repository() {
    let h = Hub::new();
    let m = h.ready();
    h.repo(json!({ "permissions": { "push": true, "admin": true } }));
    assert_eq!(h.whole().2, ["me is an administrator there"]);
    h.repo(json!({ "permissions": { "push": true, "admin": true }, "owner": { "type": "User" } }));
    assert_eq!(h.whole().2, Vec::<String>::new(), "(everybody is one of their own)");
    h.at("main", &"0123456789".repeat(4));
    let moved = format!("main has moved on GitHub since it was fetched here: git -C {} fetch origin", h.r);
    assert_eq!(h.whole().2, std::slice::from_ref(&moved));
    assert!(said(&h.list()).contains(&format!(", sent as me\n             {moved}\n  ready ")), "{}", said(&h.list()));
    fs::remove_file(format!("{}/repos_acme_app_git_ref_heads_main", h.dir)).unwrap();
    assert_eq!(h.stands(&m), note(State::Held, "there is no branch main to land on"));
    // (one that was merged into it is merged, whatever became of it)
    h.pulls(&[(7, "closed", true, &h.sha("feat/x"), "main")]);
    assert_eq!(h.stands(&m).0, State::InMain);
    h.pulls(&[]);
    // a branch that has become what work lands on is no longer one to send work on
    h.at("main", &h.sha("main"));
    h.repo(json!({ "default_branch": "feat/x" }));
    assert_eq!(h.stands(&m), note(State::Held, "feat/x is the main branch there: work is not sent to it itself"));
    // what goes wrong about one row is said there
    h.repo(json!({}));
    let of_x = "repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_x";
    h.file(of_x, "{");
    assert_eq!(h.stands(&m), (State::Held, vec!["GitHub could not be asked: gh answered with something that is not JSON".into()]));
    h.pulls(&[]);
    h.file("repos_acme_app_git_ref_heads_main", "{");
    assert_eq!(h.stands(&m), (State::Held, vec!["GitHub could not be asked: gh answered with something that is not JSON".into()]));
    h.at("main", &h.sha("main"));
    // a list that is not shown is not an empty one
    let hidden = (State::Held, vec!["GitHub could not be asked: it does not show me the pull requests of acme/app".to_string()]);
    h.file(of_x, "{}");
    assert_eq!(h.stands(&m), hidden);
    fs::remove_file(format!("{}/{of_x}", h.dir)).unwrap();
    assert_eq!(h.stands(&m), hidden);
}

#[test]
fn a_refusal_of_githubs_is_said_whole_and_does_not_end_the_questions() {
    let h = Hub::new();
    h.ready();
    h.file("forbidden", "gh: Resource protected by organization SAML enforcement. (HTTP 403)\nAuthorize in your web browser: https://github.com/orgs/acme/sso\n");
    let hub = h.hub();
    let out = || list(&h.s, None, false, Some(&hub), &|_, _| false).unwrap().repos[0].out.clone();
    assert_eq!(out().unwrap(), "GitHub could not be asked: gh: Resource protected by organization SAML enforcement. (HTTP 403) Authorize in your web browser: https://github.com/orgs/acme/sso");
    // (an answer without words of its own is one too)
    h.file("forbidden", "gh: HTTP 502\n");
    assert_eq!(out().unwrap(), "GitHub could not be asked: gh: HTTP 502");
    fs::remove_file(format!("{}/forbidden", h.dir)).unwrap();
    assert_eq!(out(), None, "the same gh is asked again");
}

#[test]
fn a_repository_that_was_renamed_is_sent_again_after_the_command_that_kfk_names() {
    let h = Hub::new();
    h.ready();
    h.file("repos_acme_new", &json!({ "full_name": "acme/new", "default_branch": "main", "private": true, "permissions": { "push": true } }).to_string());
    let at = |args: &[&str]| ran(&h.r, args);
    let https = "https://github.com/acme/app.git";
    for (origin, push) in [(https, None), (https, Some(https)), ("git@github.com:acme/app.git", None), ("ssh://git@ssh.github.com:443/acme/app.git", None), ("https://me:gho_x1@github.com/acme/app", None)] {
        at(&["remote", "set-url", "origin", origin]);
        push.iter().for_each(|url| { at(&["remote", "set-url", "--push", "origin", url]); });
        h.repo(json!({ "full_name": "acme/new" }));
        let why = h.whole().1.unwrap();
        let told = why.strip_prefix("not sent: GitHub calls it acme/new now: ").unwrap();
        assert!(std::process::Command::new("sh").args(["-c", told]).status().unwrap().success(), "{told}");
        assert_eq!(h.whole().0.as_deref(), Some("me"), "after {told}");
        let want = if origin.contains("gho_x1") { "https://github.com/acme/new.git".into() } else { origin.replace("acme/app", "acme/new") };
        assert_eq!(at(&["remote", "get-url", "origin"]), want, "(what else is in it stays, but for a token, which is not to be printed)");
        push.iter().for_each(|_| { at(&["config", "--unset-all", "remote.origin.pushurl"]); });
    }
}

#[test]
fn what_is_kept_out_stays_out_under_the_name_it_has_now() {
    let h = Hub::new();
    h.ready();
    set_land_as(&h.s, "acme=me", false).unwrap();
    let known = |name: &str, now: &str| h.file(&format!("repos_{}", name.replace('/', "_")), &json!({ "full_name": now }).to_string());
    // (acme/secret became acme/app, wherever it was before and whatever is still called so on this machine)
    for (was, land_as) in [("acme/secret", "acme=me acme/secret=no"), ("old/secret", "old/secret=no acme=me"), ("acme/secret", "acme/app=me acme/secret=no")] {
        h.s.set_cfg("land_as", land_as).unwrap();
        known(was, "acme/elsewhere");
        assert_eq!(h.whole().0.as_deref(), Some("me"));
        known(was, "Acme/App");
        assert_eq!(h.whole().1.unwrap(), format!("not sent: land_as keeps {was} out, and GitHub calls that acme/app now: say so there"));
        let file = format!("repos_{}", was.replace('/', "_"));
        h.file(&file, "{");
        assert_eq!(h.whole().1.unwrap(), "GitHub could not be asked: gh answered with something that is not JSON");
        fs::remove_file(format!("{}/{file}", h.dir)).unwrap();
    }
    // of a name that GitHub knows nothing of nobody can say what it is now: only what is named by itself goes then
    assert_eq!(h.whole().0.as_deref(), Some("me"), "acme/app=me acme/secret=no");
    h.s.set_cfg("land_as", "acme=me old/secret=no").unwrap();
    let lost = "not sent: land_as keeps old/secret out, and GitHub has none of that name to say what became of it: name acme/app by itself if it is another one";
    assert_eq!(h.whole().1.unwrap(), lost);
    // (the login of its own owner may see it where this one does not)
    h.s.set_cfg("land_as", "acme=me old=you old/secret=no").unwrap();
    assert_eq!(h.whole().1.unwrap(), "GitHub could not be asked: gh knows no login you on this machine (gh auth login)");
    h.file("token-you", "s3cret-of-you");
    h.file("user-s3cret-of-you", "{\"login\":\"you\"}");
    assert_eq!(h.whole().1.unwrap(), lost);
    h.file("as-s3cret-of-you_repos_old_secret", &json!({ "full_name": "old/secret" }).to_string());
    assert_eq!(h.whole().0.as_deref(), Some("me"));
}

#[test]
fn work_on_a_milestone_that_is_merged_and_lacks_something_is_not_held_for_it() {
    let h = Hub::new();
    let m = milestone(&h.s, &h.r);
    let (a, _b) = (done(&h.s, &m, &h.r), done(&h.s, &m, &h.r));
    ran(&h.r, &["branch", "feat/x", &of(&a)]);
    close(&h.s, &m, "feat/x");
    let m2 = milestone(&h.s, &h.r);
    ran(&h.r, &["checkout", "-q", "feat/x"]);
    let t = done(&h.s, &m2, &h.r);
    ran(&h.r, &["checkout", "-q", "main"]);
    ran(&h.r, &["branch", "feat/y", &of(&t)]);
    close(&h.s, &m2, "feat/y");
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme%3Afeat_y", "[]");
    h.pulls(&[]);
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::Held, State::Held));
    h.pulls(&[(7, "closed", true, &h.sha("feat/x"), "main")]);
    assert_eq!((h.stands(&m).0, h.stands(&m2)), (State::Held, note(State::Ready, "the branch is not there yet")));
}

#[test]
fn a_clone_without_its_history_does_not_say_what_a_commit_has() {
    let h = Hub::new();
    let m = h.ready();
    let at = integrate(&h.s, &h.r, "more", "main");
    commit(&at, "more.txt", "x", "as if its parents were cut off");
    let (record, head) = (h.sha("feat/x"), h.sha("more"));
    h.pulls(&[(7, "open", false, &head, "main")]);
    h.compares(&record, &head, "ahead");
    assert_eq!(h.stands(&m).0, State::Held, "(git knows both, and all that is between them)");
    fs::write(format!("{}/.git/shallow", h.r), format!("{}\n", h.sha("main"))).unwrap();
    assert_eq!(h.stands(&m).0, State::InReview);
}

#[test]
fn a_login_that_gh_does_not_know_is_looked_for_once() {
    let h = Hub::new();
    h.ready();
    let other = checkout(&h.s, "other");
    ran(&other, &["remote", "set-url", "origin", "https://github.com/acme/other.git"]);
    let m = milestone(&h.s, &other);
    let t = done(&h.s, &m, &other);
    ran(&other, &["branch", "feat/z", &of(&t)]);
    close(&h.s, &m, "feat/z");
    set_land_as(&h.s, "acme=nobody", false).unwrap();
    let l = h.list();
    let why = Some("GitHub could not be asked: gh knows no login nobody on this machine (gh auth login)");
    assert_eq!(l.repos.iter().map(|r| r.out.as_deref()).collect::<Vec<_>>(), [why, why]);
    assert_eq!(h.read("asked").lines().count(), 1);
    // nor is what stays out asked about once for each
    h.file("repos_acme_other", &json!({ "full_name": "acme/other", "default_branch": "main", "private": true, "permissions": { "push": true } }).to_string());
    h.file("repos_acme_secret", &json!({ "full_name": "acme/secret" }).to_string());
    h.s.set_cfg("land_as", "acme=me acme/secret=no").unwrap();
    assert_eq!(h.list().repos.iter().filter(|r| r.login.is_some()).count(), 2);
    assert_eq!(h.read("asked").lines().filter(|l| l.ends_with("repos/acme/secret")).count(), 1);
}

#[test]
fn a_branch_whose_name_gh_would_change_is_asked_for_as_it_is() {
    let h = Hub::new();
    let m = h.ready();
    for (name, file) in [("repo-split", "repo-split"), ("owner/x", "owner_x"), ("branch", "branch"), ("a{owner}", "a%7Bowner%7D")] {
        ran(&h.r, &["branch", "-f", name, "feat/x"]);
        close(&h.s, &m, name);
        h.file(&format!("repos_acme_app_pulls_state_all_per_page_100_head_acme%3A{file}"), "[]");
        assert_eq!(h.stands(&m), note(State::Ready, "the branch is not there yet"), "{name}");
    }
}

#[test]
fn a_gh_that_does_not_answer_is_not_waited_for_and_not_asked_again() {
    let h = Hub::new();
    h.ready();
    let slow = GH.replace("[ -f down ]", "[ -f slow ] && sleep 20\n[ -f down ]");
    h.file("gh", &slow);
    h.file("slow", "");
    let hub = h.hub().within(std::time::Duration::from_millis(400));
    let t = std::time::Instant::now();
    let l = list(&h.s, None, false, Some(&hub), &|_, _| false).unwrap();
    assert_eq!(l.repos[0].out.as_deref(), Some("GitHub could not be asked: gh did not answer in time"));
    fs::remove_file(format!("{}/slow", h.dir)).unwrap();
    h.file("asked", "");
    let l = list(&h.s, None, false, Some(&hub), &|_, _| false).unwrap();
    assert_eq!((l.repos[0].out.as_deref(), h.read("asked").as_str()), (Some("GitHub could not be asked: gh did not answer in time"), ""));
    assert!(t.elapsed().as_secs() < 15);
}

#[test]
fn a_branch_is_asked_for_by_its_whole_name_whatever_is_in_it() {
    assert_eq!(kfk_land::in_an_address("feat/a#1&b=c?d%+é"), "feat/a%231%26b%3Dc%3Fd%25%2B%C3%A9");
}
