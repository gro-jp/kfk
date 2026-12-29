//! the web interface: pages on the fleet, buttons to pause and resume a ticket, fields that set a number setting,
//! and a live terminal on each node
//! (Axum, Maud, HTMX)
pub mod act;
mod analytics;
pub mod chart;
mod errors;
pub mod i18n;
pub mod lane;
pub mod live;
pub mod model;
pub mod page;
pub mod paging;
pub mod probe;
pub mod routes;
pub mod serve;
pub mod shell;
pub mod source;
mod terms;
pub mod transcript;
pub mod tune;
pub mod ws;

pub use routes::{router, App};
pub use serve::{serve, web_pid, web_start, web_stop};
