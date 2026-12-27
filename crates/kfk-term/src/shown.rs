//! which window a terminal shows, as tmux says it

/// how the title that `attach_args` has tmux give a terminal begins in what the terminal is sent; the name of the
/// window follows, and BEL or an escape ends it
const BEGINS: &[u8] = b"\x1b]0;kfk:";

/// Follows what tmux sends one web terminal, and knows whether that is still its node.
///
/// A terminal's session has all the windows of the fleet and keeps to a window by its place, so where the fleet's
/// windows are swapped by hand it goes on with the one that came to its node's place, and no hook says so. But tmux
/// gives the terminal the name of the window it shows for a title (`attach_args`), and it sends that name before it
/// draws the window. The titles of what runs in a node do not count: tmux keeps them to itself, and one that a
/// tmux configuration lets past it (`allow-passthrough`) does not have kfk's mark.
pub struct Shown {
    seat: String,
    /// how much of `BEGINS` has been read (what is sent comes in pieces of any length), and the title from there on
    at: usize,
    title: Vec<u8>,
}

impl Shown {
    pub fn new(seat: &str) -> Shown {
        Shown { seat: seat.to_string(), at: 0, title: vec![] }
    }

    /// whether the terminal still shows its node with the next piece of what it is sent: false where that piece ends
    /// the title of another window
    pub fn its_node(&mut self, sent: &[u8]) -> bool {
        let mut its = true;
        for &b in sent {
            if self.at < BEGINS.len() {
                self.at = if b == BEGINS[self.at] { self.at + 1 } else { usize::from(b == BEGINS[0]) };
            } else if b == 0x07 || b == BEGINS[0] {
                its &= self.title == self.seat.as_bytes();
                self.title.clear();
                self.at = usize::from(b == BEGINS[0]);
            } else if self.title.len() <= self.seat.len() {
                // (one byte more than the seat's name has is enough to tell a longer title from it)
                self.title.push(b);
            }
        }
        its
    }
}
