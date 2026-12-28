#![allow(dead_code, unused_imports)]
pub use kfk_engine::{branch_of, branch_on_record, git, workdir};
pub use kfk_land::*;
pub use kfk_store::{How, Store, Task};
pub use std::fs;
use std::sync::Once;

/// git without a configuration of the machine's, and one that knows who commits
fn alone() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (name, value) in [("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1"), ("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@t"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@t")] {
            std::env::set_var(name, value);
        }
    });
}
pub fn ran(at: &str, args: &[&str]) -> String {
    let (ok, said) = git(at, args);
    assert!(ok, "git {args:?} in {at}: {said}");
    said
}
pub fn commit(at: &str, file: &str, text: &str, subject: &str) {
    fs::write(format!("{at}/{file}"), text).unwrap();
    ran(at, &["add", "-A"]);
    ran(at, &["commit", "-q", "-m", subject]);
}
pub fn short(at: &str, rev: &str) -> String {
    ran(at, &["rev-parse", rev])[..7].to_string()
}
/// a checkout on `main` with an `origin` that has it
pub fn checkout(s: &Store, name: &str) -> String {
    alone();
    let (r, o) = (format!("{}/{name}", s.kh), format!("{}/acme/{name}.git", s.kh));
    fs::create_dir_all(&r).unwrap();
    ran(&r, &["init", "-q", "-b", "main"]);
    commit(&r, "README", "x", "first");
    ran(&r, &["clone", "-q", "--bare", &r, &o]);
    ran(&r, &["remote", "add", "origin", &o]);
    ran(&r, &["fetch", "-q", "origin"]);
    fs::canonicalize(&r).unwrap().to_str().unwrap().to_string()
}
pub fn push(r: &str) {
    ran(r, &["push", "-q", "origin", "main"]);
}
pub fn ticket(s: &Store, kind: &str, title: &str, parent: Option<i64>, repo: &str) -> Task {
    s.task(s.add_task(&Task { title: title.into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), kind: kind.into(), class: "impl".into(), parent, repo: repo.into(), ..Default::default() }).unwrap()).unwrap()
}
pub fn milestone(s: &Store, repo: &str) -> Task {
    ticket(s, "milestone", "invoices", None, repo)
}
/// a task that is done, with a commit on its own branch, which begins at what is checked out
pub fn done(s: &Store, m: &Task, repo: &str) -> Task {
    let t = ticket(s, "", "part", Some(m.id), repo);
    let at = workdir(s, &t).unwrap();
    commit(&at, &format!("{}.txt", t.label), "its own", &format!("work of {}", t.label));
    s.set_status(t.id, "done", None).unwrap();
    s.task(t.id).unwrap()
}
pub fn of(t: &Task) -> String {
    branch_of(t, 0)
}
/// A worktree on a branch to integrate on, which begins at `from`.
pub fn integrate(s: &Store, repo: &str, branch: &str, from: &str) -> String {
    let at = format!("{}/on-{}", s.kh, branch.replace('/', "-"));
    ran(repo, &["worktree", "add", "-q", "--no-track", "-b", branch, &at, from]);
    at
}
pub fn merge(at: &str, what: &str) {
    ran(at, &["merge", "-q", "--no-edit", "--no-ff", what]);
}
pub fn squash(at: &str, what: &str, subject: &str) {
    ran(at, &["merge", "-q", "--squash", what]);
    ran(at, &["commit", "-q", "-m", subject]);
}
/// the branch is on record, and the milestone is closed after that
pub fn close(s: &Store, m: &Task, branch: &str) {
    branch_on_record(s, m, branch, None).unwrap();
    s.set_status(m.id, "done", None).unwrap();
}
pub fn all(s: &Store) -> List {
    list(s, None, false, None, &|_, _| false).unwrap()
}
pub fn one(s: &Store, m: &Task) -> List {
    list(s, Some(&s.task(m.id).unwrap()), false, None, &|_, _| false).unwrap()
}
/// how a milestone stands, and what is said of it; the same whether it is asked for by name or with all
pub fn stands(s: &Store, m: &Task) -> (State, Vec<String>) {
    let of = |l: List| l.repos.into_iter().flat_map(|r| r.rows).find(|r| r.milestone == m.label).map(|r| (r.state, r.notes)).unwrap();
    let (named, among) = (of(one(s, m)), of(all(s)));
    assert_eq!(named, among);
    named
}
pub fn ready() -> (State, Vec<String>) {
    (State::Ready, vec![])
}
pub fn held(why: &str) -> (State, Vec<String>) {
    (State::Held, vec![why.to_string()])
}
/// what is printed, at the time of the last fetch
pub fn said(l: &List) -> String {
    l.lines(l.repos.first().and_then(|r| r.fetched).unwrap_or_else(kfk_util::now)).join("\n")
}
pub const YOURS: &str = "kfk sends nothing: the push, the pull request and the merge are yours.";
/// an agent worked on it until now
pub fn attempted(s: &Store, t: &Task) {
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,ended) values(?1,1,0,'m','e','pass',?2,?3)", (t.id, t.created, kfk_util::now())).unwrap();
}
/// git notes whole seconds
pub fn a_second_later() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}
/// what is integrated by a copy of its commit, and what git does where that does not fit
pub fn pick(at: &str, what: &str) {
    ran(at, &["cherry-pick", what]);
}
/// a branch of somebody else's that was fetched and is checked out: `theirs`, with one commit
pub fn a_colleagues(s: &Store, r: &str) {
    let at = format!("{}/colleague", s.kh);
    ran(r, &["clone", "-q", &format!("{}/acme/app.git", s.kh), &at]);
    ran(&at, &["checkout", "-q", "-b", "theirs"]);
    commit(&at, "theirs.txt", "x", "a colleague's");
    ran(&at, &["push", "-q", "origin", "theirs"]);
    ran(r, &["fetch", "-q", "origin"]);
    ran(r, &["checkout", "-q", "theirs"]);
}
/// a commit of the owner's own, on a branch that is checked out where tasks begin
pub fn private(r: &str, text: &str) {
    ran(r, &["checkout", "-q", "-b", "wip"]);
    commit(r, "own.txt", text, "the owner's, not sent");
}
/// what no ticket made, named
pub fn nobody(r: &str, revs: &[&str]) -> (State, Vec<String>) {
    let named = revs.iter().map(|rev| ran(r, &["log", "-1", "--format=%h %s", rev])).collect::<Vec<_>>().join(", ");
    held(&format!("{} commit{} on it that none of its tasks made: {named}", revs.len(), if revs.len() == 1 { "" } else { "s" }))
}
pub fn lacks(r: &str, tasks: &str, branch: &str) -> (State, Vec<String>) {
    held(&format!("the work of {tasks} is neither on it nor in main: merge it, then kfk task branch M-1 {branch} --repo {r}"))
}
