//! the tmux command of a web terminal, against a real tmux on a server of its own: what a terminal shows, what it
//! leaves behind, and that it ends where it cannot show its node
use kfk_term::{attach_args, Pty, Shown};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// One fleet at a time: where several processes open terminals at once, macOS can refuse one, or leave the process
/// that asks hanging in the kernel (`Pty::spawn` says more), and here that would be a tmux server of this test.
static TURN: Mutex<()> = Mutex::new(());

const NEEDED: &str = "tmux is needed for this test: kfk runs its nodes in it";

/// A tmux server of its own, as the end-to-end test has one, with a fleet in it: the session `fleet` with a window
/// for `cos` and one for `o1`. Each runs `cat`, so that what is typed into a window stays on its screen.
struct Fleet {
    socket: String,
    conf: std::path::PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Fleet {
    /// `conf` is the tmux configuration that the server starts with: the owner's own is kept out of the test
    fn new(conf: &str) -> Fleet {
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = format!("kfk-term-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let f = Fleet { conf: std::env::temp_dir().join(format!("{name}.conf")), socket: name, _turn: turn };
        std::fs::write(&f.conf, conf).unwrap();
        let said = f.tmux(&["-f", f.conf.to_str().unwrap(), "new-session", "-d", "-s", "fleet", "-n", "cos", "-x", "200", "-y", "50", "cat"]);
        let said = said + &f.tmux(&["new-window", "-d", "-t", "=fleet:", "-n", "o1", "cat"]);
        assert_eq!((said.as_str(), f.sizes().as_str()), ("", "cos 200x50\no1 200x50"), "{NEEDED}");
        assert!(f.file().exists(), "the server's socket is at {:?}", f.file());
        f
    }
    /// the server's socket, which tmux leaves where it is when the server ends
    fn file(&self) -> std::path::PathBuf {
        let tmp = std::env::var("TMUX_TMPDIR").unwrap_or_else(|_| "/tmp".into());
        std::path::Path::new(&tmp).join(format!("tmux-{}/{}", unsafe { libc::getuid() }, self.socket))
    }
    /// what tmux answers, or nothing where it does not answer within ten seconds
    fn ask(&self, args: &[&str]) -> Option<String> {
        let mut c = Command::new("tmux");
        c.args(["-L", &self.socket]).args(args).env_remove("TMUX").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let (mut child, by) = (c.spawn().expect(NEEDED), Instant::now() + Duration::from_secs(10));
        while child.try_wait().unwrap().is_none() {
            if Instant::now() > by {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        let out = child.wait_with_output().unwrap();
        Some(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).trim_end().to_string())
    }
    fn tmux(&self, args: &[&str]) -> String {
        self.ask(args).unwrap_or_else(|| panic!("tmux did not answer within ten seconds: {args:?}"))
    }
    /// the fleet's windows in their order, each with its size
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
        if self.ask(&["kill-server"]).is_none() {
            // (it hangs: its command line has the name of its socket, which no other has)
            let _ = Command::new("pkill").args(["-KILL", "-f", &self.socket]).env("LC_ALL", "C").status();
        }
        let _ = std::fs::remove_file(self.file());
        let _ = std::fs::remove_file(&self.conf);
    }
}

/// A terminal as the web view opens one: the command of `attach_args` on a terminal of its own, 100 by 30, and what
/// it sends passed on as long as it shows its node (the bridge of the web view, `ws.rs`, does the same).
struct Viewer {
    pty: Pty,
    passed: Arc<Mutex<Vec<u8>>>,
    ended: Arc<AtomicBool>,
}

impl Viewer {
    fn open(f: &Fleet, seat: &str, id: &str) -> Viewer {
        Viewer::of("fleet", f, seat, id)
    }
    fn of(session: &str, f: &Fleet, seat: &str, id: &str) -> Viewer {
        let pty = Pty::spawn("tmux", &attach_args(Some(&f.socket), session, seat, id), 100, 30).unwrap();
        let mut from = pty.reader().unwrap();
        let v = Viewer { pty, passed: Arc::default(), ended: Arc::default() };
        let (passed, ended, mut shown) = (v.passed.clone(), v.ended.clone(), Shown::new(seat));
        std::thread::spawn(move || {
            let mut b = [0u8; 4096];
            while let Ok(n @ 1..) = from.read(&mut b) {
                if !shown.its_node(&b[..n]) {
                    break;
                }
                passed.lock().unwrap().extend_from_slice(&b[..n]);
            }
            ended.store(true, Ordering::SeqCst);
        });
        v
    }
    /// keys, as the browser sends them; a terminal that has ended takes none
    fn types(&self, text: &str) {
        let _ = self.pty.writer().unwrap().write_all(text.as_bytes());
    }
    /// the browser was sent this text
    fn was_sent(&self, text: &str) -> bool {
        String::from_utf8_lossy(&self.passed.lock().unwrap()).contains(text)
    }
    /// its tmux client is gone, or shows another window: the web view closes the terminal then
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
    until("what is typed reaches o1 and comes back", || f.screen("o1").contains("typed-into-o1") && v.was_sent("typed-into-o1"));
    assert!(!f.screen("cos").contains("typed-into-o1") && !v.ended());
    // its mouse, its status line, its title and what ends it are its own session's, and the fleet's session keeps its own
    let sets = [("mouse", "mouse on"), ("status", "status off"), ("destroy-unattached", "destroy-unattached on"), ("detach-on-destroy", "detach-on-destroy on"), ("set-titles", "set-titles on")];
    for (name, set) in sets {
        assert_eq!((f.own("fleet-web-1", "show-options", name), f.own("fleet", "show-options", name)), (set.to_string(), String::new()), "{name}");
    }
    assert_eq!((f.own("fleet-web-1", "show-hooks", ""), f.own("fleet", "show-hooks", "")), ("session-window-changed[0] kill-session -t =fleet-web-1".to_string(), String::new()));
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
fn a_terminal_ends_where_another_window_comes_to_its_nodes_place_and_is_sent_nothing_of_it() {
    let f = Fleet::new("");
    f.tmux(&["send-keys", "-t", "=fleet:=cos", "-l", "only-on-cos"]);
    until("cos shows its text", || f.screen("cos").contains("only-on-cos"));
    let v = Viewer::open(&f, "o1", "3");
    until("the terminal shows o1", || f.clients() == "fleet-web-3 o1");
    // what runs in the node gives itself a title, as Claude Code does: tmux does not pass it on
    f.tmux(&["respawn-window", "-k", "-t", "=fleet:=o1", "printf '\\033]0;a title of its own\\007'; echo drawn-after-it; exec cat"]);
    until("the terminal shows what runs there now", || v.was_sent("drawn-after-it"));
    assert!(!v.ended() && !v.was_sent("a title of its own"));
    // tmux's window menu offers this to whoever is on the fleet's session. The terminal's session keeps to the
    // place, not to the window: it shows cos from here on, and no hook says so.
    f.tmux(&["swap-window", "-d", "-s", "=fleet:=cos", "-t", "=fleet:=o1"]);
    until("the terminal ends", || v.ended());
    assert_eq!(f.clients(), "fleet-web-3 cos", "tmux itself would go on");
    assert!(!v.was_sent("only-on-cos"));
    drop(v);
    until("its session is gone", || f.sessions() == "fleet");
}

#[test]
fn a_terminal_ends_with_its_node_whatever_tmux_is_told_to_do_with_a_client_whose_session_ends() {
    // With this line in the owner's configuration tmux moves such a client to another session. For a terminal that
    // is the fleet's own session, on the window that it shows: what is typed would go to that node.
    let f = Fleet::new("set-option -g detach-on-destroy off\n");
    let v = Viewer::open(&f, "o1", "4");
    until("the terminal shows o1", || f.clients() == "fleet-web-4 o1");
    f.tmux(&["kill-window", "-t", "=fleet:=o1"]);
    until("the terminal ends", || v.ended());
    until("its session is gone", || f.sessions() == "fleet");
    v.types("typed-after-the-end\r");
    assert_eq!(f.clients(), "");
    assert!(!f.screen("cos").contains("typed-after-the-end"));
}

#[test]
fn a_node_that_is_stopped_takes_its_own_terminals_with_it_and_no_other() {
    let f = Fleet::new("");
    f.tmux(&["new-window", "-d", "-t", "=fleet:", "-n", "o2", "cat"]);
    // two on the node that is stopped, and one on each of the others, the last of them opened last: a command in
    // tmux that names no session goes to the one that was used last
    let open = |seat: &str, id: &str| {
        let v = Viewer::open(&f, seat, id);
        until("the terminal is open", || f.clients().contains(&format!("fleet-web-{id} {seat}")));
        v
    };
    let (cos, first, second, o2) = (open("cos", "6"), open("o1", "7"), open("o1", "8"), open("o2", "9"));
    f.tmux(&["kill-window", "-t", "=fleet:=o1"]);
    until("the two terminals of o1 are gone, in tmux too", || f.sessions() == "fleet\nfleet-web-6\nfleet-web-9");
    assert_eq!(f.clients(), "fleet-web-6 cos\nfleet-web-9 o2");
    until("both are ended", || first.ended() && second.ended());
    assert!(!first.was_sent("typed-into-cos") && !cos.ended() && !o2.ended());
    cos.types("typed-into-cos\r");
    until("the others go on", || f.screen("cos").contains("typed-into-cos"));
}

#[test]
fn the_fleets_session_may_have_any_name_that_tmux_takes() {
    let f = Fleet::new("");
    let name = "it's a fleet; \"one\" $HOME";
    f.tmux(&["rename-session", "-t", "=fleet", name]);
    let v = Viewer::of(name, &f, "o1", "5");
    until("the terminal shows o1", || f.clients() == format!("{name}-web-5 o1"));
    f.tmux(&["kill-window", "-t", &format!("={name}:=o1")]);
    until("the terminal ends with its node, in tmux too", || v.ended() && f.sessions() == name);
}

#[test]
fn a_terminal_stays_through_a_restart_in_place_and_ends_when_the_node_is_stopped() {
    let f = Fleet::new("");
    let v = Viewer::open(&f, "o1", "5");
    until("the terminal shows o1", || f.clients() == "fleet-web-5 o1");
    // how diwan starts a node again where its window is there: the window stays, what runs in it is new
    f.tmux(&["respawn-window", "-k", "-t", "=fleet:=o1", "cat"]);
    v.types("typed-after-the-restart\r");
    until("the terminal types into what runs there now", || f.screen("o1").contains("typed-after-the-restart"));
    assert!(!v.ended());
    assert_eq!(f.clients(), "fleet-web-5 o1");
    // how a node is stopped: its window goes
    f.tmux(&["kill-window", "-t", "=fleet:=o1"]);
    until("the terminal ends", || v.ended());
    until("its session is gone", || f.sessions() == "fleet");
}
