//! Original single-stroke icons. A page carries each drawing once, even in a tree with thousands of rows.
use maud::{html, Markup};

const PATHS: &[(&str, &str)] = &[
    ("brand", "M4 4v16m0-8h5l8-8M9 12l8 8m0-16h4m-4 16h4"),
    ("overview", "M3 4h8v9H3zM15 4h6v5h-6zM3 17h8v3H3zM15 13h6v7h-6z"),
    ("goals", "M3 3h6v6H3zM15 9h6v5h-6zM15 17h6v5h-6zM6 9v10h9M6 11.5h9"),
    ("board", "M3 4h4v16H3zM10 4h4v11h-4zM17 4h4v6h-4z"),
    ("grid", "M3 4h18v16H3zM3 9h18M3 14h18M9 4v16"),
    ("agents", "M6 7h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zM12 3v4M8 11v2m8-2v2m-7 3h6M2 12h2m16 0h2"),
    ("nodes", "M9 2h6v6H9zM2 16h6v6H2zM16 16h6v6h-6zM12 8v4m-7 4v-4h14v4"),
    ("accounts", "M3 6h18v14H3zM3 10h18M7 15h4"),
    ("history", "M4 7a9 9 0 1 1-1 7M3 3v5h5m4-1v6l4 2"),
    ("language", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM3 12h18m-9-9c5 5 5 13 0 18-5-5-5-13 0-18z"),
    ("chevron", "m7 9 5 5 5-5"),
    ("needs", "m12 3 9 9-9 9-9-9zM12 7.5v5m0 3v.1"),
    ("stuck", "M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 7v6m0 3v.1"),
    ("flight", "m7 4 13 8-13 8z"),
    ("paused", "M6 4h3v16H6zM15 4h3v16h-3z"),
    ("queued", "M4 5h16M4 11h12M4 17h7"),
    ("planned", "m12 3 9 9-9 9-9-9z"),
    ("done", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM7.5 12l3 3 6-6"),
    ("dropped", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM6 18 18 6"),
    ("off", "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 12h8"),
    ("close", "m6 6 12 12M18 6 6 18"),
    ("copy", "M8 8h12v13H8zM16 4V3H3v13h1"),
    ("refresh", "M20 8a9 9 0 0 0-16 1m0-5v5h5m-5 7a9 9 0 0 0 16-1m0 5v-5h-5"),
    ("open", "M14 3h7v7m-1-6L10 14m0-9H4v15h15v-6"),
    ("collapse", "m7 4 5 5 5-5M7 20l5-5 5 5"),
    ("expand", "m7 9 5-5 5 5m-10 6 5 5 5-5"),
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
