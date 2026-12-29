//! Language belongs to the request, including the blocking thread that renders its page.
pub mod format;
use axum::extract::{Query, Request};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Lang {
    #[default]
    En,
    Ja,
    Tr,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ja => "ja",
            Self::Tr => "tr",
        }
    }

    fn parse(tag: &str) -> Option<Self> {
        [Self::En, Self::Ja, Self::Tr].into_iter().find(|lang| lang.code().eq_ignore_ascii_case(tag.split('-').next().unwrap_or_default()))
    }

    /// Render a standalone view with the same locale scope as an HTTP request.
    pub fn with<T>(self, f: impl FnOnce() -> T) -> T {
        CURRENT.sync_scope(Context { language: self, ..Default::default() }, f)
    }
}

#[derive(Clone, Default)]
struct Context {
    language: Lang,
    query: BTreeMap<String, String>,
    narrow: bool,
}

tokio::task_local! { static CURRENT: Context; }

pub fn lang() -> Lang {
    CURRENT.try_with(|ctx| ctx.language).unwrap_or_default()
}

/// Whether the reader made the navigation rail as narrow as its icons (the page script keeps that in a cookie): the
/// server draws a page so from the start, or it would jump from wide to narrow each time one is opened.
pub fn narrow_rail() -> bool {
    CURRENT.try_with(|ctx| ctx.narrow).unwrap_or_default()
}

pub(crate) fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> tokio::task::JoinHandle<T> {
    let ctx = CURRENT.try_with(Clone::clone).unwrap_or_default();
    tokio::task::spawn_blocking(move || CURRENT.sync_scope(ctx, f))
}

fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default()
}

fn preferred(accept: &str) -> Option<Lang> {
    let mut best = None;
    let mut weight = 0.0;
    for entry in accept.split(',') {
        let (tag, params) = entry.trim().split_once(';').unwrap_or((entry.trim(), ""));
        let q = if params.is_empty() { 1.0 } else { params.trim().strip_prefix("q=").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0) };
        if let Some(language) = Lang::parse(tag.trim()) {
            if q > weight && q <= 1.0 {
                best = Some(language);
                weight = q;
            }
        }
    }
    best
}

pub(crate) async fn negotiate(req: Request, next: Next) -> Response {
    let Query(mut query) = Query::<BTreeMap<String, String>>::try_from_uri(req.uri()).unwrap_or_default();
    let path = req.uri().path();
    let page = !["/assets/", "/part/", "/item/", "/setting/", "/ws/"].iter().any(|prefix| path.starts_with(prefix));
    let headers = req.headers();
    let explicit = query.remove("lang").and_then(|s| Lang::parse(&s));
    let hx = header_text(headers, "hx-request") == "true";
    let fragment = hx.then(|| Lang::parse(header_text(headers, "x-kfk-language"))).flatten();
    let cookie = header_text(headers, "cookie").split(';').find_map(|pair| pair.trim().strip_prefix("kfk_lang=").and_then(Lang::parse));
    let narrow = header_text(headers, "cookie").split(';').any(|pair| pair.trim() == "kfk_rail=narrow");
    let language = explicit.or(fragment).or(cookie).or_else(|| preferred(header_text(headers, "accept-language"))).unwrap_or_default();
    let mut response = CURRENT.scope(Context { language, query, narrow }, next.run(req)).await;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_LANGUAGE, HeaderValue::from_static(language.code()));
    headers.append(header::VARY, HeaderValue::from_static("Accept-Language, Cookie, X-Kfk-Language"));
    if explicit.is_some() && !hx && page {
        let cookie = format!("kfk_lang={}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly", language.code());
        headers.append(header::SET_COOKIE, cookie.parse().unwrap());
    }
    response
}

pub fn switch_url(code: &str) -> String {
    let mut url = format!("?lang={code}");
    let _ = CURRENT.try_with(|ctx| {
        for (key, value) in &ctx.query {
            url.push_str(&format!("&{}={}", crate::model::enc(key), crate::model::enc(value)));
        }
    });
    url
}

pub const CATALOGS: [&str; 6] = [include_str!("routes.tsv"), include_str!("layout.tsv"), include_str!("tickets.tsv"), include_str!("fleet.tsv"), include_str!("settings.tsv"), include_str!("analytics.tsv")];

fn catalog() -> &'static HashMap<&'static str, [&'static str; 2]> {
    static CATALOG: OnceLock<HashMap<&str, [&str; 2]>> = OnceLock::new();
    CATALOG.get_or_init(|| CATALOGS.iter().flat_map(|file| file.lines()).filter(|s| !s.is_empty()).map(|row| {
        let mut fields = row.split('\t');
        (fields.next().unwrap(), [fields.next().unwrap(), fields.next().unwrap()])
    }).collect())
}

/// Unknown values (e.g. a new state recorded by a newer CLI) retain their original spelling.
pub fn tr(key: &str) -> &str {
    match lang() {
        Lang::En => key,
        language => catalog().get(key).map_or(key, |v| v[usize::from(language == Lang::Tr)]),
    }
}

/// Substitute in one pass. Braces in a ticket title or other supplied value are literal.
pub fn fill(mut template: &str, values: &[(&str, &str)]) -> String {
    let mut text = String::with_capacity(template.len());
    while let Some((before, rest)) = template.split_once('{') {
        let Some((key, after)) = rest.split_once('}') else { break };
        text.push_str(before);
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
            text.push_str(value);
        } else {
            text.push_str(&template[before.len()..template.len() - after.len()]);
        }
        template = after;
    }
    text.push_str(template);
    text
}

pub fn msg(key: &str, values: &[(&str, &str)]) -> String {
    fill(tr(key), values)
}

pub fn number(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let separator = if lang() == Lang::Tr { '.' } else { ',' };
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, digit) in digits.bytes().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(char::from(digit));
    }
    out
}

pub fn percent(n: f64, precision: usize) -> String {
    let value = format!("{n:.precision$}");
    if lang() == Lang::Tr { format!("%{}", value.replace('.', ",")) } else { format!("{value}%") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn slots(s: &str) -> BTreeSet<&str> {
        s.split('{').skip(1).map(|part| part.split_once('}').unwrap().0).collect()
    }

    #[test]
    fn every_message_has_three_languages_and_matching_placeholders() {
        let mut seen = BTreeSet::new();
        for row in CATALOGS.iter().flat_map(|file| file.lines()).filter(|s| !s.is_empty()) {
            let columns: Vec<_> = row.split('\t').collect();
            assert_eq!(columns.len(), 3, "{row}");
            assert!(seen.insert(columns[0]), "duplicate message: {row}");
            for translated in &columns {
                assert!(!translated.trim().is_empty(), "{row}");
                assert_eq!(slots(columns[0]), slots(translated), "{row}");
            }
        }
    }

    #[test]
    fn format_values_without_interpreting_data() {
        assert_eq!(fill("{x} {some} {x} {", &[("x", "{some}")]), "{some} {some} {some} {");
        assert_eq!(Lang::Tr.with(|| number(-1_234_567)), "-1.234.567");
        assert_eq!(Lang::Ja.with(|| number(1234)), "1,234");
        assert_eq!(Lang::Tr.with(|| percent(1.5, 1)), "%1,5");
        assert_eq!(percent(12.6, 0), "13%");
        assert_eq!(preferred("ja;q=invalid, tr;q=0, zz, en;q=2"), None);
        assert_eq!(preferred("ja;q=.8, tr;q=.8"), Some(Lang::Ja));
    }
}
