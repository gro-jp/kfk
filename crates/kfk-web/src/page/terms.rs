//! the page that shows the terminals of several nodes: the nodes to pick from, and a tile for each that is picked
use super::parts::{empty, state_badge, WHEN_QUIET};
use super::{icon, term_controls};
use crate::i18n::{msg, tr};
use crate::shell::{no_terminal, TermRow, TermsView};
use kfk_term::LEAST;
use maud::{html, Markup};

pub fn terms_page(v: &TermsView) -> Markup {
    html! {
        @if let Err(why) = v.usable { h1 { (tr("Terminals")) } (empty(tr(why))) }
        @else {
            div.terms data-full=(tr("Full screen")) data-exit-full=(tr("Exit full screen")) {
                div.terms-side {
                    h1 { (tr("Terminals")) }
                    section aria-labelledby="h-nodes" {
                        h2 #h-nodes { (tr("Nodes")) }
                        p.terms-all {
                            button.btn type="button" data-pick="up" { (tr("All that are up")) }
                            button.btn type="button" data-pick="none" { (tr("Clear the selection")) }
                        }
                        div #live hx-get="/part/terminals" hx-trigger=(format!("every 4s {WHEN_QUIET}")) hx-swap="innerHTML" { (terms_part(v)) }
                    }
                }
                section.terms-pane aria-label=(tr("Selected terminals")) data-connected=(tr("Connected: {items}")) data-disconnected=(tr("Disconnected: {items}")) data-refused=(tr("Not connected: {items}")) {
                    div.terms-bar {
                        (term_controls(tr("While you type in a terminal, the mouse wheel scrolls through its history; otherwise it scrolls the page. Scroll to the bottom or press q to resume typing. To select text, hold Option (macOS) or Shift while dragging.")))
                        button.btn type="button" data-terms-full aria-pressed="false" { (icon("fullscreen")) span { (tr("Full screen")) } }
                    }
                    p.empty.terms-none { (tr("Select a node to see its terminal here.")) }
                    div.terms-grid {}
                    // what became of the connections, said once for all of them
                    div.terms-news.sr-only role="status" {}
                }
            }
            noscript { (empty(tr("The terminal needs JavaScript."))) }
            link rel="stylesheet" href="/assets/xterm.css";
            link rel="stylesheet" href="/assets/terms.css";
            script src="/assets/xterm.js" {}
            script src="/assets/term.js" {}
            // (after app.js, which can still change what is on the page: a node is given one size, the one it keeps)
            script src="/assets/terms.js" defer {}
        }
    }
}

/// The nodes, each with a box to tick. Beside each stands its tile, in a template: the page script puts a copy of it
/// on the page when the box is ticked, so a refresh of this part never touches a terminal.
pub fn terms_part(v: &TermsView) -> Markup {
    html! {
        @if let Err(why) = v.usable { (empty(tr(why))) }
        @else if v.nodes.is_empty() { (empty(tr("No node has been started yet. Start the fleet with kfk up."))) }
        @else {
            ul.picks { @for n in &v.nodes { li data-watch=(format!("pick-{}", n.seat)) data-value=(n.state) {
                label {
                    input #{"pick-" (n.seat)} type="checkbox" value=(n.seat) data-up=[(n.state == "up").then_some("1")] aria-describedby=[(!n.on.is_empty()).then(|| format!("on-{}", n.seat))] autocomplete="off";
                    span.id { (n.seat) } " " (state_badge(&n.state))
                }
                @if !n.on.is_empty() { span.pick-on #{"on-" (n.seat)} title=(n.on) { (n.on) } }
                template data-tile=(n.seat) { (tile(n)) }
            } } }
        }
    }
}

/// One node's terminal among several: the parts of `term_part`, with a bar that fits a small tile. Its buttons say
/// their words in a title and to a screen reader, each with the node's name, since every tile has the same ones.
fn tile(n: &TermRow) -> Markup {
    let (seat, up) = (n.seat.as_str(), n.has_terminal());
    let of = |key: &str| msg(key, &[("seat", seat)]);
    let (typing, full, alone, close) = (of("Type in the terminal of {seat}"), of("Full screen: {seat}"), of("Open {seat} alone in a new tab"), of("Close {seat}"));
    html! {
        section.term.tile.term-why[!up] data-term=(seat) data-auto=(if up { "1" } else { "0" }) aria-labelledby=(format!("h-term-{seat}"))
            data-connecting=(tr("Connecting…")) data-connected=(tr("Connected.")) data-disconnected=(tr("Disconnected.")) data-refused=(tr("Not connected. {reason}"))
            data-unreachable=(tr("The web view is not answering.")) data-full=(full) data-exit-full=(of("Exit full screen: {seat}"))
            data-input=(of("Terminal input for {seat}")) data-too-fast=(tr("Output is too fast to announce. Review the rows above."))
            data-cols=(LEAST.0) data-rows=(LEAST.1) data-screen=(of("Terminal screen of {seat}")) {
            header.term-bar {
                h2 #{"h-term-" (seat)} { (seat) }
                span.term-status { (tr(if up { "Connecting…" } else { no_terminal(&n.state) })) }
                button type="button" data-term-connect hidden[up] aria-label=(of("Connect {seat}")) { (tr("Connect")) }
                button type="button" data-term-type disabled title=(typing) { (icon("terminal")) span.sr-only { (typing) } }
                button type="button" data-term-full aria-pressed="false" title=(full) { (icon("fullscreen")) span.sr-only { (full) } }
                a href=(format!("/shell/{seat}")) target="_blank" title=(alone) { (icon("open")) span.sr-only { (alone) } }
                button type="button" data-term-close title=(close) { (icon("close")) span.sr-only { (close) } }
            }
            // the page's own hint is out of sight while the tile fills the screen
            p.hint.term-keys { (tr("Type directly into the node. Press Ctrl+Shift+Enter to return to the terminal controls.")) }
            div.term-screen {}
        }
    }
}
