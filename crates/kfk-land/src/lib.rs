//! Which of the finished work is ready to go to the main branch of its repository, as far as git on this machine can
//! tell. Git is asked about what was fetched last: nothing is fetched, nothing is sent, and no repository changes.
//!
//! What is said to be ready is what somebody will send. So every commit has to be explained: one that no ticket made
//! holds the row it is in and is named there, and so does whatever git could not answer.
mod along;
mod aside;
mod content;
mod git;
mod history;
mod judge;
mod list;
mod logs;
mod loose;
mod row;
mod say;
mod whose;

pub use git::{git_is_enough, named_in, slug};
pub use judge::State;
pub use list::{list, List, Repo};
pub use loose::Unrecorded;
pub use row::Row;
