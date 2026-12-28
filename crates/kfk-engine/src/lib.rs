//! running agents: one short-lived `claude -p` per attempt, in the task's own worktree, judged by the task's check
mod another;
mod attempt;
mod check;
mod detach;
mod env;
mod exec;
mod fleet;
mod hold;
mod installed;
mod key;
mod landing;
mod left;
mod paid;
mod ping;
mod proc;
mod prompt;
mod runner;
mod stand;
mod start;
mod tally;
mod tidy;
mod workdir;
mod worktree;

pub use another::*;
pub use attempt::*;
pub use check::*;
pub use detach::*;
pub use env::*;
pub use exec::*;
pub use fleet::*;
pub use hold::*;
pub use installed::*;
pub use key::*;
pub use landing::*;
pub use left::{began, branches_of, found_at, places, repository_at, work_at, work_rev, Place, Places};
pub use paid::*;
pub use ping::*;
pub use proc::*;
pub use prompt::*;
pub use runner::*;
pub use stand::*;
pub use tally::*;
pub use tidy::*;
pub use start::{note_start, start_of};
pub use workdir::*;
pub use worktree::*;

#[allow(unused_imports)]
mod prelude {
    pub use crate::*;
    pub use kfk_store::{Gate, Store, Task};
    pub use kfk_stream::Parsed;
    pub use kfk_token::{token_of, Token, Vault};
    pub use kfk_usage::{Win, Wins};
    pub use kfk_util::{alive, now, tail_lines, until};
    pub use anyhow::{anyhow, Result};
    pub use std::fs::{self, File};
    pub use std::os::unix::process::CommandExt;
    pub use std::process::{Child, Command, Stdio};
    pub use std::time::{Duration, Instant};
    pub use kfk_route as route;
    pub use kfk_stream as stream;
    pub use kfk_usage::LOGIN;
}
