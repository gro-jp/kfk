//! what is on record of the past: the attempts by when they ended, and the hours of the nodes
use crate::{Store, SET_ASIDE};
use anyhow::Result;

/// an attempt, with what the numbers of a period need of it and of its task
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PastRun {
    pub started: f64,
    /// when it gave up its place among the agents: as it ended, or as its check began to wait for something outside.
    /// `None`: it is at work
    pub left: Option<f64>,
    pub ended: Option<f64>,
    pub status: String,
    pub check_rc: Option<i64>,
    pub model: String,
    pub weighted: i64,
    /// its task is a review
    pub review: bool,
    /// the time limit that its task sets for itself
    pub timeout_s: Option<i64>,
    /// No attempt of its task had a verdict before it. (Not the same as the attempt's number: that begins again when a
    /// task is opened again, and an attempt that was set aside takes it back.)
    pub first_verdict: bool,
    /// no attempt of its task passed before it
    pub first_pass: bool,
}

impl PastRun {
    /// What its check said of the work: passed or not. `None` where it said neither (the account was at its limit, the
    /// runner was lost, the check set the task aside).
    pub fn verdict(&self) -> Option<bool> {
        match (self.status.as_str(), self.check_rc) {
            ("pass", _) => Some(true),
            ("fail", Some(SET_ASIDE | NOT_YET)) => None,
            ("fail", _) => Some(false),
            _ => None,
        }
    }
}

/// what a check exits with to say "not yet"
const NOT_YET: i64 = 75;

/// what the nodes of a role used on a model in one whole hour that begins at `at`
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PastHour {
    pub at: f64,
    pub role: String,
    pub model: String,
    pub weighted: i64,
}

impl Store {
    /// the attempts that ended since `since`, and those at work; a run whose task is gone is among them
    pub fn past_runs(&self, since: f64) -> Result<Vec<PastRun>> {
        // (`PastRun::verdict` in the words of the store, of an attempt before this one)
        let judged = format!("(e.status='pass' or (e.status='fail' and coalesce(e.check_rc,1) not in ({SET_ASIDE},{NOT_YET})))");
        let none_before = |which: &str| format!("not exists (select 1 from runs e where e.task=r.task and e.id<r.id and {which})");
        let sql = format!(
            "select r.started, coalesce(r.pending_since,r.ended), r.ended, r.status, r.check_rc, coalesce(r.model,''), r.in_tok, r.cw_tok, r.cr_tok, r.out_tok, t.reviews is not null, t.timeout_s, {}, {} from runs r left join tasks t on t.id=r.task where r.ended>=?1 or r.status='running' order by r.id",
            none_before(&judged),
            none_before("e.status='pass'")
        );
        self.list(&sql, [since], |r| {
            Ok(PastRun {
                started: r.get(0)?,
                left: r.get(1)?,
                ended: r.get(2)?,
                status: r.get(3)?,
                check_rc: r.get(4)?,
                model: r.get(5)?,
                weighted: kfk_util::weighted(r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?),
                review: r.get(10)?,
                timeout_s: r.get(11)?,
                first_verdict: r.get(12)?,
                first_pass: r.get(13)?,
            })
        })
    }
    /// what the nodes used in each whole hour that began at `since` or later
    pub fn past_hours(&self, since: f64) -> Result<Vec<PastHour>> {
        self.list(
            "select p.hour*3600.0, s.role, coalesce(s.model,''), sum(p.in_tok), sum(p.cw_tok), sum(p.cr_tok), sum(p.out_tok) from spend p join sessions s on s.sid=p.sid where p.hour>=?1 group by 1,2,3",
            [(since / 3600.0).ceil() as i64],
            |r| Ok(PastHour { at: r.get(0)?, role: r.get(1)?, model: r.get(2)?, weighted: kfk_util::weighted(r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?) }),
        )
    }
    /// when the record begins: with the first attempt or the first hour of a node. `None`: nothing is on record
    pub fn record_begins(&self) -> Result<Option<f64>> {
        Ok(self.c.query_row("select min(x) from (select min(started) x from runs union all select min(hour)*3600.0 from spend)", [], |r| r.get(0))?)
    }
}
