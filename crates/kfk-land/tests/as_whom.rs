//! as whom the work of a repository is to be sent to GitHub, and what stays out: the setting `land_as`
mod common;
use common::*;

/// a checkout whose work is sent to github.com
fn sent_to(s: &Store, name: &str, url: &str) -> String {
    let r = checkout(s, name);
    ran(&r, &["remote", "set-url", "--push", "origin", url]);
    ticket(s, "milestone", name, None, &r);
    r
}
fn on_hub(s: &Store, name: &str) -> String {
    sent_to(s, name, &format!("https://github.com/acme/{name}.git"))
}
fn is(l: &LandAs, name: &str) -> String {
    match l.of(name) {
        Sent::As(login) => format!("as {login}"),
        Sent::Out => "out".into(),
        Sent::Unnamed => "unnamed".into(),
    }
}
fn no(s: &Store, to: &str, in_session: bool) -> String {
    let before = s.cfg("land_as");
    let why = set_land_as(s, to, in_session).unwrap_err().to_string();
    assert_eq!(s.cfg("land_as"), before, "what is refused changes nothing");
    why
}

#[test]
fn a_repository_goes_before_its_owner_and_what_is_not_named_is_not_sent() {
    let l = LandAs::parse("  acme=work-login Acme/Secret=no\n me=Me me/app=other ").unwrap();
    let of = ["acme/app", "ACME/secret", "me/x", "me/App", "acme2/app", "ac/me", ""].map(|name| is(&l, name));
    assert_eq!(of, ["as work-login", "out", "as Me", "as other", "unnamed", "unnamed", "unnamed"]);
    assert_eq!(is(&LandAs::parse("").unwrap(), "acme/app"), "unnamed");
    assert_eq!(is(&LandAs::parse("acme=NO acme/app=me").unwrap(), "acme/b"), "out");
}

#[test]
fn what_is_not_understood_is_refused_with_what_is_wrong() {
    let why = |text: &str| LandAs::parse(text).unwrap_err().to_string();
    let how = "it takes owner=login, owner/name=login and owner/name=no, with a space between them";
    assert_eq!(why("acme"), format!("land_as: \"acme\" is not understood: {how}"));
    for bad in ["=me", "acme=", "acme/=me", "/app=me", "a/b/c=me", "acme=me,you=no", "https://github.com/acme/app=me", "acme==me", "a me=me", "acme=-me", "acme/..=me"] {
        assert!(why(bad).ends_with(how), "{bad}: {}", why(bad));
    }
    assert_eq!(why("acme/app=no Acme/App=me"), "land_as names acme/app twice");
}

#[test]
fn an_address_is_one_of_github_or_it_is_not_known_to_be() {
    for url in ["https://github.com/acme/app.git", "https://me:x%40y@GitHub.com/acme/app", "ssh://git@github.com:22/acme/app", "ssh://git@ssh.github.com:443/acme/app.git", "git@github.com:acme/app.git", "github.com:acme/app"] {
        assert!(on_github(url), "{url}");
    }
    for url in ["https://gitlab.com/acme/app", "https://github.com.evil.example/acme/app", "https://github.com@evil.example/acme/app", "git@github-work:acme/app.git", "/code/github.com/acme/app", "github.com/acme/app", "file://github.com/acme/app", ""] {
        assert!(!on_github(url), "{url}");
    }
}

#[test]
fn setting_it_says_what_it_means_for_every_repository_and_refuses_a_name_that_is_none_of_them() {
    let s = Store::temp();
    assert_eq!(no(&s, "acme=me", false), "land_as names acme, and kfk knows no repository on github.com yet: it knows those that a ticket names");
    for name in ["app", "secret-api", "web"] {
        on_hub(&s, name);
    }
    sent_to(&s, "other", "https://gitlab.com/there/other");
    ticket(&s, "", "in no repository", None, &s.kh);
    ticket(&s, "", "in a directory that is gone", None, "/nonexistent/kfk-test");
    // (a second checkout of one that is there already)
    sent_to(&s, "app2", "git@github.com:Acme/App.git");
    assert_eq!(set_land_as(&s, " acme=me  acme/secret-api=no ", false).unwrap(), ["  acme/app         sent as me", "  acme/secret-api  stays out", "  acme/web         sent as me"]);
    assert_eq!(s.cfg("land_as"), "acme=me  acme/secret-api=no");
    let known = "acme/app, acme/secret-api, acme/web";
    assert_eq!(no(&s, "acme=me acme/secert-api=no", false), format!("land_as names acme/secert-api, which is no repository that kfk knows: {known}"));
    assert_eq!(no(&s, "there=me", false), format!("land_as names there, which is no owner of a repository that kfk knows: {known}"));
    assert_eq!(no(&s, "acme", false), LandAs::parse("acme").unwrap_err().to_string());
    assert_eq!(set_land_as(&s, "acme/web=me", false).unwrap()[..2], ["  acme/app         not named, so not sent", "  acme/secret-api  not named, so not sent"]);
    assert!(set_land_as(&s, "", false).unwrap().iter().all(|l| l.ends_with("not named, so not sent")));
}

#[test]
fn a_session_can_keep_more_out_and_let_nothing_go() {
    let s = Store::temp();
    for name in ["app", "secret"] {
        on_hub(&s, name);
    }
    let owners = |what: &str| format!("{what}: as whom work is sent is for its owner to say, in a terminal of their own (what keeps a repository out is taken from anyone)");
    assert_eq!(no(&s, "acme=me", true), owners("acme would be sent as me"));
    set_land_as(&s, "acme=me acme/secret=no", false).unwrap();
    assert_eq!(no(&s, "acme=me", true), owners("acme/secret would be sent as me"));
    assert_eq!(no(&s, "acme=you acme/secret=no", true), owners("acme would be sent as you"));
    set_land_as(&s, "acme=me acme/secret=no acme/app=no", true).unwrap();
    set_land_as(&s, "acme=no", true).unwrap();
    // what was written by hand and is not understood lets nothing go, so anything is more than that
    fs::write(kfk_store::settings::settings_path(&s.kh), "{\"land_as\": \"acme:me\"}").unwrap();
    let s = Store::open(&s.kh).unwrap();
    assert_eq!(no(&s, "acme=me", true), owners("acme would be sent as me"));
    set_land_as(&s, "", true).unwrap();
}

#[test]
fn the_list_says_of_each_repository_as_whom_it_would_be_sent() {
    let s = Store::temp();
    let r = on_hub(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    let first = || (said(&all(&s)).lines().next().unwrap().to_string(), all(&s).repos[0].login.clone(), all(&s).repos[0].out.clone());
    let plain = format!("{r} -> acme/app (main as fetched 0s ago)");
    assert_eq!(first(), (plain.clone(), None, None), "nothing is said where it is not set");
    set_land_as(&s, "acme=me", false).unwrap();
    assert_eq!(first(), (format!("{plain}, sent as me"), Some("me".into()), None));
    let out = |why: &str| assert_eq!(first(), (format!("{plain}, {why}"), None, Some(why.to_string())));
    set_land_as(&s, "acme/app=no", false).unwrap();
    out("stays out");
    ran(&r, &["remote", "set-url", "--push", "origin", "git@work:acme/app.git"]);
    out("not on github.com, so not sent");
    ran(&r, &["remote", "set-url", "--push", "origin", "https://github.com/acme/other"]);
    assert_eq!(first().2.unwrap(), "not named, so not sent");
    s.set_cfg("land_as", "acme").unwrap();
    let why = LandAs::parse("acme").unwrap_err();
    assert_eq!(first(), (plain.clone(), None, Some(format!("not sent: {why}"))));
    assert_eq!(said(&all(&s)).lines().nth(1).unwrap(), format!("             not sent: {why}"));
}
