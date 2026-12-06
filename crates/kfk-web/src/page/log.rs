//! a transcript, one page at a time
use crate::i18n::{msg, number, tr};
use crate::source::Log;
use crate::transcript::{clock, Entry};
use maud::{html, Markup};

fn entry(e: &Entry) -> Markup {
    let head = html! {
        @if !clock(&e.ts).is_empty() { time.e-time datetime=(e.ts) { (clock(&e.ts)) } " " } span.e-kind { (tr(e.kind.label())) }
        @if !e.title.is_empty() { " " span.e-title { (e.title) } } @if e.error { " " span.badge.st-bad { (tr("! error")) } }
    };
    html! {
        li.entry.{"k-" (e.kind.slug())} {
            @if e.kind.folded() && !e.body.is_empty() {
                @let count = e.body.lines().count();
                details { summary { (head) " " span.muted { (msg(if count == 1 { "{count} line" } else { "{count} lines" }, &[("count", &number(count as i64))])) } } pre { (e.body) } }
            }
            @else { div.e-head { (head) } @if !e.body.is_empty() { pre { (e.body) } } }
        }
    }
}

pub fn log_part(l: &Log, base: &str) -> Markup {
    let p = l.paging;
    let link = |page: usize, all: bool| format!("{base}?page={page}{}", if all { "&all=1" } else { "" });
    // why there is nothing, from what `kfk_logs::read` says: the two usual cases with the file they name, anything
    // else with the error itself
    let reason = l.origin.as_str();
    let (source, path) = match (reason, p.total) {
        ("disk", 1) => ("{count} line, read from disk.", ""),
        ("disk", _) => ("{count} lines, read from disk.", ""),
        ("archive", 1) => ("{count} line, read from the archive.", ""),
        ("archive", _) => ("{count} lines, read from the archive.", ""),
        _ => match (reason.strip_suffix(" is not on disk and the log archive is not running (kfk logs sync)"), reason.strip_suffix(" is neither on disk nor in the log archive")) {
            (Some(path), _) => ("{path} is not on disk, and the archive is offline. Start the archive with kfk logs sync.", path),
            (_, Some(path)) => ("{path} is neither on disk nor in the archive.", path),
            _ => ("The transcript could not be read: {reason}", ""),
        },
    };
    let said = msg(source, &[("count", &number(p.total as i64)), ("path", path), ("reason", reason)]);
    // a Japanese sentence ends in 。, after which no space is set; an error's own words end in anything
    let gap = if said.ends_with('。') { "" } else { " " };
    html! {
        section.log aria-labelledby="h-log" {
            h2 #h-log { (tr("Transcript")) }
            p.hint {
                (said) (gap)
                @if l.all { a href=(link(p.page, false)) { (tr("Hide bookkeeping lines")) } } @else { a href=(link(p.page, true)) { (tr("Show bookkeeping lines too")) } }
            }
            @if p.pages > 1 {
                nav.pager aria-label=(tr("Transcript pages")) {
                    @if p.page > 1 { a href=(link(1, l.all)) { (tr("« Oldest")) } a rel="prev" href=(link(p.page - 1, l.all)) { (tr("‹ Older")) } }
                    span { (msg("Page {page} of {pages}", &[("page", &number(p.page as i64)), ("pages", &number(p.pages as i64))])) }
                    @if p.page < p.pages { a rel="next" href=(link(p.page + 1, l.all)) { (tr("Newer ›")) } a href=(link(p.pages, l.all)) { (tr("Newest »")) } }
                }
            }
            @if l.entries.is_empty() { p.empty { (tr("Nothing to show on this page.")) } }
            @else { ol.entries { @for e in &l.entries { (entry(e)) } } }
        }
    }
}
