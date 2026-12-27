//! the WebSocket of a terminal: browser on one side, a tmux client on a pty on the other
use crate::i18n::{blocking, tr};
use crate::routes::App;
use crate::shell::{shell_open, Open};
use axum::extract::ws::{rejection::WebSocketUpgradeRejection, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use kfk_store::Store;
use kfk_term::{resize, size, Pty, Shown};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

static NEXT: AtomicU64 = AtomicU64::new(1);

fn refuse(status: u16, why: String) -> Response {
    (StatusCode::from_u16(status).unwrap_or(StatusCode::FORBIDDEN), why).into_response()
}

pub async fn ws_node(State(a): State<App>, Path(seat): Path<String>, Query(q): Query<HashMap<String, String>>, h: HeaderMap, ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>) -> Response {
    let head = |n: header::HeaderName| h.get(n).and_then(|v| v.to_str().ok()).map(String::from);
    let (host, origin) = (head(header::HOST), head(header::ORIGIN));
    let id = format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let who = seat.clone();
    let decided = blocking(move || {
        // the reader is told in their language; the cause goes to the web view's log (log/web.log)
        let s = Store::open(&a.kh).map_err(|e| {
            eprintln!("kfk web: terminal {seat:?}: {e:#}");
            (500, tr("The terminal could not be opened.").to_owned())
        })?;
        let socket = std::env::var("KFK_TMUX_SOCKET").ok();
        shell_open(&s, a.probe.as_ref(), &Open { local: a.local, seat: &seat, host: host.as_deref(), origin: origin.as_deref(), socket: socket.as_deref(), id: &id })
    })
    .await
    .unwrap_or_else(|e| {
        eprintln!("kfk web: terminal {who:?}: {e}");
        Err((500, tr("The terminal could not be opened.").into()))
    });
    let args = match decided {
        Ok(a) => a,
        Err((status, why)) => return refuse(status, why),
    };
    let num = |k: &str| q.get(k).and_then(|x| x.parse::<u64>().ok());
    let (cols, rows) = size(num("cols"), num("rows"));
    match ws {
        Ok(up) => {
            let unavailable = tr("The terminal could not be opened.");
            up.on_upgrade(move |sock| bridge(sock, args, cols, rows, unavailable, who))
        }
        Err(_) => refuse(426, tr("This address is a terminal. It requires a WebSocket connection.").into()),
    }
}

async fn bridge(mut sock: WebSocket, args: Vec<String>, cols: u16, rows: u16, unavailable: &str, seat: String) {
    let open = move || Pty::spawn("tmux", &args, cols, rows).and_then(|p| Ok((p.reader()?, p.writer()?, p)));
    let opened = tokio::task::spawn_blocking(open).await.unwrap_or_else(|e| Err(e.into()));
    let (mut from, mut to, pty) = match opened {
        Ok(x) => x,
        Err(e) => {
            eprintln!("kfk web: terminal {seat:?}: {e:#}");
            // (a text, where all that the node prints is bytes: the page says it beside the terminal)
            let _ = sock.send(Message::Text(unavailable.into())).await;
            return;
        }
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(64);
    // The name of the window is looked at as it is read: from then on nothing that is typed goes to that window.
    let elsewhere = Arc::new(AtomicBool::new(false));
    let seen = elsewhere.clone();
    std::thread::spawn(move || {
        let (mut shown, mut b) = (Shown::new(&seat), [0u8; 16384]);
        while let Ok(n) = from.read(&mut b) {
            if !shown.its_node(&b[..n]) {
                seen.store(true, Ordering::SeqCst);
                eprintln!("kfk web: terminal {seat:?}: tmux showed another window in it (two of the fleet's windows were swapped, or this one was renamed); it was ended");
                break;
            }
            if n == 0 || tx.blocking_send(b[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    loop {
        tokio::select! {
            out = rx.recv() => match out {
                Some(b) => if sock.send(Message::Binary(b.into())).await.is_err() { break },
                None => break,
            },
            msg = sock.recv() => match msg {
                Some(Ok(Message::Binary(b))) => if elsewhere.load(Ordering::SeqCst) || to.write_all(&b).is_err() { break },
                Some(Ok(Message::Text(t))) => if let Some((c, r)) = resize(&t) { pty.resize(c, r) },
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
    // dropping the pty ends the tmux client; its session goes with it, the node's window stays
    drop(pty);
}
