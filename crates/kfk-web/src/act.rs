//! changing something from a page (pausing and resuming a ticket): only from this machine, and only from kfk's
//! own pages
use anyhow::{anyhow, Result};
use kfk_store::{How, Store};
use kfk_term::guard::loopback_host;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Refuse {
    /// `web_actions` is off
    Off,
    /// the web view listens on a network address
    Network,
    /// the request names a host that is not this machine (DNS rebinding)
    Host,
    /// the request does not come from the page it is sent to (another site's page or form)
    Origin,
}

impl Refuse {
    pub fn why(self) -> &'static str {
        match self {
            Refuse::Off => "Changing tickets from the web view is turned off (kfk config web_actions on).",
            Refuse::Network => "Tickets can be paused and resumed only when the web view listens on this machine (web_addr 127.0.0.1); it listens on a network address, so the pages only show.",
            Refuse::Host => "Tickets are changed only through this machine's own address (127.0.0.1 or localhost).",
            Refuse::Origin => "Tickets are changed only from kfk's own pages.",
        }
    }
}

pub struct Asked<'a> {
    /// config `web_actions` is not off
    pub enabled: bool,
    /// the server listens on a loopback address
    pub local: bool,
    pub host: Option<&'a str>,
    pub origin: Option<&'a str>,
    /// the request was made by kfk's page script (htmx), which a plain form on another site cannot imitate
    pub scripted: bool,
}

/// can this server offer the buttons at all? decides whether a page shows them
pub fn offered(enabled: bool, local: bool) -> Result<(), Refuse> {
    match (enabled, local) {
        (false, _) => Err(Refuse::Off),
        (_, false) => Err(Refuse::Network),
        _ => Ok(()),
    }
}

/// May this request change a ticket? Stricter than opening a terminal: the browser must say that the request
/// comes from the very address it is sent to, and the page script must have made it.
pub fn admitted(a: &Asked) -> Result<(), Refuse> {
    offered(a.enabled, a.local)?;
    let host = a.host.filter(|h| loopback_host(h)).ok_or(Refuse::Host)?;
    match a.origin.and_then(|o| o.strip_prefix("http://").or_else(|| o.strip_prefix("https://"))) {
        Some(o) if o == host && a.scripted => Ok(()),
        _ => Err(Refuse::Origin),
    }
}

/// Do what a button asks of a ticket (`pause`, `pause-stop`, `pause-finish`, `resume`) and say what happened.
/// These are the calls behind `kfk task pause` and `kfk task resume`. A plain `pause` with agents at work
/// changes nothing: the page then shows who is at work and asks how.
pub fn act(s: &Store, typed: &str, verb: &str) -> Result<String> {
    let t = s.find(typed)?;
    let how = match verb {
        "pause" => How::IfIdle,
        "pause-finish" => How::Finish,
        "pause-stop" => How::Stop,
        "resume" => return kfk_engine::resume(s, t.id),
        _ => return Err(anyhow!("no such action {verb:?}")),
    };
    let did = kfk_engine::pause(s, t.id, how)?;
    Ok(if did.paused { did.says } else { format!("Agents are at work under {}: choose below whether to stop them now or let them finish.", t.label) })
}
