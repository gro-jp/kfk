use kfk_diwan::{curl_bin, curl_config, not_seen, notify, send, troubles, webhook_ok, There, Wait, WEBHOOK, WEBHOOK_LABEL};
use kfk_store::{Seat, Store};
use kfk_token::{FileVault, Vault};
use std::os::unix::fs::PermissionsExt;

const URL: &str = "https://hooks.slack.com/services/T0AB/B0CD/abcDEF123_-";

/// a seat whose node is to run
fn seat(s: &Store, name: &str) -> Seat {
    s.put_seat(name, if name == "cos" { "cos" } else { "orch" }, "opus", "high").unwrap();
    s.seat_state(name, "up").unwrap();
    s.seat(name).unwrap().unwrap()
}

/// a curl that keeps what it was started with and what it was given, and then does `then`
fn fake_curl(dir: &str, then: &str) -> String {
    let bin = format!("{dir}/curl");
    std::fs::write(&bin, format!("#!/bin/bash\necho \"$*\" > {dir}/curl.args\ncat > {dir}/curl.stdin\n{then}\n")).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

#[test]
fn only_a_webhook_of_slack_is_taken() {
    assert!(webhook_ok(URL));
    for other in ["", "https://hooks.slack.com/services/", "http://hooks.slack.com/services/T/B/x", "https://example.com/services/T/B/x", "https://hooks.slack.com.example.com/services/T/B/x", "https://hooks.slack.com/services/T/B/x?to=1", "https://hooks.slack.com/services/T/B/x\" -o /tmp/x", "https://hooks.slack.com/services/T/B/x y"] {
        assert!(!webhook_ok(other), "{other}");
    }
}

#[test]
fn what_is_wrong_with_the_fleet_is_told_by_its_seats() {
    let s = Store::temp();
    let (cos, o1, o2) = (seat(&s, "cos"), seat(&s, "o1"), seat(&s, "o2"));
    let t = 100_000.0;
    let all_up = [(cos.clone(), "up"), (o1.clone(), "up"), (o2.clone(), "stopped")];
    // nothing is wrong while every node that is to run is up
    assert!(troubles(&There::Yes, false, &all_up, t).is_empty());
    // The tmux session is gone, and with it every node that was to run: one line for the fleet, and none for each
    // node. Not while the fleet is held, which is its owner's doing, and not when no node was to run.
    let gone = [(cos.clone(), "down"), (o1.clone(), "down"), (o2.clone(), "stopped")];
    assert_eq!(troubles(&There::Gone, false, &gone, t), [("fleet".to_string(), "the fleet is down: its tmux session is gone, and its nodes with it (cos, o1). kfk up starts them again.".to_string())]);
    assert!(troubles(&There::Gone, true, &gone, t).is_empty() && troubles(&There::Yes, true, &gone, t).is_empty());
    assert!(troubles(&There::Gone, false, &[(o2.clone(), "stopped")], t).is_empty() && troubles(&There::Gone, false, &[], t).is_empty());
    // tmux shows no window of nodes that are at work: that is said, and neither that the fleet is down nor that they
    // are not running. What is wrong with the others is said beside it, where the session is there.
    let at_work = |seat: &Seat, pid: i64| Seat { pid: Some(pid), ..seat.clone() };
    let hidden = [(at_work(&cos, 71), "unknown"), (at_work(&o1, 72), "unknown"), (o2.clone(), "down")];
    let line = "tmux shows no window of cos (process 71), o1 (process 72), whose processes are alive; look whether this is the tmux the fleet is on (kfk config tmux_session, KFK_TMUX_SOCKET, PATH). diwan neither moves nor restarts what it does not see.";
    assert_eq!(troubles(&There::Gone, false, &hidden, t), [("tmux".to_string(), line.to_string())]);
    assert_eq!(troubles(&There::Yes, false, &hidden, t).iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["tmux", "node:o2"]);
    assert!(troubles(&There::Gone, true, &hidden, t).is_empty());
    assert!(not_seen(&[at_work(&o1, 72)]).starts_with("tmux shows no window of o1 (process 72), whose process is alive; look "));
    // and where tmux gives no answer nothing is known of any
    let late = There::Unasked("tmux did not answer within 10s".into());
    let line = "tmux did not answer within 10s, so whether the nodes are up is not known (cos, o1, o2). diwan starts and moves none of them until it does.";
    assert_eq!(troubles(&late, false, &hidden, t), [("silent".to_string(), line.to_string())]);
    assert!(troubles(&late, true, &hidden, t).is_empty() && troubles(&late, false, &[(o2.clone(), "stopped")], t).is_empty());
    // A node at a usage limit that no other account has room for: one line for all of them.
    let stuck = |seat: &Seat| Seat { stuck: Some(t - 60.0), ..seat.clone() };
    assert_eq!(troubles(&There::Yes, false, &[(stuck(&cos), "up"), (o1.clone(), "up"), (stuck(&o2), "up")], t), [("limit".to_string(), "at a usage limit, and no other account has room: cos, o2. kfk accounts says when one resets, or has to be signed in.".to_string())]);
    // A node that is to run and is not up: with how often diwan started it within the hour, where it did.
    let tried = Seat { restarts: vec![t - 4000.0, t - 900.0, t - 600.0, t - 300.0], ..o1.clone() };
    assert_eq!(
        troubles(&There::Yes, false, &[(cos.clone(), "up"), (tried, "dead"), (stuck(&o2), "down")], t),
        [
            ("node:o1".to_string(), "o1 is not running (dead), after 3 restart(s) within the hour. kfk status shows it; what was tried is in log/diwan.log of the data home.".to_string()),
            ("node:o2".to_string(), "o2 is not running (down), and diwan has not started it again. kfk status shows it; what was tried is in log/diwan.log of the data home.".to_string()),
        ]
    );
    // A node that waits for what only the owner can give: a dialog on its screen, or a sign-in. A usage limit on
    // its screen is diwan's to see to, and is said only when no account has room.
    let waits = |seat: &Seat, w: Wait| Seat { note: w.note().to_string(), ..seat.clone() };
    assert_eq!(
        troubles(&There::Yes, false, &[(waits(&cos, Wait::Trust), "up"), (waits(&o1, Wait::Login), "up"), (waits(&o2, Wait::Limit), "up")], t),
        [
            ("node:cos".to_string(), "cos cannot work: waiting for the owner: accept the folder trust dialog (kfk attach).".to_string()),
            ("node:o1".to_string(), "o1 cannot work: its account needs a new sign-in (kfk auth <slot>, then kfk swap).".to_string()),
        ]
    );
    assert_eq!(troubles(&There::Yes, false, &[(waits(&cos, Wait::Bypass), "up")], t)[0].1, "cos cannot work: waiting for the owner: accept bypass-permissions mode (kfk attach).");
}

#[test]
fn curl_is_given_the_webhook_and_the_line_on_its_standard_input() {
    let s = Store::temp();
    let text = "kfk: a \"quoted\" line\nand a second \\ one";
    let config = curl_config(URL, text);
    assert_eq!(config, format!("url = \"{URL}\"\nheader = \"Content-Type: application/json\"\ndata = \"{}\"\nmax-time = 10\nfail\nsilent\nshow-error\n", r#"{\"text\":\"kfk: a \\\"quoted\\\" line\\nand a second \\\\ one\"}"#));
    let read = |name: &str| std::fs::read_to_string(format!("{}/{name}", s.kh)).unwrap();
    // what curl is started with names no webhook: it reads it
    send(&fake_curl(&s.kh, "exit 0"), URL, text).unwrap();
    assert_eq!((read("curl.args").trim(), read("curl.stdin")), ("--config -", config));
    // An answer that is an error is said as curl said it, without the webhook.
    let e = send(&fake_curl(&s.kh, &format!("echo 'curl: (22) The requested URL returned error: 404 {URL}' >&2; exit 22")), URL, text).unwrap_err().to_string();
    assert_eq!(e, "curl: (22) The requested URL returned error: 404 <the webhook> (exit status: 22)");
    // a curl that is not there
    assert!(send(&format!("{}/none", s.kh), URL, text).unwrap_err().to_string().ends_with("/none could not be started: No such file or directory (os error 2)"));
    // the curl of the machine, unless a test names another
    std::env::remove_var("KFK_CURL");
    assert_eq!(curl_bin(), "curl");
    std::env::set_var("KFK_CURL", "/a/fake");
    assert_eq!(curl_bin(), "/a/fake");
    std::env::remove_var("KFK_CURL");
}

#[test]
fn a_trouble_that_lasts_is_said_once_where_the_owner_set_it() {
    let s = Store::temp();
    let v = FileVault(format!("{}/tok.json", s.kh));
    let read = |name: &str| std::fs::read_to_string(format!("{}/{name}", s.kh)).unwrap_or_default();
    let ok = fake_curl(&s.kh, "exit 0");
    let down = vec![("node:o1".to_string(), "o1 is not running (dead).".to_string())];
    let t = 100_000.0;
    // Nothing is wrong: nothing is said. A trouble is not said before it has lasted three minutes, round after
    // round: one that a round did not see has ended, and lasts from when it is seen again.
    assert_eq!(notify(&s, &v, &ok, &[], t - 400.0).unwrap(), None);
    assert_eq!((notify(&s, &v, &ok, &down, t - 300.0).unwrap(), notify(&s, &v, &ok, &[], t - 200.0).unwrap()), (None, None));
    assert_eq!((notify(&s, &v, &ok, &down, t).unwrap(), notify(&s, &v, &ok, &down, t + 150.0).unwrap()), (None, None));
    // Due, with no webhook kept: said in diwan's log, and tried again no sooner than five minutes later.
    let none = "notice not sent: no webhook is kept, or the token store cannot be read (kfk notify slack)";
    assert_eq!(notify(&s, &v, &ok, &down, t + 180.0).unwrap().as_deref(), Some(none));
    assert_eq!(notify(&s, &v, &ok, &down, t + 210.0).unwrap(), None);
    assert_eq!(read("curl.stdin"), "");
    // A webhook that answers with an error: the same.
    v.put(WEBHOOK, URL, WEBHOOK_LABEL).unwrap();
    let refused = fake_curl(&s.kh, "echo 'curl: (22) The requested URL returned error: 403' >&2; exit 22");
    assert_eq!(notify(&s, &v, &refused, &down, t + 480.0).unwrap().as_deref(), Some("notice not sent: curl: (22) The requested URL returned error: 403 (exit status: 22)"));
    assert!(s.events(None, &["notice"], 5).unwrap().is_empty());
    // Then it is said, with another trouble that is due in the same round, as one message; and it is on record.
    let ok = fake_curl(&s.kh, "exit 0");
    s.set_cfg("notice_after_s", "0").unwrap();
    let both = [down.clone(), vec![("limit".to_string(), "at a usage limit: cos.".to_string())]].concat();
    let said = "kfk: o1 is not running (dead).\nkfk: at a usage limit: cos.";
    assert_eq!(notify(&s, &v, &ok, &both, t + 780.0).unwrap(), Some(format!("said to the owner: {said}")));
    assert_eq!(read("curl.stdin"), curl_config(URL, said));
    assert_eq!(s.events(None, &["notice"], 5).unwrap().iter().map(|e| e.3.as_str()).collect::<Vec<_>>(), [said]);
    // Said once: not again while it lasts, in whatever round.
    std::fs::remove_file(format!("{}/curl.stdin", s.kh)).unwrap();
    assert_eq!((notify(&s, &v, &ok, &both, t + 810.0).unwrap(), notify(&s, &v, &ok, &both, t + 1200.0).unwrap()), (None, None));
    assert_eq!(read("curl.stdin"), "");
}
