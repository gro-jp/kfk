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
const GH: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$*" >> asked
env | sed 's/=.*//' | sort -u > env
if [ "$1 $2" = "auth token" ]; then
  [ -f "token-$4" ] && cat "token-$4" && exit
  echo "no oauth token found for github.com account $4" >&2; exit 1
fi
[ -f down ] && { cat down >&2; exit 1; }
eval "at=\${$#}"
[ "$at" = user ] && at="user-$GH_TOKEN"
at=$(echo "$at" | tr '/?&=:' '_____')
[ -f "$at" ] && cat "$at" && exit
echo '{"message":"Not Found","status":"404"}'; echo "gh: Not Found (HTTP 404)" >&2; exit 1
"#;

impl Hub {
    /// with a checkout of acme/app, whose work is sent as `me`
    fn new() -> Hub {
        let s = Store::temp();
        let r = checkout(&s, "app");
        ran(&r, &["remote", "set-url", "--push", "origin", "https://github.com/acme/app.git"]);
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
        self.file("repos_acme_app_pulls_state_all_per_page_100_head_acme_feat_x", &json!(all).to_string());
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
    assert_eq!(h.stands(&m), note(State::Held, "the branch is there at 0123456, which is not the commit on record"));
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
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme_feat_y", "[]");
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::Ready, State::Ready));
    h.pulls(&[(7, "open", false, &h.sha("feat/x"), "main")]);
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::InReview, State::Ready), "(it lands with that one)");
    h.pulls(&[(7, "closed", false, &h.sha("feat/x"), "main")]);
    assert_eq!((h.stands(&m).0, h.stands(&m2).0), (State::Held, State::Held));
    assert_eq!(h.stands(&m2).1[1], "work of M-1 on it, which is not to land yet: T-1");
}

#[test]
fn a_repository_that_nothing_can_be_sent_to_says_why() {
    let h = Hub::new();
    let m = h.ready();
    let out = |why: &str| { assert_eq!(h.whole(), (None, Some(why.to_string()), vec![])); assert_eq!(h.stands(&m), ready()) };
    h.repo(json!({ "full_name": "acme/new" }));
    out(&format!("not sent: GitHub calls it acme/new now: git -C {} remote set-url --push origin https://github.com/acme/new.git", h.r));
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
    // a branch that has become what work lands on is no longer one to send work on
    h.at("main", &h.sha("main"));
    h.repo(json!({ "default_branch": "feat/x" }));
    assert_eq!(h.stands(&m), note(State::Held, "feat/x is the main branch there: work is not sent to it itself"));
    // what goes wrong about one row is said there
    h.repo(json!({}));
    h.file("repos_acme_app_pulls_state_all_per_page_100_head_acme_feat_x", "{");
    assert_eq!(h.stands(&m), (State::Held, vec!["GitHub could not be asked: gh answered with something that is not JSON".into()]));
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
