//! the real probe: tmux, diwan's pid file, PostgreSQL
use crate::probe::Probe;
use anyhow::Result;
use kfk_store::{Seat, Store};

pub struct Live;

impl Probe for Live {
    fn fleet_up(&self, s: &Store) -> bool {
        kfk_diwan::session_up(s)
    }
    fn diwan(&self, s: &Store) -> bool {
        kfk_diwan::diwan_pid(&s.kh).is_some()
    }
    fn node_state(&self, s: &Store, seat: &Seat) -> String {
        kfk_diwan::node_state(s, seat).to_string()
    }
    fn pane(&self, s: &Store, seat: &str) -> String {
        kfk_diwan::capture(s, seat)
    }
    fn archived(&self, s: &Store, path: &str) -> Result<Vec<String>> {
        kfk_logs::read_lines(s, path)
    }
}
