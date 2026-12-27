use kfk_term::{attach_args, resize, seat_ok, size};

#[test]
fn a_resize_is_a_small_json_object() {
    assert_eq!(resize(r#"{"cols":100,"rows":40}"#), Some((100, 40)));
    for junk in ["", "hello", "{}", r#"{"cols":100}"#, r#"{"cols":"a","rows":2}"#, r#"{"cols":-1,"rows":2}"#, "[1,2]"] {
        assert_eq!(resize(junk), None, "{junk}");
    }
}

#[test]
fn sizes_are_kept_sensible() {
    assert_eq!(size(None, None), (120, 32));
    // (never fewer than 80 columns and 24 rows: the node would keep them)
    assert_eq!((size(Some(1), Some(1)), size(Some(79), Some(40)), size(Some(100), Some(23))), ((80, 24), (80, 40), (100, 24)));
    assert_eq!(size(Some(99999), Some(99999)), (500, 300));
    assert_eq!(resize(r#"{"cols":100000,"rows":0}"#), Some((500, 24)));
}

#[test]
fn only_plain_node_names_reach_tmux() {
    assert!(seat_ok("cos") && seat_ok("o12"));
    for bad in ["", "o1;kill-server", "a b", "../x", "o1:0", "=cos", "abcdefghijklmnopq"] {
        assert!(!seat_ok(bad), "{bad}");
    }
}

#[test]
fn the_client_gets_its_own_session_in_the_fleets_group() {
    let a = attach_args(None, "kfk", "o1", "7");
    // made apart from any client, given the node's window, and attached last; every option and the hook name the
    // session itself
    assert_eq!(a.join(" "), "new-session -d -t kfk -s kfk-web-7 ; set-option -t =kfk-web-7: destroy-unattached on ; set-option -t =kfk-web-7: detach-on-destroy on ; set-option -t =kfk-web-7: mouse on ; set-option -t =kfk-web-7: status off ; set-option -t =kfk-web-7: set-titles on ; set-option -t =kfk-web-7: set-titles-string kfk:#{window_name} ; select-window -t =kfk-web-7:=o1 ; set-hook -t =kfk-web-7: session-window-changed kill-session -t '=kfk-web-7' ; attach-session -t =kfk-web-7");
    let b = attach_args(Some("sock"), "fleet", "cos", "x");
    assert_eq!(b[..2], ["-L", "sock"]);
    assert!(b.join(" ").contains("new-session -d -t fleet -s fleet-web-x ;") && b.contains(&"=fleet-web-x:=cos".to_string()));
    assert_eq!(b[b.len() - 3..], ["attach-session", "-t", "=fleet-web-x"]);
    // the socket's name is a name, whatever it is: the list begins after it
    assert_eq!(attach_args(Some("new-session"), "kfk", "o1", "7")[..3], ["-L", "new-session", "new-session"]);
}
