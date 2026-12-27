//! changing something from a page (pausing and resuming a ticket; setting a number setting, in `tune`): only from
//! this machine, and only from kfk's own pages
use crate::i18n::{lang, msg, number, tr, Lang};
use anyhow::{anyhow, Result};
use kfk_store::{How, Store};
use kfk_term::guard::loopback_host;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Refuse {
    /// the switch for what is asked is off: `web_actions` for a ticket, `web_settings` for a setting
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
        tr(match self {
            Refuse::Off => "Changing tickets from the web view is turned off (kfk config web_actions on).",
            Refuse::Network => "Tickets can be paused and resumed only when the web view listens on this machine (web_addr 127.0.0.1); it listens on a network address, so the pages only show.",
            Refuse::Host => "Tickets are changed only through this machine's own address (127.0.0.1 or localhost).",
            Refuse::Origin => "Tickets are changed only from kfk's own pages.",
        })
    }
}

pub struct Asked<'a> {
    /// the switch for what is asked is on: for a ticket, config `web_actions` is not off (for a setting the
    /// switch is judged with the store open, after these, and this is true)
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

/// May this request change something: a ticket, or a number setting (`tune`)? Stricter than opening a terminal:
/// the browser must say that the request comes from the very address it is sent to, and the page script must
/// have made it.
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
        "resume" => {
            s.resume(t.id)?;
            return Ok(match s.held_by(t.id)? {
                Some(above) => msg("{label} resumed, but {above} above it is still paused (kfk task resume {above})", &[("label", &t.label), ("above", &above.label)]),
                None => msg("{label} resumed", &[("label", &t.label)]),
            });
        }
        _ => return Err(anyhow!("no such action {verb:?}")),
    };
    let did = kfk_engine::pause(s, t.id, how)?;
    Ok(pause_notice(&t.label, how, &did))
}

/// Describe a completed pause in the language of the web request.
pub fn pause_notice(label: &str, how: How, did: &kfk_engine::Did) -> String {
    let (agents, started) = (did.at_work.len(), did.started);
    let count = if how == How::Stop { started } else { agents };
    let key = match (did.paused, agents, how, count) {
        (false, ..) => "Agents are working under {label}. Choose whether to stop them now or let them finish.",
        (_, 0, ..) => "{label} paused",
        (_, _, How::Stop, 1) => "{label} paused. One agent stopped. Its attempt does not count.",
        (_, _, How::Stop, _) => "{label} paused. {count} agents stopped. Their attempts do not count.",
        (_, _, _, 1) => "{label} paused. One agent will finish its current attempt.",
        _ => "{label} paused. {count} agents will finish their current attempts.",
    };
    let mut sentences = vec![msg(key, &[("label", label), ("count", &number(count as i64))])];
    if how == How::Stop && started < agents {
        sentences.push(msg("Pending attempts will wait ({count}).", &[("count", &number((agents - started) as i64))]));
    }
    if !did.still_running.is_empty() {
        sentences.push(msg("These processes are still running after the stop request: {pids}.", &[("pids", &did.still_running)]));
    }
    // Japanese sentences follow one another without a space after their 。
    sentences.join(if lang() == Lang::Ja { "" } else { " " })
}
