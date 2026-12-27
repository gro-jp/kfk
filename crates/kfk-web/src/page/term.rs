//! the terminal component, and the page that holds only a terminal
use super::{icon, layout};
use crate::i18n::{msg, tr};
use crate::shell::ShellView;
use kfk_term::LEAST;
use maud::{html, Markup};

/// A live terminal on `seat`. Connect immediately when it is up.
pub fn term_part(seat: &str, up: bool, alone: bool) -> Markup {
    html! {
        section.term.term-max[alone].shell-alone[alone] data-term=(seat) data-auto=(if up { "1" } else { "0" }) aria-labelledby="h-term"
            data-connecting=(tr("Connecting…")) data-connected=(msg("Connected to {seat}.", &[("seat", seat)]))
            data-disconnected=(tr("Disconnected.")) data-refused=(tr("Not connected. {reason}"))
            data-unreachable=(tr("The web view is not answering.")) data-full=[(!alone).then(|| tr("Full screen"))] data-exit-full=[(!alone).then(|| tr("Exit full screen"))]
            data-input=(msg("Terminal input for {seat}", &[("seat", seat)])) data-too-fast=(tr("Output is too fast to announce. Review the rows above."))
            data-cols=(LEAST.0) data-rows=(LEAST.1) data-screen=(msg("Terminal screen of {seat}", &[("seat", seat)])) {
            header.term-bar {
                @if alone { h1 #h-term { (msg("{seat} terminal", &[("seat", seat)])) } } @else { h2 #h-term { (tr("Terminal")) } }
                span.term-status role="status" { @if up { (tr("Starting…")) } @else { (tr("The node is not up.")) } }
                button type="button" data-term-connect hidden[up] { (tr("Connect")) }
                button type="button" data-term-type disabled { (icon("terminal")) (tr("Type in terminal")) }
                @if alone { a href=(format!("/node/{seat}")) { (msg("Back to {seat}", &[("seat", seat)])) } }
                @else {
                    button type="button" data-term-full aria-pressed="false" { (icon("fullscreen")) span { (tr("Full screen")) } }
                    a href=(format!("/shell/{seat}")) { (icon("open")) " " (tr("Open alone")) }
                }
            }
            // the way out of the terminal is always in sight: Tab and Escape belong to the node while it has the keys
            p #term-keys.hint.term-keys { (tr("Type directly into the node. Press Ctrl+Shift+Enter to return to the terminal controls.")) }
            div.term-screen {}
            details.term-help {
                summary { (tr("Terminal controls")) }
                p.hint { (tr("For keyboard scrollback, press your tmux prefix and then [. Use the arrow keys to scroll and q to return.")) }
                p.hint { (tr("The mouse wheel scrolls through history. Scroll to the bottom or press q to resume typing. To select text, hold Option (macOS) or Shift while dragging.")) }
            }
            noscript { p.empty { (tr("The terminal needs JavaScript.")) } }
            link rel="stylesheet" href="/assets/xterm.css";
            script src="/assets/xterm.js" {}
            script src="/assets/xterm-addon-fit.js" {}
            script src="/assets/term.js" {}
        }
    }
}

pub fn shell_page(v: &ShellView) -> Markup {
    let title = msg("{seat} terminal", &[("seat", &v.seat)]);
    layout(&title, "/nodes", html! {
        @match v.usable {
            Ok(()) => { (term_part(&v.seat, matches!(v.state.as_str(), "up" | "dead"), true)) }
            Err(why) => {
                h1 { (title) } p.empty { (tr(why)) } p { a href=(format!("/node/{}", v.seat)) { (msg("Back to {seat}", &[("seat", &v.seat)])) } }
            }
        }
    })
}
