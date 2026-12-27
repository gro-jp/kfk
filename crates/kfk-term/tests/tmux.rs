//! the tmux command of a web terminal, against a real tmux on a server of its own: what a terminal shows, what it
//! leaves behind, and that it ends where it cannot show its node
use kfk_term::{attach_args, Pty};
use std::io::{Read, Write};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A tmux server of its own, as the end-to-end test has one, with a fleet in it: the session `fleet` with a window
/// for `cos` and one for `o1`. Each runs `cat`, so that what is typed into a window stays on its screen.
struct Fleet {
    socket: String,
    /// the socket's file: tmux leaves it where it is when its server ends
    file: String,
    conf: std::path::PathBuf,
}

impl Fleet {
    /// `conf` is the tmux configuration that the server starts with: the owner's own is kept out of the test
    fn new(conf: &str) -> Fleet {
        let name = format!("kfk-term-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let mut f = Fleet { conf: std::env::temp_dir().join(format!("{name}.conf")), socket: name, file: String::new() };
        std::fs::write(&f.conf, conf).unwrap();
        f.tmux(&["-f", f.conf.to_str().unwrap(), "new-session", "-d", "-s", "fleet", "-n", "cos", "-x", "200", "-y", "50", "cat"]);
        f.tmux(&["new-window", "-d", "-t", "=fleet:", "-n", "o1", "cat"]);
        assert_eq!(f.sizes(), "cos 200x50\no1 200x50", "tmux is needed for this test: kfk runs its nodes in it");
        f.file = f.tmux(&["display-message", "-p", "#{socket_path}"]);
        assert!(f.file.ends_with(&format!("/{}", f.socket)), "{}", f.file);
        f
    }
    fn tmux(&self, args: &[&str]) -> String {
        let out = Command::new("tmux").args(["-L", &self.socket]).args(args).env_remove("TMUX").output().expect("tmux is needed for this test: kfk runs its nodes in it");
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).trim_end().to_string()
    }
    /// the fleet's windows, each with its size
    fn sizes(&self) -> String {
        self.tmux(&["list-windows", "-t", "=fleet:", "-F", "#{window_name} #{window_width}x#{window_height}"])
    }
    fn sessions(&self) -> String {
        self.tmux(&["list-sessions", "-F", "#{session_name}"])
    }
    /// who is attached, each with its session and the window it shows
    fn clients(&self) -> String {
        self.tmux(&["list-clients", "-F", "#{session_name} #{window_name}"])
    }
    fn screen(&self, seat: &str) -> String {
        self.tmux(&["capture-pane", "-p", "-t", &format!("=fleet:={seat}")])
    }
    /// an option of a session, or its hooks (`name` empty), as tmux prints them: nothing where it has none of its own
    fn own(&self, session: &str, show: &str, name: &str) -> String {
        let at = format!("={session}:");
        self.tmux(&[&[show, "-t", &at][..], if name.is_empty() { &[] } else { std::slice::from_ref(&name) }].concat())
    }
}

impl Drop for Fleet {
    fn drop(&mut self) {
        self.tmux(&["kill-server"]);
        let _ = std::fs::remove_file(&self.file);
        let _ = std::fs::remove_file(&self.conf);
    }
}

/// A terminal as the web view opens one: the command of `attach_args` on a terminal of its own, 100 by 30.
struct Viewer {
    pty: Pty,
    ended: Arc<AtomicBool>,
}

impl Viewer {
    fn open(f: &Fleet, seat: &str, id: &str) -> Viewer {
        let pty = Pty::spawn("tmux", &attach_args(Some(&f.socket), "fleet", seat, id), 100, 30).unwrap();
        let (mut from, ended) = (pty.reader().unwrap(), Arc::new(AtomicBool::new(false)));
        let seen = ended.clone();
        std::thread::spawn(move || {
            let mut b = [0u8; 4096];
            while matches!(from.read(&mut b), Ok(n) if n > 0) {}
            seen.store(true, Ordering::SeqCst);
        });
        Viewer { pty, ended }
    }
    /// keys, as the browser sends them; a terminal that has ended takes none
    fn types(&self, text: &str) {
        let _ = self.pty.writer().unwrap().write_all(text.as_bytes());
    }
    /// its tmux client is gone: the web view's socket closes then
    fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }
}

fn until(what: &str, held: impl Fn() -> bool) {
    let by = Instant::now() + Duration::from_secs(10);
    while !held() {
        assert!(Instant::now() < by, "waited ten seconds for: {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn a_terminal_shows_its_node_and_types_into_no_other() {
    let f = Fleet::new("");
    let v = Viewer::open(&f, "o1", "1");
    until("the terminal shows o1", || f.clients() == "fleet-web-1 o1");
    v.types("typed-into-o1\r");
    until("what is typed reaches o1", || f.screen("o1").contains("typed-into-o1"));
    assert!(!f.screen("cos").contains("typed-into-o1"));
    // its mouse, its status line and what ends it are its own session's, and the fleet's session keeps its own
    for (name, set) in [("mouse", "mouse on"), ("status", "status off"), ("destroy-unattached", "destroy-unattached on"), ("detach-on-destroy", "detach-on-destroy on")] {
        assert_eq!((f.own("fleet-web-1", "show-options", name), f.own("fleet", "show-options", name)), (set.to_string(), String::new()), "{name}");
    }
    assert_eq!((f.own("fleet-web-1", "show-hooks", ""), f.own("fleet", "show-hooks", "")), ("session-window-changed[0] kill-session".to_string(), String::new()));
    // its node's window has its size, and the other node's window is as it was
    assert_eq!(f.sizes(), "cos 200x50\no1 100x30");
    // a second terminal, closed as the web view closes one (its tmux client is ended): its session goes with it
    let w = Viewer::open(&f, "cos", "1b");
    until("the second terminal shows cos", || f.clients().contains("fleet-web-1b cos"));
    drop(w);
    until("the second terminal's session is gone", || f.sessions() == "fleet\nfleet-web-1");
    // one terminal, one node: a viewer that goes to another window ends
    f.tmux(&["select-window", "-t", "=fleet-web-1:=cos"]);
    until("the terminal ends", || v.ended());
    until("its session is gone", || f.sessions() == "fleet");
}

#[test]
fn a_terminal_whose_node_is_gone_as_it_opens_ends_and_leaves_nothing() {
    let f = Fleet::new("");
    // o9 has no window: the node was stopped between the web view's look at it and tmux's
    let v = Viewer::open(&f, "o9", "2");
    v.types("typed-into-nothing\r");
    until("the terminal ends", || v.ended());
    until("its session is gone", || f.sessions() == "fleet");
    // (A client that is attached first stays: on the window the fleet's session shows, cos, which takes its size,
    // and with what is typed.)
    assert_eq!((f.clients(), f.sizes()), (String::new(), "cos 200x50\no1 200x50".to_string()));
    assert!(!f.screen("cos").contains("typed-into-nothing") && !f.screen("o1").contains("typed-into-nothing"));
}

#[test]
fn a_terminal_ends_with_its_node_whatever_tmux_is_told_to_do_with_a_client_whose_session_ends() {
    // With this line in the owner's configuration tmux moves such a client to another session. For a terminal that
    // is the fleet's own session, on the window that it shows: what is typed would go to that node.
    let f = Fleet::new("set-option -g detach-on-destroy off\n");
    let v = Viewer::open(&f, "o1", "3");
    until("the terminal shows o1", || f.clients() == "fleet-web-3 o1");
    f.tmux(&["kill-window", "-t", "=fleet:=o1"]);
    until("the terminal ends", || v.ended());
    v.types("typed-after-the-end\r");
    until("its session is gone", || f.sessions() == "fleet");
    assert_eq!(f.clients(), "");
    assert!(!f.screen("cos").contains("typed-after-the-end"));
}

#[test]
fn a_terminal_stays_through_a_restart_in_place_and_ends_when_the_node_is_stopped() {
    let f = Fleet::new("");
    let v = Viewer::open(&f, "o1", "4");
    until("the terminal shows o1", || f.clients() == "fleet-web-4 o1");
    // how diwan starts a node again where its window is there: the window stays, what runs in it is new
    f.tmux(&["respawn-window", "-k", "-t", "=fleet:=o1", "cat"]);
    v.types("typed-after-the-restart\r");
    until("the terminal types into what runs there now", || f.screen("o1").contains("typed-after-the-restart"));
    assert!(!v.ended());
    assert_eq!(f.clients(), "fleet-web-4 o1");
    // how a node is stopped: its window goes
    f.tmux(&["kill-window", "-t", "=fleet:=o1"]);
    until("the terminal ends", || v.ended());
    until("its session is gone", || f.sessions() == "fleet");
}
