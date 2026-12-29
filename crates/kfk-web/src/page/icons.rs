//! Original single-stroke icons. A page carries each drawing once, even in a tree with thousands of rows.
use maud::{html, Markup};

/// kfk's mark, and the only drawing of it: the icon of the browser's tab and the logo beside the name are both this
/// file, and so is the logo wherever else one is shown. A page carries its text as it is, so the file holds a
/// drawing and nothing more: no style, no script, no id, no title.
pub const MARK: &str = include_str!("../../../../docs/images/kfk.svg");
/// The address at which a page names the mark as its icon. It carries the release: a browser keeps what it fetched
/// from an address for a day and a tab's icon for longer, so a drawing that changed with a release would not be
/// seen under the address of before.
pub const MARK_AT: &str = concat!("/assets/kfk.svg?v=", env!("CARGO_PKG_VERSION"));

const PATHS: &[(&str, &str)] = &[
    ("overview", "M3 4h8v9H3zM15 4h6v5h-6zM3 17h8v3H3zM15 13h6v7h-6z"),
    ("goals", "M3 3h6v6H3zM15 9h6v5h-6zM15 17h6v5h-6zM6 9v10h9M6 11.5h9"),
    ("board", "M3 4h4v16H3zM10 4h4v11h-4zM17 4h4v6h-4z"),
    ("grid", "M3 4h18v16H3zM3 9h18M3 14h18M9 4v16"),
    ("agents", "M6 7h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zM12 3v4M8 11v2m8-2v2m-7 3h6M2 12h2m16 0h2"),
    ("nodes", "M9 2h6v6H9zM2 16h6v6H2zM16 16h6v6h-6zM12 8v4m-7 4v-4h14v4"),
    ("terminals", "M7 7V3h15v13h-4M2 7h16v14H2zM6 11.5l2.5 2.5L6 16.5m5 0h4"),
    ("accounts", "M3 6h18v14H3zM3 10h18M7 15h4"),
    ("history", "M4 7a9 9 0 1 1-1 7M3 3v5h5m4-1v6l4 2"),
    ("analytics", "M3 3v18h18M8 17v-5m5 5V7m5 10v-7"),
    ("settings", "M3 6h11m4 0h3M3 12h3m4 0h11M3 18h9m4 0h5M18 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM10 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0zM16 18a2 2 0 1 1-4 0 2 2 0 0 1 4 0z"),
    ("language", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM3 12h18m-9-9c5 5 5 13 0 18-5-5-5-13 0-18z"),
    ("chevron", "m7 9 5 5 5-5"),
    ("narrow", "M3 4h18v16H3zM9 4v16M17 9l-3 3 3 3"),
    ("widen", "M3 4h18v16H3zM9 4v16M13.5 9l3 3-3 3"),
    // The lanes share one shape, a circle, and differ by what is in it. Stuck alone is an octagon: the one alarm.
    ("needs", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM9.6 9.4a2.5 2.5 0 1 1 3.4 2.3c-.6.3-1 .8-1 1.5v.3M12 16.6v.1"),
    ("stuck", "M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 7v6m0 3v.1"),
    ("flight", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM10 8.5v7l5.5-3.5z"),
    ("paused", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM10 9v6m4-6v6"),
    ("queued", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM12 7.5V12l3 2"),
    ("planned", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z"),
    ("done", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM7.5 12l3 3 6-6"),
    ("dropped", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM5.7 18.3 18.3 5.7"),
    ("off", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 12h8"),
    // states of a node or an account, kept apart from the lanes: Needs you is the owner's mark and no other
    ("limit", "M3.5 17a9 9 0 1 1 17 0M12 17l4-5.5M12 17v.1"),
    ("down", "M12 3v8M7.1 6.3a7.5 7.5 0 1 0 9.8 0"),
    ("unknown", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM7.5 12v.1M12 12v.1M16.5 12v.1"),
    ("blocked", "M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5zM12 15v2"),
    ("close", "m6 6 12 12M18 6 6 18"),
    ("copy", "M8 8h12v13H8zM16 4V3H3v13h1"),
    ("refresh", "M20 8a9 9 0 0 0-16 1m0-5v5h5m-5 7a9 9 0 0 0 16-1m0 5v-5h-5"),
    ("open", "M14 3h7v7m-1-6L10 14m0-9H4v15h15v-6"),
    ("collapse", "m7 4 5 5 5-5M7 20l5-5 5 5"),
    ("expand", "m7 9 5-5 5 5m-10 6 5 5 5-5"),
    ("fullscreen", "M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5"),
    ("filter", "M3 5h18l-7 8v5l-4 2v-7z"),
    ("terminal", "M2 4h20v16H2zM6 9l3 3-3 3m6 0h5"),
];

pub(super) fn symbols() -> Markup {
    html! {
        svg.symbols xmlns="http://www.w3.org/2000/svg" aria-hidden="true" focusable="false" width="0" height="0" {
            @for (name, d) in PATHS {
                symbol id=(format!("icon-{name}")) viewBox="0 0 24 24" { path d=(d) {} }
            }
        }
    }
}

pub fn icon(name: &str) -> Markup {
    html! { svg.icon aria-hidden="true" focusable="false" width="18" height="18" viewBox="0 0 24 24" { use href=(format!("#icon-{name}")) {} } }
}
