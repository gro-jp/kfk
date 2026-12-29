//! The frame, navigation and shared controls around every page.
use super::{icon, icons::symbols, MARK, MARK_AT};
use crate::i18n::{lang, msg, narrow_rail, switch_url, tr};
use maud::{html, Markup, PreEscaped, DOCTYPE};

pub const NAV: [(&str, &str); 11] = [
    ("/", "Overview"), ("/goals", "Goals"), ("/board", "Board"), ("/grid", "Grid"), ("/agents", "Agents"), ("/nodes", "Nodes"), ("/terminals", "Terminals"), ("/accounts", "Accounts"),
    ("/analytics", "Analytics"), ("/history", "History"), ("/settings", "Settings"),
];

fn languages() -> Markup {
    let current = lang().code();
    let names = [("en", "English"), ("ja", "日本語"), ("tr", "Türkçe")];
    let name = names.iter().find(|(code, _)| *code == current).unwrap().1;
    html! {
        details.languages {
            summary aria-label=(msg("Language: {name}", &[("name", name)])) {
                (icon("language")) span { (name) } (icon("chevron"))
            }
            ul {
                @for (code, name) in names {
                    li { a href=(switch_url(code)) hreflang=(code) lang=(code) aria-current=[(code == current).then_some("true")] { (name) } }
                }
            }
        }
    }
}

/// The button that makes the rail of a wide window as narrow as its icons, and as wide as its words again. The page
/// script shows it, since it does the work, and says on it what a press would do.
fn rail_toggle() -> Markup {
    let (collapse, expand) = (tr("Collapse side bar"), tr("Expand side bar"));
    let (mark, words) = if narrow_rail() { ("widen", expand) } else { ("narrow", collapse) };
    html! {
        button.rail-toggle type="button" data-collapse=(collapse) data-expand=(expand) hidden { (icon(mark)) span { (words) } }
    }
}

/// Which kfk serves these pages. It stands twice in a page and is seen once: at the foot of the navigation where
/// that is a rail, at the foot of the page where it is not.
fn release() -> Markup {
    html! { p.release { "v" (env!("CARGO_PKG_VERSION")) } }
}

/// `title` is localized by the caller. `here` is the nav entry this page belongs to.
pub fn layout(title: &str, here: &str, body: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang=(lang().code()) class=[narrow_rail().then_some("rail-narrow")] {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                meta name="color-scheme" content="light dark";
                title { (msg("kfk: {page}", &[("page", title)])) }
                link rel="icon" type="image/svg+xml" sizes="any" href=(MARK_AT);
                link rel="stylesheet" href="/assets/app.css";
                script src="/assets/htmx.min.js" defer {}
                script src="/assets/app.js" defer {}
            }
            body {
                a.skip href="#main" { (tr("Skip to content")) }
                (symbols())
                header.top {
                    a.brand href="/" { span.brand-mark aria-hidden="true" { (PreEscaped(MARK.trim_end())) } span { "kfk" } span.brand-sub { "kun fayakoon" } }
                    nav aria-label=(tr("Main")) {
                        ul { @for (href, name) in NAV { li { a href=(href) aria-current=[(href == here).then_some("page")] {
                            (icon(&name.to_ascii_lowercase())) span { (tr(name)) }
                        } } } }
                    }
                    div.preferences {
                        button.refresh-toggle type="button" data-play=(tr("Resume updates")) data-pause=(tr("Pause updates")) hidden {
                            (icon("paused")) span { (tr("Pause updates")) }
                        }
                        (languages())
                        (rail_toggle())
                        (release())
                    }
                }
                main #main tabindex="-1" {
                    // shown by the page script while this tab holds its updates, above the page's title
                    p.paused-note hidden {
                        (icon("paused")) span { (tr("Updates are paused in this tab. What you see may be out of date.")) }
                        button.btn type="button" data-resume-updates { (icon("refresh")) (tr("Resume updates")) }
                    }
                    (body)
                }
                dialog #drawer.drawer role="dialog" aria-modal="true" aria-label=(tr("Ticket detail")) tabindex="-1" hidden
                    data-name=(tr("Ticket detail")) data-named=(tr("Ticket detail: {ticket} {title}")) {
                    div #drawer-body {} span #drawer-status .sr-only role="status" aria-live="polite" {}
                }
                // What a live update says: only what the reader needs to hear, at most once in ten seconds (app.js)
                div #live-status .sr-only role="status" aria-live="polite" data-needs=(tr("Needs you now: {items}")) data-answered=(tr("No longer waiting for you: {items}"))
                    data-stuck=(tr("Stuck now: {items}")) data-done=(tr("Done now: {items}")) {}
                template #copy-control {
                    button.copy type="button" data-copy=(tr("Copy {field}")) data-copied=(tr("Copied")) data-failed=(tr("Could not copy. Select the text to copy it.")) {
                        (icon("copy")) span { (tr("Copy")) }
                    }
                }
                footer { (icon("terminal")) span { (tr("Talk to cos in your terminal.")) } code { "kfk attach" } (release()) }
            }
        }
    }
}

pub fn error_page(status: u16, what: &str) -> Markup {
    layout(tr("Not here"), "", html! {
        div.error-page {
            span.error-code { (icon("stuck")) (status) }
            h1 { (tr(if status == 404 { "Not found" } else { "Something failed" })) }
            p { (what) }
            a.btn href="/" { (icon("overview")) (tr("Back to the overview")) }
        }
    })
}
