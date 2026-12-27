//! what the Settings page adds where a setting may be changed from it: a field and its buttons in each row, the
//! notice of a press, and what is shown in place of the tables when a press was not judged
use crate::i18n::{msg, tr};
use crate::model::{Notice, SettingRow};
use kfk_store::tune;
use maud::{html, Markup};

/// A click, but not the second of a double click. (A click made with the keyboard counts none, and htmx reads
/// what is 0 as not there: so it is "not more than one", and not "less than two", which would stop the keyboard.)
const ONCE: &str = "click[!(detail>1)]";

/// What presses Set: a click, and Enter in the field. The count of a click is the system's, kept by time and
/// place alone: where the time for a double click is set long, a press of its own on the same spot counts as a
/// second click, whatever was typed in between. So a click that counts more than one still presses where the
/// field holds something else than the row was drawn with. The second click of a double click does not, where
/// the first was answered: the answer has drawn the field again by then, and before it the press is not sent
/// anyway. Where the first got no answer, the field still holds what was typed and nothing is on its way, so the
/// second click asks once more for the same number.
fn pressed(field: &str) -> String {
    let typed = format!("document.getElementById('{field}').value!=document.getElementById('{field}').defaultValue");
    format!("click[!(detail>1)||{typed}], keydown[key=='Enter'&&!repeat&&!isComposing&&keyCode!=229] from:#{field}")
}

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
/// first has made the change, and the second would only be told that nothing was changed (`pressed`). Default is
/// there where the file names the setting. Neither button has a `name`, which the page script would add to what
/// is sent. The numbers are written as they are typed, with no separators. The field takes no more characters
/// than a number of 64 bits has digits, so that digits and nothing else are always read: a body of more than 64
/// bytes is not read at all, and its answer would tell someone who typed only digits to type digits.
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
            input id=(field) type="text" inputmode="numeric" autocomplete="off" maxlength="20" name="value" value=(holds) aria-label=(key) aria-describedby=(limits) autofocus[notice.is_some_and(|n| n.focus)];
            button.btn id=(format!("set-{key}")) type="button" hx-post=(format!("/setting/{key}/set")) hx-include=(format!("#{field}")) hx-trigger=(pressed(&field))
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
