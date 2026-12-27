mod common;
use common::*;
use kfk_web::act::*;

fn asked<'a>(host: Option<&'a str>, origin: Option<&'a str>) -> Asked<'a> {
    Asked { enabled: true, local: true, host, origin, scripted: true }
}

#[test]
fn a_ticket_is_changed_only_from_kfks_own_pages_on_this_machine() {
    for (host, origin) in [("127.0.0.1:7878", "http://127.0.0.1:7878"), ("localhost:7878", "http://localhost:7878"), ("[::1]:7878", "http://[::1]:7878"), ("localhost", "https://localhost")] {
        assert_eq!(admitted(&asked(Some(host), Some(origin))), Ok(()), "{host} {origin}");
    }
    // switched off, or listening on the network: no buttons, and no request is let through
    assert_eq!((offered(false, true), offered(true, false), offered(false, false), offered(true, true)), (Err(Refuse::Off), Err(Refuse::Network), Err(Refuse::Off), Ok(())));
    assert_eq!(admitted(&Asked { enabled: false, ..asked(Some("127.0.0.1:7878"), Some("http://127.0.0.1:7878")) }), Err(Refuse::Off));
    assert_eq!(admitted(&Asked { local: false, ..asked(Some("127.0.0.1:7878"), Some("http://127.0.0.1:7878")) }), Err(Refuse::Network));
    // a name that is not this machine (another site's name pointed at 127.0.0.1), or no name at all
    for host in [None, Some("kfk.example.com:7878"), Some("192.168.1.5:7878")] {
        assert_eq!(admitted(&asked(host, host.map(|_| "http://kfk.example.com:7878"))), Err(Refuse::Host), "{host:?}");
    }
    // not from the page it is sent to: no origin at all (a terminal may come without one; a button may not), an
    // origin that hides itself, another site, another port, another scheme of address
    for origin in [None, Some("null"), Some("https://evil.example"), Some("http://127.0.0.1:9999"), Some("http://localhost:7878"), Some("127.0.0.1:7878"), Some("ftp://127.0.0.1:7878")] {
        assert_eq!(admitted(&asked(Some("127.0.0.1:7878"), origin)), Err(Refuse::Origin), "{origin:?}");
    }
    // a plain form on another site can name any origin it likes only in theory; it cannot be the page script
    assert_eq!(admitted(&Asked { scripted: false, ..asked(Some("127.0.0.1:7878"), Some("http://127.0.0.1:7878")) }), Err(Refuse::Origin));
    let all = [Refuse::Off, Refuse::Network, Refuse::Host, Refuse::Origin];
    for (i, r) in all.iter().enumerate() {
        assert!(r.why().len() > 30 && all[i + 1..].iter().all(|o| o.why() != r.why()));
    }
}

#[test]
fn a_setting_has_reasons_of_its_own_and_its_listener_is_judged_before_its_switch() {
    use kfk_web::tune;
    // on a network address the command that turns the switch on would not help, so it is not what is said
    assert_eq!((tune::offered(true, true), tune::offered(false, true), tune::offered(true, false), tune::offered(false, false)), (Ok(()), Err(Refuse::Off), Err(Refuse::Network), Err(Refuse::Network)));
    let all = [Refuse::Off, Refuse::Network, Refuse::Host, Refuse::Origin];
    for (i, r) in all.iter().enumerate() {
        let why = tune::why(*r);
        assert!(why.len() > 30 && all[i + 1..].iter().all(|o| tune::why(*o) != why) && all.iter().all(|o| o.why() != why), "{why}");
    }
    assert!(tune::why(Refuse::Off).contains("(kfk config web_settings on)") && !tune::why(Refuse::Network).contains("kfk config"));
    // the reasons of the tickets name their own switch, and those of the settings theirs
    assert!(Refuse::Off.why().contains("web_actions") && !all.iter().any(|r| tune::why(*r).contains("web_actions") || tune::why(*r).contains("icket")));
}

#[test]
fn a_button_does_what_the_command_does() {
    let w = world();
    let paused = |label: &str| w.s.find(label).unwrap().paused;
    // nothing at work beneath it: pause holds it, resume lets it go
    assert_eq!(act(&w.s, "M-3", "pause").unwrap(), "M-3 paused");
    assert!(paused("M-3"));
    assert_eq!(act(&w.s, "m3", "resume").unwrap(), "M-3 resumed");
    assert!(!paused("M-3"));
    // an agent is at work under M-1: a plain pause changes nothing and says to choose
    assert!(act(&w.s, "M-1", "pause").unwrap().starts_with("Agents are working under M-1. Choose"));
    assert!(!paused("M-1"));
    assert_eq!(act(&w.s, "M-1", "pause-finish").unwrap(), "M-1 paused. One agent will finish its current attempt.");
    assert_eq!((paused("M-1"), w.s.task(w.kid).unwrap().status.as_str()), (true, "running"));
    act(&w.s, "M-1", "resume").unwrap();
    assert_eq!(act(&w.s, "M-1", "pause-stop").unwrap(), "M-1 paused. One agent stopped. Its attempt does not count.");
    assert_eq!((paused("M-1"), w.s.task(w.kid).unwrap().status.as_str(), w.s.runs_of(w.kid).unwrap()[0].status.as_str()), (true, "todo", "paused"));
    // a ticket under a paused one says what still holds it
    assert_eq!(act(&w.s, "T-1", "resume").unwrap(), "T-1 resumed, but M-1 above it is still paused (kfk task resume M-1)");
    assert_eq!(act(&w.s, "M-1", "delete").unwrap_err().to_string(), "no such action \"delete\"");
    assert_eq!(act(&w.s, "M-99", "pause").unwrap_err().to_string(), "no ticket M-99");
}

#[test]
fn the_pause_notice_accounts_for_each_attempt_and_any_remaining_processes() {
    let mut did = kfk_engine::Did {
        paused: true, at_work: vec![String::new(); 3], says: String::new(), started: 2, still_running: "123".into(),
    };
    let stopped = pause_notice("T-1", kfk_store::How::Stop, &did);
    assert!(stopped.contains("2 agents stopped") && stopped.contains("Pending attempts will wait (1).") && stopped.contains("123."));
    did.still_running.clear();
    let finishing = pause_notice("T-1", kfk_store::How::Finish, &did);
    assert_eq!(finishing, "T-1 paused. 3 agents will finish their current attempts.");
    // Japanese sentences are not joined with a space
    did.still_running = "123".into();
    let ja = kfk_web::i18n::Lang::Ja.with(|| pause_notice("T-1", kfk_store::How::Stop, &did));
    assert_eq!(ja, "T-1 を一時停止し、エージェント2件を停止しました。停止した試行は回数に含みません。開始前のエージェント1件は待機します。停止要求後もプロセス 123 が実行中です。");
}
