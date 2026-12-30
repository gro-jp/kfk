//! the state store: one local SQLite file (WAL)
mod accounts;
mod claim;
mod config;
mod fleet;
mod hold;
pub mod kept;
mod landings;
mod limits;
mod loops;
pub mod defaults;
pub mod model;
mod notices;
mod paid;
mod past;
pub mod renew;
mod review;
mod rows;
mod runs;
pub mod schema;
mod seats;
mod sessions;
pub mod settings;
mod tasks;
pub mod ticket;
pub mod tunable;
pub mod tune;

pub use defaults::DEFAULTS;
pub use fleet::{Hold, SETTLE_S};
pub use hold::{How, Paused};
pub use landings::{some_labels, Closing, Landing, Start};
pub use limits::LimitHour;
pub use loops::Loop;
pub use model::*;
pub use paid::{for_agents, is_plain, priced, spoken, Allowed, Stand};
pub use notices::{Notice, NOTICE_AGAIN_S, NOTICE_GAP_S, NOTICE_RETRY_S};
pub use past::{PastHour, PastRun};
pub use renew::{stage, HANDOFF_MAX, SAID_MAX, TOLD_MAX};
pub use review::{rounds, Review, FULL_REVIEWS, ROUNDS, SET_ASIDE};
pub use seats::SEEN_START_S;
pub use ticket::{canon, kind_for, kind_name, KINDS};

use anyhow::Result;
use rusqlite::{Connection, Row};

pub struct Store {
    pub c: Connection,
    pub kh: String,
    /// the settings as the file last said them (see `config`)
    pub(crate) set: std::cell::RefCell<config::Read>,
}

/// The result of a task that nobody runs any more, where nothing else is said of it: what it was, except for kfk's
/// own note of what it was waiting for.
pub(crate) const STILL_SAID: &str = "case when result=said and result like 'waiting: %' then '' else result end";

impl Store {
    pub fn open(kh: &str) -> Result<Store> {
        std::fs::create_dir_all(kh)?;
        let c = Connection::open(format!("{kh}/kfk.db"))?;
        c.busy_timeout(std::time::Duration::from_secs(60))?;
        c.pragma_update(None, "journal_mode", "wal")?;
        c.pragma_update(None, "synchronous", "normal")?;
        c.execute_batch(schema::SCHEMA)?;
        for sql in schema::ADDED.iter().chain(schema::RENAMED) {
            let _ = c.execute(sql, []);
        }
        // A column that is already there fails harmlessly above; so does one that could not be added, and then
        // this kfk would read and write a table it does not fit. Every added column is looked for.
        for (table, column) in schema::ADDED.iter().filter_map(|sql| sql.strip_prefix("alter table ")?.split_once(" add column ")).map(|(t, c)| (t, c.split(' ').next().unwrap_or(c))) {
            let there: i64 = c.query_row("select count(*) from pragma_table_info(?1) where name=?2", [table, column], |r| r.get(0))?;
            if there == 0 {
                anyhow::bail!("{kh}/kfk.db cannot be brought up to this version of kfk: it has no column {table}.{column}, and adding it failed (is the file writable, and is it a kfk database?)");
            }
        }
        c.execute("insert or ignore into accounts(slot,label) values(?1,'saved-login')", [kfk_usage::LOGIN])?;
        let s = Store { c, kh: kh.to_string(), set: Default::default() };
        s.adopt()?;
        s.carry_over()?;
        s.c.execute("insert or ignore into config(k,v) values(?1,?2)", rusqlite::params![landings::NOTED, kfk_util::now()])?;
        // a settings file that cannot be understood stops this kfk here, with the reason: see `settings`
        let read = config::Read { stamp: settings::stamp(kh), vals: settings::read(kh)? };
        s.set.replace(read);
        Ok(s)
    }

    /// run `f` as one write transaction, so that concurrent kfk processes take turns
    pub(crate) fn tx<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        self.c.execute_batch("begin immediate")?;
        let r = f();
        self.c.execute_batch(if r.is_ok() { "commit" } else { "rollback" })?;
        r
    }

    pub(crate) fn list<T>(&self, sql: &str, p: impl rusqlite::Params, f: fn(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>> {
        let mut st = self.c.prepare(sql)?;
        let v = st.query_map(p, f)?.collect::<rusqlite::Result<Vec<T>>>()?;
        Ok(v)
    }

    /// a fresh store in a temporary directory (tests)
    pub fn temp() -> Store {
        let d = std::env::temp_dir().join(format!("kfk-{}", uuid::Uuid::new_v4().simple()));
        Store::open(d.to_str().unwrap()).unwrap()
    }
}
