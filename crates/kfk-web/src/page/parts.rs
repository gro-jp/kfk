//! small pieces every page uses
use crate::lane::Lane;
use crate::i18n::{msg, number, percent, tr};
pub use crate::i18n::format::{date, dur, qty};
use crate::i18n::format::relative;
use super::icon;
use kfk_util::{now, stamp};
use maud::{html, Markup};

pub fn lane_badge(l: Lane) -> Markup {
    html! { span.badge.{"lane-" (l.slug())} title=(tr(l.hint())) { (icon(l.slug())) " " (tr(l.label())) } }
}

/// what the card and the page of a ticket say when it `waits_to_be_closed`
pub fn to_close() -> &'static str {
    tr("all the work under it is done; it waits to be closed")
}

/// a state word (up, pass, fail, running, …) with a mark, so colour is never the only signal
pub fn state_badge(state: &str) -> Markup {
    let (class, mark) = match state {
        "up" | "pass" | "done" | "on" => ("ok", "done"),
        "running" => ("go", "flight"),
        "fail" | "failed" | "dead" | "error" | "lost" => ("bad", "stuck"),
        "limit" | "blocked" | "down" | "unknown" => ("warn", state),
        "paused" => ("off", "paused"),
        "todo" => ("wait", "queued"),
        _ => ("off", "off"),
    };
    html! { span.badge.{"st-" (class)} { (icon(mark)) " " (tr(state)) } }
}

/// a percentage as a bar with its number beside it
pub fn meter(pct: Option<f64>, what: &str) -> Markup {
    match pct {
        None => html! { span.muted { (tr("unknown")) } },
        Some(p) => {
            let p = p.clamp(0.0, 100.0);
            let level = if p >= 95.0 { "bad" } else if p >= 80.0 { "warn" } else { "ok" };
            html! {
                span.meter role="meter" aria-label=(what) aria-valuemin="0" aria-valuemax="100" aria-valuenow=(format!("{p:.0}")) aria-valuetext=(percent(p, 0)) {
                    span.bar.{"m-" (level)} style=(format!("transform:scaleX({})", p / 100.0)) {}
                }
                " " span.num { (percent(p, 0)) }
            }
        }
    }
}

pub fn when(ts: Option<f64>) -> Markup {
    match ts.filter(|t| *t > 0.0) {
        None => html! { span.muted { "–" } },
        Some(t) => {
            let (ago, full) = (relative((now() - t) as i64), date(t));
            html! { time datetime=(stamp(t, "%Y-%m-%dT%H:%M:%S%z")) title=(full) aria-label=(msg("{relative} ({date})", &[("relative", &ago), ("date", &full)])) { (ago) } }
        }
    }
}

/// `when`, with the full date written out too: where the exact time matters, it must not need a mouse to be read
pub fn when_full(ts: Option<f64>) -> Markup {
    match ts.filter(|t| *t > 0.0) {
        None => html! { span.muted { "–" } },
        Some(t) => {
            let text = msg("{relative} ({date})", &[("relative", &relative((now() - t) as i64)), ("date", &date(t))]);
            html! { time datetime=(stamp(t, "%Y-%m-%dT%H:%M:%S%z")) { (text) } }
        }
    }
}

pub fn clock(ts: Option<f64>) -> Markup {
    match ts.filter(|t| *t > 0.0) {
        None => html! { span.muted { "–" } },
        Some(t) => html! { time datetime=(stamp(t, "%Y-%m-%dT%H:%M:%S%z")) { (date(t)) } },
    }
}

pub fn tok(n: i64) -> Markup {
    html! { span.num title=(msg("{count} weighted tokens", &[("count", &number(n))])) { (qty(n)) } }
}

/// Insert an already escaped link or badge into a translated sentence.
pub fn with_markup(message: &str, placeholder: &str, value: Markup) -> Markup {
    let (before, after) = tr(message).split_once(placeholder).expect("translated message must contain its placeholder");
    html! { (before) (value) (after) }
}

/// Who wrote an event: a node by its name, or the owner at the command line, said in the page's language.
pub fn by(actor: &str) -> &str {
    if actor == "owner" { tr("owner") } else { actor }
}

pub fn completed(done: usize, total: usize) -> String {
    msg("{done} of {total} done", &[("done", &number(done as i64)), ("total", &number(total as i64))])
}

/// A ticket by its label (`G-1`, `M-2`, `T-3`, `T-3.1`). A click shows it in the drawer beside the page; the link
/// itself leads to the ticket's own page (a new tab, a copied address).
pub fn task_link(label: &str) -> Markup {
    opens(label, html! { (label) }, "id", None)
}

/// A link with any text that opens a ticket in the drawer. `id` names the link where its part of the page is
/// refreshed in place, so that a keyboard user's focus is still on it afterwards.
pub fn opens(label: &str, text: Markup, class: &str, id: Option<String>) -> Markup {
    html! { a id=[id] class=(class) href=(format!("/task/{label}")) hx-get=(format!("/part/item/{label}")) hx-target="#drawer-body" hx-swap="innerHTML" hx-sync="#drawer-body:replace" { (text) } }
}

/// when a part of the page may refresh itself: not while the reader has text selected, and not in the seconds
/// after a button was pressed, so that what it did can be read (the page script decides; without it, always)
pub const WHEN_QUIET: &str = "[window.kfkQuiet ? kfkQuiet() : true]";

/// the kind of a ticket as a small word beside its label
pub fn kind_tag(kind: &str) -> Markup {
    html! { span.kind.{"kind-" (kind)} { (tr(kfk_store::kind_name(kind))) } }
}

/// how many agents are at work beneath a ticket: a phrase, set in the text face, not in the one for figures
pub fn running(count: usize) -> Markup {
    html! { span.running { (msg("{count} running", &[("count", &number(count as i64))])) } }
}

/// how far a ticket that holds others is: a bar and `done/total`
pub fn progress(done: usize, total: usize) -> Markup {
    html! {
        @if total > 0 {
            span.meter role="meter" aria-label=(tr("done")) aria-valuetext=(completed(done, total)) aria-valuemin="0" aria-valuemax=(total) aria-valuenow=(done) { span.bar.m-ok style=(format!("transform:scaleX({})", done as f64 / total as f64)) {} }
            " " span.num { (number(done as i64)) "/" (number(total as i64)) }
        }
    }
}

pub fn dash(s: &str) -> &str {
    if s.trim().is_empty() { "–" } else { s }
}

/// a labelled block of preformatted text on a page, under the page's heading; nothing when the text is empty
pub fn block(title: &str, text: &str) -> Markup {
    html! { @if !text.trim().is_empty() { section.block { h2 { (title) } pre { (text.trim()) } } } }
}

/// the same in the drawer, where it stands under the ticket's title
pub fn block_under(title: &str, text: &str) -> Markup {
    html! { @if !text.trim().is_empty() { section.block { h3 { (title) } pre { (text.trim()) } } } }
}

/// A number with its label: `value` as it is set, `shown` the words it shows. A live update marks the card only when
/// those words change: not its note, and not what only a tooltip in `value` says (the exact count behind 55k, which
/// moves with every turn an agent records).
pub fn stat(label: &str, shown: &str, value: Markup, note: &str) -> Markup {
    html! { div.stat data-watch=(label) data-value=(shown) { div.stat-v { (value) } div.stat-l { (label) } @if !note.is_empty() { div.stat-n { (note) } } } }
}

pub fn empty(text: &str) -> Markup {
    html! { p.empty { (text) } }
}
