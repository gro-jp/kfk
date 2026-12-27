//! settings (the file `settings.json` of the data home) and the event log
use crate::{defaults::DEFAULTS, kept, settings, Store};
use anyhow::Result;
use kfk_util::now;
use rusqlite::params;
use serde_json::Value;
use std::collections::BTreeMap;

/// the settings as the file said them when it was last read, and which state of the file that was
#[derive(Default)]
pub struct Read {
    pub(crate) stamp: Option<(u64, i64, i64, u64)>,
    pub(crate) vals: BTreeMap<String, String>,
}

/// The mark in the old `config` table that says: what was set here has been carried into the settings file.
const CARRIED: &str = "_carried_to_settings_json";

impl Store {
    /// A setting: what the file names, else its default. The file is looked at every time, and read again when
    /// it has changed, so a change reaches a kfk that has been running for days (diwan, a runner). If it has
    /// changed into something that cannot be understood, such a kfk goes on with the settings as it last read
    /// them and says so once, in the event log; a kfk that starts then stops with the reason (`Store::open`).
    pub fn cfg(&self, k: &str) -> String {
        let stamp = settings::stamp(&self.kh);
        if stamp != self.set.borrow().stamp {
            match settings::read(&self.kh) {
                Ok(vals) => drop(self.set.replace(Read { stamp, vals })),
                Err(e) => {
                    self.set.borrow_mut().stamp = stamp;
                    self.event(None, "settings", &format!("{e}; until then the settings are as they were last read"));
                }
            }
        }
        let set = self.set.borrow().vals.get(k).cloned();
        set.unwrap_or_else(|| DEFAULTS.iter().find(|d| d.0 == k).map(|d| d.1).unwrap_or("").to_string())
    }
    pub fn cfgi(&self, k: &str) -> i64 {
        self.cfg(k).parse::<f64>().unwrap_or(0.0) as i64
    }
    /// The whole number kfk goes by for a setting: what `cfgi` gives, and no less than the least that
    /// `tunable::LEAST` names for it. Whatever reads such a setting asks here, and so does the Settings page.
    pub fn goes_by(&self, k: &str) -> i64 {
        crate::tunable::goes_by(k, self.cfgi(k))
    }
    /// Does the file name the setting? What `cfg` gives is then what the file says, also where that is the
    /// default of this kfk: a later kfk with another default does not move it.
    pub fn is_set(&self, k: &str) -> bool {
        let _ = self.cfg(k);
        self.set.borrow().vals.contains_key(k)
    }
    /// Set a value: the file then names the setting. The value must fit the setting (`settings::value_of`), so
    /// that kfk never writes a file it would refuse to read.
    pub fn set_cfg(&self, k: &str, v: &str) -> Result<()> {
        let v = settings::value_of(k, &Value::String(v.to_string()))?;
        self.settings_file(&|vals| drop(vals.insert(k.to_string(), v.clone())))
    }
    /// Take a setting out of the file: it is at its default again, also when a later kfk has another default.
    pub fn unset_cfg(&self, k: &str) -> Result<()> {
        settings::default_of(k)?;
        self.settings_file(&|vals| drop(vals.remove(k)))
    }
    /// Change the file: read as it is now (another kfk, or a hand, may have written it since), changed, and
    /// written whole. One write transaction of the store around it makes concurrent kfk processes take turns.
    /// A file that cannot be understood is left as it is, with the error. (`&dyn`: one function whoever calls,
    /// so that the coverage gate counts its lines together.)
    fn settings_file(&self, change: &dyn Fn(&mut BTreeMap<String, String>)) -> Result<()> {
        self.tx(|| {
            let mut vals = settings::read(&self.kh)?;
            change(&mut vals);
            settings::write(&self.kh, &vals)?;
            self.set.replace(Read { stamp: settings::stamp(&self.kh), vals });
            Ok(())
        })
    }
    /// Keep the settings file in the file `to`, with a link to it in the data home (`kept::keep_at`). One write
    /// transaction of the store around it, as around every change of the file, so that no other kfk of this data
    /// home writes the file meanwhile.
    pub fn keep_settings_at(&self, to: &str) -> Result<kept::Moved> {
        self.tx(|| {
            let did = kept::keep_at(&self.kh, to)?;
            self.set.replace(Read { stamp: settings::stamp(&self.kh), vals: settings::read(&self.kh)? });
            Ok(did)
        })
    }
    /// Settings were rows of the `config` table before they were a file. What was set there is carried into
    /// the file, once, and the table says that it was (the rows stay, for a kfk of before that still runs).
    /// It is not told from the file being there: an installer or a hand may have made the file first, and the
    /// rows, the flags that sessions are started with among them, would then be dropped without a word. What
    /// such a file already names stands; the rows fill in the rest. A row that is no setting of this kfk, or
    /// whose value does not fit, is left behind and named in the event log. A row whose value is NULL, or
    /// whose name or value is no text at all, set nothing (the kfk of before read it as the default): it is left
    /// behind too, and there is nothing to say.
    pub(crate) fn carry_over(&self) -> Result<()> {
        // Whether it was done is looked at where no other kfk writes, and only there: of two that start at once,
        // the one that waited finds it done. (Opening the store has waited for its turn to write before this.)
        self.tx(|| {
            if self.c.query_row("select count(*) from config where k=?1", [CARRIED], |r| r.get::<_, i64>(0))? == 0 {
                let mut vals = BTreeMap::new();
                for (k, v) in self.list("select k, v from config where typeof(k)='text' and typeof(v)='text'", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                    match settings::value_of(&k, &Value::String(v)) {
                        Ok(v) => drop(vals.insert(k, v)),
                        Err(e) => self.event(None, "settings", &format!("not carried over from the database: {e}")),
                    }
                }
                // One look: here there is no file as a rule, and looking again for it (`settings::read`) would make
                // the first open of every data home a tenth of a second slower. From here on the file is there.
                let file = settings::look(&self.kh)?;
                let named = file.clone().unwrap_or_default();
                vals.extend(named.clone());
                // Written where there is something to write: no file yet, or values to carry into it. A file that
                // names all there is stays as it is: it may be a link into a directory where nobody may write (a
                // home manager keeps dotfiles so), and it is read all the same.
                if file.is_none() || vals != named {
                    settings::write(&self.kh, &vals)?;
                }
                self.c.execute("insert into config(k,v) values(?1,?2)", [CARRIED, &settings::settings_path(&self.kh)])?;
            }
            Ok(())
        })
    }
    pub fn event(&self, task: Option<i64>, kind: &str, data: &str) {
        let _ = self.record(task, kind, data);
    }
    /// `event`, for what must not happen unrecorded: the error of an event that could not be written
    pub(crate) fn record(&self, task: Option<i64>, kind: &str, data: &str) -> Result<()> {
        let actor = std::env::var("KFK_SEAT").unwrap_or_else(|_| "owner".into());
        let data: String = data.chars().take(2000).collect();
        self.c.execute("insert into events(ts,task,actor,kind,data) values(?1,?2,?3,?4,?5)", params![now(), task, actor, kind, data])?;
        Ok(())
    }
    pub fn events(&self, task: Option<i64>, kinds: &[&str], limit: i64) -> Result<Vec<(f64, String, String, String)>> {
        let kinds = kinds.iter().map(|k| format!("'{}'", k.replace('\'', ""))).collect::<Vec<_>>().join(",");
        let sql = format!("select ts,actor,kind,data from (select * from events where (?1 is null or task=?1) and kind in ({kinds}) order by id desc limit ?2) order by id");
        self.list(&sql, params![task, limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
    }
    /// When the last note on each ticket was written, for every ticket that has one. Asked once for all of them:
    /// the events have no index, so a question per ticket reads them all each time.
    pub fn noted(&self) -> Result<BTreeMap<i64, f64>> {
        Ok(self.list("select task, max(ts) from events where kind='note' and task is not null group by task", [], |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect())
    }
}
