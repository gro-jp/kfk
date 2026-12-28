//! the number settings: what each is at, what it does, and when a change of it applies (what the page adds where
//! a setting may be changed from it is in `tune`)
use super::parts::*;
use crate::i18n::{lang, msg, number, tr, Lang};
use crate::model::{Fresh, SettingRow, SettingsView};
use super::tune::{setting_control, setting_how};
use kfk_store::tunable::{Group, Unit};
use maud::{html, Markup};

/// What each setting does, and when a change of it applies, as the code that reads it has it; a sentence or two
/// each, and docs/configuration.md says the rest. No setting stops an agent or a check that runs; those that
/// reach a task that waits or a node that is up say so. (`{grown}` and `{pickup}` are the keeper's own numbers.)
const WORDS: [(&str, &str, &str); 27] = [
    ("max_orchestrators", "How many orchestrators may be up at once: kfk starts them under the names o1 up to this number. Lowering it stops none, and kfk orch start does not count one that is up under a higher name; kfk status counts every one that is up.",
        "A change applies at the next kfk orch start. cos is told the number when its own node next starts; kfk status shows it at once."),
    ("max_agents", "How many agents may run at once, across all streams. An attempt whose check is waiting is not counted. Lowering it stops none.",
        "A change applies at once, also to tasks that are waiting for a place: they ask again every second."),
    ("max_attempts", "How many attempts a task gets before it is failed. A task that was given a number of its own keeps it.",
        "A change applies at once, also to tasks that are waiting: one that has used up the new number is failed. An attempt that is running is not stopped, and raising the number brings back no task that has failed."),
    ("timeout_s", "How many seconds an agent may run in one attempt; it is then stopped, and the check runs on what it left. A task that was given a time limit of its own keeps it.",
        "A change applies from the next attempt. An agent that is running keeps what it began with."),
    ("check_timeout_s", "How many seconds a check may run. Past that it counts as failed.",
        "A change applies from the next check that starts, also one that is run again. A check that is running keeps its limit."),
    ("check_retry_s", "A check that says \"not yet\" is run again after this many seconds, without an agent.",
        "A change applies from the next pause between two runs of a check. A pause that is under way keeps its length."),
    ("check_wait_s", "How many seconds a check may go on saying \"not yet\" before its task is set aside as blocked. 0: it is not run again.",
        "A change applies the next time a check first says \"not yet\". A wait that is under way keeps its length."),
    ("node_fresh", "The session of cos or an orchestrator is replaced by a new one once its context has reached this many tokens, or it was compacted in the middle of a turn: the node writes a hand-off, and a new session picks the work up. 0: no session is replaced for the size it has grown to, or for being compacted; a node that starts still gives up a session that leaves no room in what its model takes.",
        "A change applies at once: from a node's next tool call or end of turn on, a session that has reached the new number is due for a new one, once it has grown by {grown} tokens since its first step on the work, or by {pickup} since kfk first saw it where it has taken none; so is one that was compacted in the middle of a turn, whatever its size (also while this was 0); the node hands over as its turn ends. A node that was already told to hand over still does. kfk up, and diwan after a node's Claude Code has exited, start a new session in place of one that is due; a node that is moved to another account keeps such a session until its next turn ends, where it leaves room in what its model takes there."),
    ("node_age_h", "The session of cos or an orchestrator is replaced once it is this many hours old, as a turn ends. 0: a session is kept for any time.",
        "A change applies as each node's next turn ends: a session that is as old as the new number is replaced then."),
    ("node_compactions", "A session that was compacted this many times in one turn is replaced in the middle of that turn, without a hand-off. 0: never for that.",
        "A change applies in diwan's next round, also to a node that is in the middle of a turn: a session that was compacted that often in the turn is replaced then."),
    ("cos_compact", "The session of cos compacts its context when it reaches this many tokens, and no later than where its model ends.",
        "A change applies when a node next starts. A node that is up keeps the size it was started with; kfk fresh gives it a new session."),
    ("orch_compact", "The session of an orchestrator compacts its context when it reaches this many tokens, and no later than where its model ends.",
        "A change applies when a node next starts. A node that is up keeps the size it was started with; kfk fresh gives it a new session."),
    ("agent_compact", "An agent's session compacts its context when it reaches this many tokens, and no later than where its model ends.",
        "A change applies from the next attempt. An agent that is running keeps what it began with."),
    ("agent_max_util", "An account that has used this percentage or more of a usage window that counts for the agent's model gets no new agent. An account of which nothing is known is not passed over.",
        "A change applies at once, also to tasks that are waiting for an account. An agent that is running stays on its account."),
    ("node_max_util", "A node whose account has used this percentage or more of a usage window that counts for the node's model is moved to an account with room, and started again there with its session kept.",
        "A change applies in diwan's next round, also to nodes that are up, and wherever a node is placed: kfk up, kfk orch start, kfk swap."),
    ("probe_fresh_s", "What an account said of its usage is used as it is for this many seconds; after that the account of a node that is up is asked again.",
        "A change applies in diwan's next round, and at the next command that places a node: kfk up, kfk orch start, kfk swap."),
    ("probe_every_s", "While a node is up, diwan asks every other account how much it has used once in this many seconds. 0: never by itself.",
        "A change applies in diwan's next round."),
    ("capacity_wait_s", "How many seconds a task waits for an account's window to reset when no account has room, before it is blocked. 0: blocked at once.",
        "A change applies at once, also to tasks that are waiting now: the time a task has waited counts."),
    ("key_run_usd", "Up to how much one agent may cost that runs on an API key: Claude Code ends its session there, by its own estimate. As much of the amount that the key was turned on with is set aside for each such agent while it is at work.",
        "A change applies from the next attempt. An agent that is running keeps the limit it began with."),
    ("worktree_wait_s", "How many seconds a task waits for its worktree while git is still making it, before the task is blocked. 0: blocked at once.",
        "A change applies at once, also to tasks that are waiting now: the time a task has waited counts."),
    ("diwan_every", "How many seconds diwan waits between two of its rounds.",
        "A change applies after diwan's next round: the wait it is in keeps its length."),
    ("orch_idle_s", "An orchestrator that has had no open task for this many seconds is stopped, also a new one that was given none in that time.",
        "A change applies in diwan's next round, also to an orchestrator that is idle now: the time it has had no open task counts."),
    ("notice_after_s", "How many seconds a trouble of the fleet has to last before diwan sends a notice of it. Notices are sent only once kfk notify slack has turned them on.",
        "A change applies in diwan's next round, also to a trouble that is being counted now."),
    ("tidy_after_days", "How many days a task has to be closed before kfk tidy removes its worktrees.",
        "A change applies at the next kfk tidy, also the one that diwan starts once a day where that is turned on."),
    ("down_wait_s", "How many seconds kfk down waits for a node that is in the middle of a turn to end it, before it stops the node as it is. 0: every node is stopped at once.",
        "A change applies at the next kfk down. kfk down --nodes stops every node at once, whatever the number."),
    ("orch_skills_list", "The room, in characters, that Claude Code is given for the list of skills an orchestrator is shown: descriptions are cut to fit, every skill is still named, and skills of the user and of the project may keep theirs, so the list can be longer. 0: the list as Claude Code makes it. cos is not affected.",
        "A change applies when an orchestrator's node next starts."),
    ("agent_skills_list", "The room, in characters, that Claude Code is given for the list of skills an agent is shown: descriptions are cut to fit, every skill is still named, and skills of the user and of the project may keep theirs, so the list can be longer. 0: the list as Claude Code makes it.",
        "A change applies from the next attempt. An agent that is running keeps what it began with."),
];

/// what a setting does, and when a change of it applies
fn words(key: &str) -> (&'static str, &'static str) {
    WORDS.iter().find(|w| w.0 == key).map_or(("", ""), |w| (w.1, w.2))
}

/// a heading's id in the page, and its words: those of docs/configuration.md, word for word, where the rest is said
fn heading(g: Group) -> (&'static str, &'static str) {
    match g {
        Group::Fleet => ("h-fleet", "Fleet shape"),
        Group::Attempts => ("h-attempts", "Attempts and time"),
        Group::Context => ("h-context", "Context size"),
        Group::Accounts => ("h-accounts", "Accounts and limits"),
        Group::Worktrees => ("h-worktrees", "Worktrees"),
        Group::Diwan => ("h-diwan", "diwan"),
        Group::Flags => ("h-flags", "Flags passed to Claude Code"),
    }
}

/// a value with what it counts, as it is written: `450000 tokens`, `97%`, `3`
fn counted(r: &SettingRow) -> String {
    let one = r.value == "1";
    let key = match r.t.unit {
        Unit::Tokens => if one { "{count} token" } else { "{count} tokens" },
        Unit::Characters => if one { "{count} character" } else { "{count} characters" },
        Unit::Seconds => if one { "{count} second" } else { "{count} seconds" },
        Unit::Hours => if one { "{count} hour" } else { "{count} hours" },
        Unit::Days => if one { "{count} day" } else { "{count} days" },
        Unit::Percent => "{count}%",
        Unit::Dollars => if one { "{count} US dollar" } else { "{count} US dollars" },
        Unit::Count => "{count}",
    };
    msg(key, &[("count", &r.value)])
}

/// What becomes of a number that kfk does not go by as it is written: one that is not whole, of which kfk takes
/// the whole part, and one below the least of its setting (`SettingRow::n`, `tunable::LEAST`). Claude Code is given
/// the size at which a session compacts as it is written, and the room for a list of skills too, where kfk hands
/// one over at all (above 0).
fn not_whole(r: &SettingRow) -> String {
    let handed = match r.t.unit {
        Unit::Tokens => r.t.key != "node_fresh",
        Unit::Characters => r.n > 0,
        _ => false,
    };
    match handed {
        true => tr("Claude Code is given the number as it is written.").to_string(),
        false => msg("kfk goes by {number}.", &[("number", &r.n.to_string())]),
    }
}

/// what `node_fresh` comes to, under its sentence: by the settings for a node that starts now, and for a node that
/// is up by what that node goes by
fn comes_to(fresh: &[Fresh]) -> Markup {
    let line = |f: &Fresh| {
        let key = match (f.up, f.who.as_str()) {
            (true, _) => "{seat} is up and compacts at {compacts} tokens, by what it was started with or what its model takes: it is replaced at {at}.",
            (false, "cos") => "By the settings, a session of cos that starts from now on compacts at {compacts} tokens and is replaced at {at}.",
            (false, _) => "By the settings, a session of an orchestrator that starts from now on compacts at {compacts} tokens and is replaced at {at}.",
        };
        msg(key, &[("seat", &f.who), ("compacts", &number(f.compacts)), ("at", &number(f.at))])
    };
    html! {
        @if !fresh.is_empty() {
            p.hint { (msg("Where a session compacts sooner, kfk replaces it sooner: it keeps {room} tokens free below that size for the hand-off, or three tenths of the size where that is more. A model that takes fewer tokens than the size set for it compacts where it ends.", &[("room", &number(kfk_diwan::ROOM))])) }
            ul.plain.comes { @for f in fresh { li { (line(f)) } } }
        }
    }
}

/// One setting: its key, what it is at, what it does. (The roles say what the elements are already. They are
/// written out because a narrow window shows each setting as a block under its key, and a browser may take a table
/// that is laid out as blocks for no table at all.)
fn row(r: &SettingRow, v: &SettingsView) -> Markup {
    let (what, when) = words(r.t.key);
    html! {
        tr id=(format!("s-{}", r.t.key)) role="row" {
            th scope="row" role="rowheader" { span.id { (r.t.key) } }
            td.value role="cell" {
                p { span.num { (counted(r)) } @if r.t.unit == Unit::Seconds && r.n >= 60 { @if lang() != Lang::Ja { " " } span.muted { (msg("({time})", &[("time", &dur(r.n as f64))])) } } }
                @if r.value != r.n.to_string() { p.hint { (not_whole(r)) } }
                p.hint { @if r.set { (msg("Set in the file; the default is {default}.", &[("default", r.default)])) } @else { (tr("The default.")) } }
                @if v.change.is_ok() { (setting_control(r, v.notice.as_ref().filter(|n| n.key == r.t.key))) }
            }
            td.what role="cell" {
                p { (tr(what)) }
                p.hint { (msg(when, &[("grown", &number(kfk_diwan::GROWN)), ("pickup", &number(kfk_diwan::PICKUP))])) }
                @if r.t.key == "node_fresh" { (comes_to(&v.fresh)) }
            }
        }
    }
}

/// The page. Where a setting may be changed from it, a press is answered with the part again, which takes the
/// place of the one that is shown. A press while the answer to another is on its way is not sent: the web view
/// makes a change whether its answer is waited for or not, so two on their way could be made in either order,
/// and the page would show the answer to one of them. The page script is handed what to say of a press that
/// got no answer.
pub fn settings_page(v: &SettingsView) -> Markup {
    let on = v.change.is_ok();
    html! {
        h1 { (tr("Settings")) }
        div #settings hx-target=[on.then_some("#settings")] hx-swap=[on.then_some("innerHTML")] hx-sync=[on.then_some("#settings:drop")] data-unreachable=[on.then_some(tr("The web view is not answering."))] { (settings_part(v)) }
    }
}

/// what is inside `div#settings`: the page shows it, and so does every answer to a press that was judged
pub fn settings_part(v: &SettingsView) -> Markup {
    html! {
        p.hint { (tr("The numbers kfk goes by: sizes, limits, waits and intervals. A setting is at its default unless the settings file names it.")) }
        p.file { (with_markup("Settings file: {file}", "{file}", html! { code { (v.file) } })) @if let Some(link) = &v.link { " " (with_markup("kfk reads it through the link {link}.", "{link}", html! { code { (link) } })) } }
        p.hint { (tr("To change a setting, type kfk config <key> <value> in a terminal; kfk config <key> --unset gives it its default again. The extra flags that nodes and agents are started with, tools, models, paths, addresses, ports and switches are not shown here: kfk config lists every setting.")) }
        @match v.change { Ok(()) => { (setting_how()) }, Err(why) => { p.hint { (why) } } }
        @for (g, rows) in &v.groups {
            @let (id, name) = heading(*g);
            section aria-labelledby=(id) { h2 id=(id) { (tr(name)) }
                div.tablewrap role="region" aria-labelledby=(id) tabindex="0" {
                    table.settings role="table" aria-labelledby=(id) {
                        caption.sr-only { (tr(name)) }
                        thead role="rowgroup" { tr role="row" { @for label in ["Setting", "Value", "What it does"] { th scope="col" role="columnheader" { (tr(label)) } } } }
                        tbody role="rowgroup" { @for r in rows { (row(r, v)) } }
                    }
                }
            }
        }
    }
}
