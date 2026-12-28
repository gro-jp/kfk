//! Which of the finished work is ready to go to the main branch of its repository, as far as git on this machine can
//! tell. Git is asked about what was fetched last: nothing is fetched, nothing is sent, and no repository changes.
mod ask;
mod judge;
mod list;
mod say;
mod whose;

pub use ask::{named_in, slug, Git, Left};
pub use judge::{judge, State};
pub use list::{list, List, Repo, Row, Unrecorded};
