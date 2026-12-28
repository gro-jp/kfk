//! What diwan says to the owner when the fleet as a whole is in trouble: a line to a Slack webhook that the owner
//! has set (`kfk notify slack`). It is the one request to a network that kfk makes itself, and it is off until
//! then. Rules only, and nothing of a ticket: the names of seats, and what stands in the way.
use crate::prelude::*;
use std::io::Write;
use std::process::Stdio;

/// the place in the vault where the webhook is kept: the slot of no account
pub const WEBHOOK: i64 = 9_000_000;
/// the label on what holds it, as Keychain Access shows it
pub const WEBHOOK_LABEL: &str = "kfk notices: Slack webhook";

/// A webhook of Slack, and nothing else: what kfk says of the fleet goes nowhere else.
pub fn webhook_ok(url: &str) -> bool {
    url.strip_prefix("https://hooks.slack.com/services/").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || "/_-".contains(c)))
}

/// the note on the seat of such a node (`not_seen`)
pub const NOT_SEEN: &str = "tmux shows no window of it, but its process is alive";

/// Nodes that are at work though tmux shows no window of them (`node_state`: unknown), and what their owner can look at.
pub fn not_seen(seats: &[Seat]) -> String {
    let names: Vec<String> = seats.iter().map(|seat| format!("{} (process {})", seat.seat, seat.pid.unwrap_or_default())).collect();
    let (it, is) = if seats.len() == 1 { ("whose process", "is") } else { ("whose processes", "are") };
    format!("tmux shows no window of {}, {it} {is} alive; look whether this is the tmux the fleet is on (kfk config tmux_session, KFK_TMUX_SOCKET, PATH)", names.join(", "))
}

/// What is wrong with the fleet as a whole at `t`, by what a round of diwan sees: each as (what it is, the line
/// that says it). `seats`: every seat with the state of its node (`node_state`). Nothing while the fleet is held
/// (`kfk down` is its owner's doing), and nothing of a node that was stopped.
///
/// - `fleet`: the tmux session is gone, and with it every node that was to run. diwan starts none of them again.
/// - `silent`: tmux gives no answer, and nothing is known of any node. It ends no other trouble (`Store::notices_seen`).
/// - `tmux`: tmux shows no window of nodes that are at work. Said in place of the fleet that is down, and of the node
///   that is not running, as neither is known.
/// - `limit`: a node is at a usage limit, and no other account has room for it (`Seat::stuck`).
/// - `node:<seat>`: a node that is to run is not up, or waits for what only the owner can give.
///
/// A round sees a node that it has just started as not up yet: a trouble is said only once it has lasted
/// (`Store::notices_seen`).
pub fn troubles(session: &There, held: bool, seats: &[(Seat, &str)], t: f64) -> Vec<(String, String)> {
    let wanted: Vec<&(Seat, &str)> = seats.iter().filter(|(_, st)| *st != "stopped").collect();
    if held || wanted.is_empty() {
        return vec![];
    }
    let names = |of: &[&(Seat, &str)]| of.iter().map(|(seat, _)| seat.seat.as_str()).collect::<Vec<_>>().join(", ");
    let (unseen, wanted): (Vec<_>, Vec<_>) = wanted.into_iter().partition(|(_, st)| *st == "unknown");
    let mut found = vec![];
    if !unseen.is_empty() {
        let seats: Vec<Seat> = unseen.iter().map(|(seat, _)| seat.clone()).collect();
        found.push(("tmux".into(), format!("{}. diwan neither moves nor restarts what it does not see.", not_seen(&seats))));
    }
    if let There::Unasked(why) = session {
        let all: Vec<&(Seat, &str)> = unseen.iter().chain(&wanted).copied().collect();
        return vec![("silent".into(), format!("{why}, so whether the nodes are up is not known ({}). diwan starts and moves none of them until it does.", names(&all)))];
    }
    if *session == There::Gone && !found.is_empty() {
        return found;
    }
    if *session == There::Gone {
        return vec![("fleet".into(), format!("the fleet is down: its tmux session is gone, and its nodes with it ({}). kfk up starts them again.", names(&wanted)))];
    }
    let stuck: Vec<&(Seat, &str)> = wanted.iter().copied().filter(|(seat, st)| *st == "up" && seat.stuck.is_some()).collect();
    if !stuck.is_empty() {
        found.push(("limit".into(), format!("at a usage limit, and no other account has room: {}. kfk accounts says when one resets, or has to be signed in.", names(&stuck))));
    }
    for (seat, st) in wanted {
        let name = &seat.seat;
        if *st != "up" {
            let tries = seat.restarts.iter().filter(|at| **at > t - 3600.0).count();
            let tried = if tries > 0 { format!("after {tries} restart(s) within the hour") } else { "and diwan has not started it again".to_string() };
            found.push((format!("node:{name}"), format!("{name} is not running ({st}), {tried}. kfk status shows it; what was tried is in log/diwan.log of the data home.")));
        } else if [Wait::Trust, Wait::Bypass, Wait::Login].iter().any(|w| seat.note == w.note()) {
            found.push((format!("node:{name}"), format!("{name} cannot work: {}.", seat.note)));
        }
    }
    found
}

/// What curl reads on its standard input (`--config -`): the webhook is in no argument list, where every process
/// on the machine could read it.
pub fn curl_config(url: &str, text: &str) -> String {
    let quoted = |x: &str| x.replace('\\', "\\\\").replace('"', "\\\"");
    let body = serde_json::json!({ "text": text }).to_string();
    format!("url = \"{}\"\nheader = \"Content-Type: application/json\"\ndata = \"{}\"\nmax-time = 10\nfail\nsilent\nshow-error\n", quoted(url), quoted(&body))
}

/// the curl that sends (a test names another one with KFK_CURL)
pub fn curl_bin() -> String {
    std::env::var("KFK_CURL").ok().filter(|x| !x.is_empty()).unwrap_or_else(|| "curl".into())
}

/// Say `text` at the webhook, with `bin` as curl. An error says what curl said, and never the webhook.
pub fn send(bin: &str, url: &str, text: &str) -> Result<()> {
    let mut p = Command::new(bin).args(["--config", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| anyhow!("{bin} could not be started: {e}"))?;
    // (a curl that ends before it has read all of it is told by how it ended)
    let _ = p.stdin.take().expect("piped").write_all(curl_config(url, text).as_bytes());
    let o = p.wait_with_output()?;
    if !o.status.success() {
        let said = String::from_utf8_lossy(&o.stderr).replace(url, "<the webhook>");
        bail!("{} ({})", said.lines().last().unwrap_or("").trim(), o.status);
    }
    Ok(())
}

/// The step of a round that says what is wrong with the fleet (`found`, from `troubles`) where the owner has set a
/// place for it: each trouble once, when it has lasted as long as the setting notice_after_s. What it did, for
/// diwan's log; nothing where nothing is due.
pub fn notify(s: &Store, vault: &dyn Vault, bin: &str, found: &[(String, String)], t: f64) -> Result<Option<String>> {
    // (every round says what it sees, also when that is nothing: a trouble it does not see has ended)
    let now_due = s.notices_seen(&found.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), t, s.cfgi("notice_after_s") as f64)?;
    let due: Vec<&(String, String)> = found.iter().filter(|f| now_due.contains(&f.0)).collect();
    if due.is_empty() {
        return Ok(None);
    }
    for (what, _) in &due {
        s.notice_tried(what, t)?;
    }
    let text = due.iter().map(|(_, line)| format!("kfk: {line}")).collect::<Vec<_>>().join("\n");
    let Some(url) = vault.get(WEBHOOK) else { return Ok(Some("notice not sent: no webhook is kept, or the token store cannot be read (kfk notify slack)".to_string())) };
    Ok(Some(match send(bin, &url, &text) {
        Ok(()) => {
            for (what, _) in &due {
                s.notice_sent(what, t)?;
            }
            s.event(None, "notice", &text);
            format!("said to the owner: {text}")
        }
        Err(e) => format!("notice not sent: {e}"),
    }))
}
