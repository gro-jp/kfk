//! What the router answers by itself. An address that matches no route gets a page, whatever was asked for. A
//! request that is turned away before a view is called is answered in the shape of what was asked for: a page, a
//! part of one, or the place of the Settings page's tables.
use crate::i18n::tr;
use crate::page as p;
use crate::routes::NO_FRAME;
use axum::extract::Request;
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub(crate) async fn missing() -> Response {
    (StatusCode::NOT_FOUND, p::error_page(404, tr("There is no such page."))).into_response()
}

/// Path extraction and method matching can reject a request before a view is called.
pub(crate) async fn request_errors(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    // (with its closing stroke: /settings is a page)
    let setting = path.starts_with("/setting/");
    let inside = setting || path.starts_with("/part/") || path.starts_with("/item/");
    let page = path.starts_with("/part/task/") || req.uri().query().unwrap_or_default().split('&').any(|q| q == "to=page");
    let mut response = next.run(req).await;
    let reason = match response.status() {
        StatusCode::BAD_REQUEST => tr("This address is invalid."),
        StatusCode::METHOD_NOT_ALLOWED => tr("This request method is unavailable here."),
        _ => return response,
    };
    let markup = match (setting, inside) {
        (true, _) => p::setting_refused(reason),
        (_, true) => p::refusal(reason, page),
        _ => p::error_page(response.status().as_u16(), reason),
    };
    *response.body_mut() = axum::body::Body::from(markup.into_string());
    let headers = response.headers_mut();
    headers.remove(header::CONTENT_LENGTH);
    headers.insert(header::CONTENT_TYPE, "text/html; charset=utf-8".parse().unwrap());
    for (name, value) in NO_FRAME {
        headers.insert(name, value.parse().unwrap());
    }
    response
}
