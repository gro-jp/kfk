//! the terminal component, and the page that holds only a terminal
use super::{icon, layout};
use crate::i18n::{msg, tr};
use crate::shell::{has_window, no_terminal, ShellView};
use kfk_term::LEAST;
use maud::{html, Markup};

/// A live terminal on `seat`. Connect immediately when it is up; otherwise its state says why there is none.
pub fn term_part(seat: &str, up: bool, state: &str, alone: bool) -> Markup {
    html! {
        section.term.term-max[alone].shell-alone[alone] data-term=(seat) data-auto=(if up { "1" } else { "0" }) aria-labelledby="h-term"
            data-connecting=(tr("Connecting…")) data-connected=(msg("Connected to {seat}.", &[("seat", seat)]))
            data-disconnected=(tr("Disconnected.")) data-refused=(tr("Not connected. {reason}"))
            data-unreachable=(tr("The web view is not answering.")) data-full=[(!alone).then(|| tr("Full screen"))] data-exit-full=[(!alone).then(|| tr("Exit full screen"))]
            data-input=(msg("Terminal input for {seat}", &[("seat", seat)])) data-too-fast=(tr("Output is too fast to announce. Review the rows above."))
            data-cols=(LEAST.0) data-rows=(LEAST.1) data-screen=(msg("Terminal screen of {seat}", &[("seat", seat)])) {
            header.term-bar {
                @if alone { h1 #h-term { (msg("{seat} terminal", &[("seat", seat)])) } } @else { h2 #h-term { (tr("Terminal")) } }
                span.term-status role="status" { @if up { (tr("Starting…")) } @else { (tr(no_terminal(state))) } }
                button type="button" data-term-connect hidden[up] { (tr("Connect")) }
                button type="button" data-term-type disabled { (icon("terminal")) (tr("Type in terminal")) }
                @if alone { a href=(format!("/node/{seat}")) { (msg("Back to {seat}", &[("seat", seat)])) } }
                @else {
                    button type="button" data-term-full aria-pressed="false" { (icon("fullscreen")) span { (tr("Full screen")) } }
                    a href=(format!("/shell/{seat}")) { (icon("open")) " " (tr("Open alone")) }
                }
            }
            (term_keys())
            div.term-screen {}
            (term_help(tr("The mouse wheel scrolls through history. Scroll to the bottom or press q to resume typing. To select text, hold Option (macOS) or Shift while dragging.")))
            noscript { p.empty { (tr("The terminal needs JavaScript.")) } }
            link rel="stylesheet" href="/assets/xterm.css";
            script src="/assets/xterm.js" {}
            script src="/assets/term.js" {}
        }
    }
}

/// the way out of a terminal is always in sight: Tab and Escape belong to the node while it has the keys
fn term_keys() -> Markup {
    html! { p #term-keys.hint.term-keys { (tr("Type directly into the node. Press Ctrl+Shift+Enter to return to the terminal controls.")) } }
}

/// the rest of the controls, folded away; `wheel` says what the mouse does, which is not the same on every page
fn term_help(wheel: &str) -> Markup {
    html! {
        details.term-help {
            summary { (tr("Terminal controls")) }
            p.hint { (tr("For keyboard scrollback, press your tmux prefix and then [. Use the arrow keys to scroll and q to return.")) }
            p.hint { (wheel) }
        }
    }
}

/// both, once above the terminals of a page that shows several
pub fn term_controls(wheel: &str) -> Markup {
    html! { (term_keys()) (term_help(wheel)) }
}

pub fn shell_page(v: &ShellView) -> Markup {
    let title = msg("{seat} terminal", &[("seat", &v.seat)]);
    layout(&title, "/nodes", html! {
        @match v.usable {
            Ok(()) => { (term_part(&v.seat, has_window(&v.state), &v.state, true)) }
            Err(why) => {
                h1 { (title) } p.empty { (tr(why)) } p { a href=(format!("/node/{}", v.seat)) { (msg("Back to {seat}", &[("seat", &v.seat)])) } }
            }
        }
    })
}
