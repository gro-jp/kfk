//! the tmux command behind one web terminal

/// a node name that is safe inside a tmux target: `cos`, `o3`
pub fn seat_ok(seat: &str) -> bool {
    !seat.is_empty() && seat.len() <= 16 && seat.chars().all(|c| c.is_ascii_alphanumeric())
}

/// a tmux client with a session of its own in the fleet's group: it shares the fleet's windows, but which window
/// it shows, its mouse setting and its status line are its own, so `kfk attach` is not disturbed. (The size is
/// the window's: a node has one screen, at the size of whoever was active on it last.)
///
/// The terminal shows its node or nothing. The session is made apart from any client, is given the node's window,
/// and only then is the client attached to it: where the window is not there (the node was stopped in that
/// moment) tmux gives up the rest of the list and the client ends, and the session, which nothing is attached to,
/// goes with the list. A client attached first would stay, on another node's window, and type into it.
///
/// (A session that held the node's window alone, linked in, would have no other node to show. But tmux makes no
/// session without a window of its own, so its server would open a terminal for every web terminal. Opening one is
/// where macOS can hang the process that asks (`Pty::spawn`), and that process would be the fleet's tmux server.)
pub fn attach_args(socket: Option<&str>, session: &str, seat: &str, id: &str) -> Vec<String> {
    let own = format!("{session}-web-{id}");
    // `=name:` is that session, and no other whose name begins alike
    let (it, window, client) = (format!("={own}:"), format!("={own}:={seat}"), format!("={own}"));
    // The hook below names the session that it ends. Without a name tmux ends the one that was used last, and with
    // several terminals open that is another node's: that one ends, and this one stays and shows the next node.
    // (tmux reads this text as a command line of its own, so the name stands in quotes.)
    let end = format!("kill-session -t '{}'", client.replace('\'', r"'\''"));
    let mut a: Vec<String> = socket.map(|s| vec!["-L".into(), s.into()]).unwrap_or_default();
    let parts = [
        vec!["new-session", "-d", "-t", session, "-s", &own],
        vec!["set-option", "-t", &it, "destroy-unattached", "on"],
        // whatever the owner's tmux configuration does with a client whose session ends, this one ends with it
        vec!["set-option", "-t", &it, "detach-on-destroy", "on"],
        vec!["set-option", "-t", &it, "mouse", "on"],
        vec!["set-option", "-t", &it, "status", "off"],
        // tmux names the window that the terminal shows, under a mark of kfk's own, and the web view ends the terminal
        // at another name (`Shown`)
        vec!["set-option", "-t", &it, "set-titles", "on"],
        vec!["set-option", "-t", &it, "set-titles-string", "kfk:#{window_name}"],
        vec!["select-window", "-t", &window],
        // from here on the session shows this node only: if its window goes (the node is stopped) or the viewer
        // switches windows, the terminal ends instead of quietly typing into another node. (A viewer who takes it to
        // another session, with the tmux keys for that, takes it out of reach of this hook and of the titles.)
        vec!["set-hook", "-t", &it, "session-window-changed", &end],
        vec!["attach-session", "-t", &client],
    ];
    for (n, part) in parts.into_iter().enumerate() {
        if n > 0 {
            a.push(";".into());
        }
        a.extend(part.into_iter().map(String::from));
    }
    a
}
