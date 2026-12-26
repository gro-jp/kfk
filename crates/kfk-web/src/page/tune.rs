//! what the Settings page adds where a setting may be changed from it: a field and its buttons in each row, the
//! notice of a press, and what is shown in place of the tables when a press was not judged
use crate::i18n::{msg, tr};
use crate::model::{Notice, SettingRow};
use kfk_store::tune;
use maud::{html, Markup};

/// A click, but not the second of a double click. (A click made with the keyboard counts none, and htmx reads
/// what is 0 as not there: so it is "not more than one", and not "less than two", which would stop the keyboard.)
const ONCE: &str = "click[!(detail>1)]";

/// said once above the tables, where a setting may be changed from the page
pub fn setting_how() -> Markup {
    html! {
        p.hint { (tr("Each number can also be set here, within the limits given under its field; Default gives a setting its default again. A change is written to the settings file at once and listed under History.")) }
        noscript { p.empty { (tr("Setting a number here needs JavaScript.")) } }
    }
}

/// The field and the buttons of one setting, under its value, which stays as text above them.
///
/// The field holds the number that is in force where a page may set that number, and nothing where it may not (a
/// number that is not whole, or one outside what a page sets; the line under the field says what that is). Set
/// sends the field alone, and Enter in the field presses it: not a key that is held down, and not the Enter that
/// ends the composition of an input method (which Chrome and Firefox mark as composing, and Safari sends after
/// the composition has ended, with the key code 229). The second click of a double click presses nothing: the
/// first has made the change, and the second would only be told that nothing was changed. Default is there
/// where the file names the setting. Neither button has a `name`, which the page script would add to what is
/// sent. The numbers are written as they are typed, with no separators.
///
/// The field is named by its setting's key, and each button by its word and the key. A notice that the value was
/// not taken is an alert; one of a change that was made is said by the page script, in a place that stays.
pub fn setting_control(r: &SettingRow, notice: Option<&Notice>) -> Markup {
    let key = r.t.key;
    let (field, limits) = (format!("v-{key}"), format!("b-{key}"));
    let holds = if tune::set(key, &r.value).is_ok() { r.value.as_str() } else { "" };
    let within = if r.t.zero { "From {from} to {to}, or 0." } else { "From {from} to {to}." };
    html! {
        div.tune {
            input id=(field) type="text" inputmode="numeric" autocomplete="off" name="value" value=(holds) aria-label=(key) aria-describedby=(limits) autofocus[notice.is_some_and(|n| n.focus)];
            button.btn id=(format!("set-{key}")) type="button" hx-post=(format!("/setting/{key}/set")) hx-include=(format!("#{field}")) hx-trigger=(format!("{ONCE}, keydown[key=='Enter'&&!repeat&&!isComposing&&keyCode!=229] from:#{field}"))
                aria-label=(msg("Set {key}", &[("key", key)])) { (tr("Set")) }
            @if r.set {
                button.btn id=(format!("unset-{key}")) type="button" hx-post=(format!("/setting/{key}/unset")) hx-trigger=(ONCE) aria-label=(msg("Default ({default}) for {key}", &[("default", r.default), ("key", key)])) { (msg("Default ({default})", &[("default", r.default)])) }
            }
        }
        p.hint id=(limits) { (msg(within, &[("from", &r.t.from.to_string()), ("to", &r.t.to.to_string())])) }
        @if let Some(n) = notice { @if n.bad { p.notice.bad role="alert" { (n.words) } } @else { p.notice { (n.words) } } }
    }
}

/// What the Settings page shows in place of its tables when a press was refused, asked for what there is not, or
/// ran into an error: the reason, and the way back to the page, which takes the keyboard (the field or the button
/// that had it is gone).
pub fn setting_refused(why: &str) -> Markup {
    html! {
        p.notice.bad role="alert" { (why) }
        p { a href="/settings" autofocus { (tr("Show the settings again")) } }
    }
}
