//! the number settings, as the Settings page shows them and, where it may, offers to change them
use crate::probe::Probe;
use anyhow::Result;
use kfk_store::tunable::{default_of, Group, Tunable, GROUPS, TUNABLES};
use kfk_store::{kept, settings::settings_path, Store};

/// one setting of the page
pub struct SettingRow {
    pub t: &'static Tunable,
    /// its value as it is written: what the file says, else the default
    pub value: String,
    pub default: &'static str,
    /// the file names it, so a later kfk with another default does not move it
    pub set: bool,
    /// what kfk goes by: the whole part of what is written, and no less than the least of the setting
    /// (`Store::goes_by`, which the code that reads the setting asks as well)
    pub n: i64,
}

/// Where a session is replaced for its size. `who` is a role (`cos`, `orch`) for a node that starts from now on,
/// and the name of a node that is up where that node goes by other numbers: a node keeps the size at which its
/// session compacts from its start, and no model compacts later than where it ends.
pub struct Fresh {
    pub who: String,
    pub up: bool,
    /// the size at which the session compacts, in tokens
    pub compacts: i64,
    /// the size at which it is replaced (`kfk_diwan::fresh_at`)
    pub at: i64,
}

/// what a press of Set or Default came to, said in the row of its setting
pub struct Notice {
    pub key: String,
    pub words: String,
    /// the value was not taken
    pub bad: bool,
    /// the row's field takes the keyboard: after Default, whose button may be gone with the press
    pub focus: bool,
}

pub struct SettingsView {
    /// the file that holds the settings
    pub file: String,
    /// the link in the data home through which kfk reads it, where it is kept elsewhere
    pub link: Option<String>,
    pub groups: Vec<(Group, Vec<SettingRow>)>,
    /// what `node_fresh` comes to; empty where it is 0, and no session is replaced for its size
    pub fresh: Vec<Fresh>,
    /// whether the page offers to change a setting, and why not where it does not (as `TaskView::acts`)
    pub change: Result<(), &'static str>,
    pub notice: Option<Notice>,
}

fn row(s: &Store, t: &'static Tunable) -> SettingRow {
    SettingRow { t, value: s.cfg(t.key), n: s.goes_by(t.key), default: default_of(t), set: s.is_set(t.key) }
}

/// What `node_fresh` comes to: for cos and for an orchestrator that start now, by the settings; and for each node
/// that is up and goes by something else, by what it was started with and what its model takes. Where no size to
/// compact at is set for a role (0) there is nothing to reckon with, and no line for the role.
fn fresh(s: &Store, p: &dyn Probe) -> Result<Vec<Fresh>> {
    let set = s.cfgi("node_fresh");
    if set <= 0 {
        return Ok(vec![]);
    }
    // (a size below 0 is none, as 0 is: `fresh_at` and `Seat::compacts_at` answer the same for both)
    let of = |role: &str| s.cfgi(if role == "cos" { "cos_compact" } else { "orch_compact" }).max(0);
    let new = |role: &str| (of(role), kfk_diwan::fresh_at(set, of(role)));
    let mut out: Vec<Fresh> = ["cos", "orch"].iter().filter(|role| of(role) > 0).map(|role| Fresh { who: role.to_string(), up: false, compacts: new(role).0, at: new(role).1 }).collect();
    for seat in s.seats()?.into_iter().filter(|seat| p.node_state(s, seat) == "up") {
        let (compacts, at) = (seat.compacts_at(of(&seat.role)), kfk_diwan::fresh_of(s, &seat));
        if (compacts, at) != new(&seat.role) {
            out.push(Fresh { who: seat.seat, up: true, compacts, at });
        }
    }
    Ok(out)
}

/// `local`: the web view listens on this machine, so the page may offer to change a setting. The switch is read as
/// on, not as "not off": a key that were misspelt here would then offer nothing.
pub fn settings(s: &Store, p: &dyn Probe, local: bool) -> Result<SettingsView> {
    let groups = GROUPS.iter().map(|g| (*g, TUNABLES.iter().filter(|t| t.group == *g).map(|t| row(s, t)).collect())).collect();
    let change = crate::tune::offered(s.cfg("web_settings") == "on", local).map_err(crate::tune::why);
    Ok(SettingsView { file: kept::file_of(&s.kh), link: kept::kept_at(&s.kh).map(|_| settings_path(&s.kh)), groups, fresh: fresh(s, p)?, change, notice: None })
}
