//! Changing a number setting from the Settings page: `POST /setting/{key}/set`, whose body is `value=<digits>`,
//! and `POST /setting/{key}/unset`. The guard is the one of the ticket buttons (`act::admitted`), under a switch
//! of its own, `web_settings`, which is off unless it was turned on. Which settings a page may change, and within
//! which numbers, is the store's to say (`kfk_store::tune`).
use crate::act::{admitted, Asked, Refuse};
use crate::i18n::{blocking, msg, tr};
use crate::model::{self as m, Notice};
use crate::page as p;
use crate::probe::Probe;
use crate::routes::{App, NO_FRAME};
use anyhow::{anyhow, Result};
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use kfk_store::tunable::{default_of, Tunable};
use kfk_store::tune::{self, Refused, Tuned};
use kfk_store::Store;
use maud::Markup;

/// the most of a request's body that is read: `value=` and more digits than any setting takes
const BODY: usize = 64;
/// What is said when a change ran into an error. It may have been made all the same (the file is written before
/// the part is built again), so the reader is told to look.
const FAILED: &str = "An error stopped the change: {reason}. Show the settings again to see whether it was made.";

/// why a change to a setting is refused: the four reasons of the ticket buttons, in words of their own
pub fn why(r: Refuse) -> &'static str {
    tr(match r {
        Refuse::Off => "Changing settings from the web view is turned off (kfk config web_settings on).",
        Refuse::Network => "Settings can be changed from a page only when the web view listens on this machine (web_addr 127.0.0.1); it listens on a network address, so the page only shows.",
        Refuse::Host => "Settings are changed only through this machine's own address (127.0.0.1 or localhost).",
        Refuse::Origin => "Settings are changed only from kfk's own pages.",
    })
}

/// Can this server offer to change a setting at all? decides whether the page shows its fields. The listener is
/// judged before the switch: where the web view listens on a network address, turning the switch on would not
/// help, so the command that does it is not what the page says.
pub fn offered(on: bool, local: bool) -> Result<(), Refuse> {
    crate::act::offered(true, local).and(crate::act::offered(on, true))
}

/// what a change came to, said in the row of its setting
fn done(key: &str, did: &Tuned) -> String {
    match did {
        Tuned::Set { now, was } => msg("{key} is now {now} (it was {was}).", &[("key", key), ("now", now), ("was", was)]),
        Tuned::Unset { now, was } => msg("{key} is at its default again, {now} (the file said {was}).", &[("key", key), ("now", now), ("was", was)]),
        Tuned::Same { now } => msg("{key} is {now} already: nothing was changed.", &[("key", key), ("now", now)]),
    }
}

/// Why a value is not taken, said in the row of its setting. The numbers are written as they are typed, with no
/// separators: the field takes digits and nothing else. What was typed is said again only where it is a number
/// (the part that comes back holds the value in force in its field, where a page may set it, and nothing where
/// not); anything else is not read as text at all, so the sentence says what a number is made of.
fn not_taken(t: &Tunable, typed: &str, r: Refused) -> String {
    let outside = if t.zero { "{typed} is not taken: this page sets {key} from {from} to {to}, or to 0." } else { "{typed} is not taken: this page sets {key} from {from} to {to}." };
    match r {
        Refused::Outside => msg(outside, &[("typed", typed), ("key", t.key), ("from", &t.from.to_string()), ("to", &t.to.to_string())]),
        _ => msg("Not taken: type a whole number in the digits 0 to 9 and nothing else, for example {example}.", &[("example", default_of(t))]),
    }
}

/// What a press comes to, with the store open: the switch first, then what is asked, then the change. A change
/// that was judged (made, nothing to do, or a value that is not taken) is answered with the whole part again, so
/// that no row is stale, and its notice in the row of its setting; a request that is not judged, with the reason
/// alone and the way back to the page.
///
/// The switch is asked before the key, the action and the value, so that with it off none of them is judged. The
/// store judges it once more as it makes the change: a press that was past that first asking and then waited for
/// the store, while the switch was turned off, is refused like any press with the switch off.
pub fn answer(s: &Store, pr: &dyn Probe, key: &str, verb: &str, typed: &str) -> Result<(StatusCode, Markup)> {
    let no = |code, why: &str| Ok((code, p::setting_refused(why)));
    if s.cfg("web_settings") != "on" {
        return no(StatusCode::FORBIDDEN, why(Refuse::Off));
    }
    let Ok(t) = tune::find(key) else { return no(StatusCode::NOT_FOUND, &msg("The Settings page has no setting {id}.", &[("id", &format!("{key:?}"))])) };
    let change = match verb {
        "set" => tune::set(key, typed),
        "unset" => tune::unset(key),
        _ => return no(StatusCode::NOT_FOUND, &msg("no such action {id}", &[("id", &format!("{verb:?}"))])),
    };
    let did = match change {
        Ok(c) => s.tune(&c)?,
        Err(r) => Err(r),
    };
    let (code, words, bad) = match did {
        Ok(did) => (StatusCode::OK, done(key, &did), false),
        Err(Refused::Off) => return no(StatusCode::FORBIDDEN, why(Refuse::Off)),
        Err(r) => (StatusCode::UNPROCESSABLE_ENTITY, not_taken(t, typed, r), true),
    };
    let notice = Notice { key: key.to_string(), words, bad, focus: verb == "unset" };
    // (the guard has seen that the web view listens on this machine; how the switch stands is read anew)
    Ok((code, p::settings_part(&m::SettingsView { notice: Some(notice), ..m::settings(s, pr, true)? })))
}

/// A press of Set or Default. Where the request comes from is judged on its headers, before a byte of its body is
/// read; then at most `BODY` bytes of it. A body that is longer, or that is no text, is no number: its value is
/// refused as an empty one is, once the switch and the setting have been judged.
pub(crate) async fn act(State(a): State<App>, Path((key, verb)): Path<(String, String)>, req: Request) -> Response {
    // (the headers apart from the body, which is not read yet and cannot be held across a wait as a whole request)
    let (parts, body) = req.into_parts();
    let head = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
    let asked = Asked { enabled: true, local: a.local, host: head("host"), origin: head("origin"), scripted: head("hx-request") == Some("true") };
    if let Err(r) = admitted(&asked) {
        return (StatusCode::FORBIDDEN, NO_FRAME, p::setting_refused(why(r))).into_response();
    }
    let body = axum::body::to_bytes(body, BODY).await.ok().and_then(|b| String::from_utf8(b.to_vec()).ok()).unwrap_or_default();
    let out = blocking(move || Store::open(&a.kh).and_then(|s| answer(&s, a.probe.as_ref(), &key, &verb, body.strip_prefix("value=").unwrap_or_default()))).await;
    match out.ok().unwrap_or(Err(anyhow!("the answer could not be built"))) {
        Ok((code, part)) => (code, NO_FRAME, part).into_response(),
        Err(e) => {
            eprintln!("kfk web: {e:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, NO_FRAME, p::setting_refused(&msg(FAILED, &[("reason", &e.to_string())]))).into_response()
        }
    }
}
