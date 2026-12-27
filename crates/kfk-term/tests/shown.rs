//! which window a terminal shows, by the title tmux gives it
use kfk_term::Shown;

/// what a terminal on `seat` makes of `sent`, given to it in pieces of `n` bytes: true for each piece that passes
fn pieces(seat: &str, sent: &str, n: usize) -> Vec<bool> {
    let mut s = Shown::new(seat);
    sent.as_bytes().chunks(n).map(|p| s.its_node(p)).collect()
}

#[test]
fn a_terminal_is_on_its_node_as_long_as_tmux_names_no_other_window() {
    // at the attach tmux names the window, draws it, and asks the terminal for its colours
    let attach = "\x1b[?1049h\x1b]0;kfk:o1\x07\x1b[H\x1b[2Jhello\x1b]10;?\x1b\\\x1b]11;?\x1b\\";
    // then: the title again, text that looks like one, and titles of what runs there, which carry no mark
    let after = "\x1b]0;kfk:o1\x1b\\some text ]0;kfk:cos with no escape before it\x1b[0m\x1b]2;kfk:cos\x07\x1b]0;cos\x07\x1b]0;kfk\x07\x1b]0;\x07";
    for n in 1..=attach.len() + after.len() {
        assert!(pieces("o1", &format!("{attach}{after}"), n).iter().all(|on| *on), "in pieces of {n}");
    }
    assert!(Shown::new("o1").its_node(b""));
}

#[test]
fn another_windows_title_is_known_however_it_is_cut() {
    for (seat, title) in [("o1", "cos"), ("o1", "o"), ("o1", "o11"), ("o1", ""), ("cos", "o1"), ("o1", "O1"), ("o1", "a much longer name than any node has")] {
        for end in ["\x07", "\x1b\\"] {
            // before it, nothing, or a beginning that is broken off by the one that counts
            for before in ["", "\x1b", "\x1b\x1b", "\x1b]", "\x1b]0", "\x1b]0;kf"] {
                let sent = format!("{before}\x1b]0;kfk:{title}{end}");
                for n in 1..=sent.len() {
                    let on = pieces(seat, &sent, n);
                    assert_eq!(on.iter().filter(|on| !**on).count(), 1, "{title:?} for {seat} after {before:?} in pieces of {n}");
                }
            }
        }
    }
    // the escape that ends one title begins the next
    assert!(!Shown::new("o1").its_node(b"\x1b]0;kfk:o1\x1b]0;kfk:cos\x07"));
}

#[test]
fn a_piece_that_names_another_window_is_told_even_where_it_names_the_node_too() {
    // swapped and swapped back between two reads: the other window was on the screen
    assert!(!Shown::new("o1").its_node(b"\x1b]0;kfk:cos\x07its text\x1b]0;kfk:o1\x07"));
    let mut s = Shown::new("o1");
    assert!(!s.its_node(b"\x1b]0;kfk:cos\x07"));
    assert!(s.its_node(b"\x1b]0;kfk:o1\x07"));
}
