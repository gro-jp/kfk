//! reviews: the tasks that say which ticket's work they read, and the rounds of review that work has had
use crate::Store;
use anyhow::Result;

/// What a check exits with to set its task aside: what it needs is not there. The check of a review says so that
/// it asks for changes.
pub const SET_ASIDE: i64 = 69;
/// How many full reviews one piece of work gets, and how often changes may be asked on it before there is no
/// further round: what orchestrators and cos are told (`roles/`), and what kfk says as a review is added or opened
/// again.
pub const FULL_REVIEWS: i64 = 2;
pub const ROUNDS: i64 = 3;

/// One review of a ticket's work, with the verdicts it has given. A verdict is an attempt of the review that ended
/// with the word of its check: 0, it approves; 69, it asks for changes. A round of review is a verdict, whichever
/// task gave it: a review that is opened again after the mend and run once more has given one more.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub id: i64,
    pub label: String,
    pub status: String,
    pub verdicts: i64,
    /// in how many of them it asked for changes
    pub asked: i64,
}

impl Review {
    /// it has given no verdict and is still to: a round that is to come
    pub fn to_come(&self) -> bool {
        self.verdicts == 0 && self.status != "cancelled"
    }
}

/// How the review of one piece of work stands: the rounds it has had, and in how many of them changes were asked.
pub fn rounds(reviews: &[Review]) -> (i64, i64) {
    (reviews.iter().map(|r| r.verdicts).sum(), reviews.iter().map(|r| r.asked).sum())
}

impl Store {
    /// the reviews of a ticket's work, in the order they were added
    pub fn reviews_of(&self, piece: i64) -> Result<Vec<Review>> {
        let asked = format!("r.status='fail' and r.check_rc={SET_ASIDE}");
        let count = |which: &str| format!("(select count(*) from runs r where r.task=t.id and ({which}))");
        let sql = format!("select t.id, t.label, t.status, {}, {} from tasks t where t.reviews=?1 order by t.id", count(&format!("r.status='pass' or ({asked})")), count(&asked));
        self.list(&sql, [piece], |r| Ok(Review { id: r.get(0)?, label: r.get(1)?, status: r.get(2)?, verdicts: r.get(3)?, asked: r.get(4)? }))
    }
}
