//! The dashboard server (the REST API): one per user, a detached process serving
//! every registered project, on axum. It holds the dashboard page and its assets in memory (embedded in the binary)
//! and answers GET and HEAD (and POST, PATCH and PUT on a project's reviews, from its own page only: ATM-572), only for the Host `localhost`, `127.0.0.1` or `[::1]`, on any port (DNS
//! rebinding; any port for an SSH tunnel's local end, ATM-1030), with
//! the security headers and the page's Content-Security-Policy of docs/security-architecture.md I12–I13. Its routes
//! and record are described in docs/multi-project-api.md. It never depends on the CLI: `atm service` starts it as a
//! process (`atm _serve <home> <port>`).
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

/// Where the page's framework looks for a new deployment of it (`_app/version.json`, `SvelteKit`'s `appDir`)
const APP_VERSION: &str = "/_app/version.json";

mod assets;
/// atm over corridor (ATM-1033): a Unix socket, so on Linux and macOS only (docs/remote-access-design.md §5.4)
#[cfg(unix)]
mod corridor_handler;
#[cfg(unix)]
mod corridor_link;
#[cfg(unix)]
mod corridor_socket;
pub mod dashboard_page;
mod pages;
mod ports;
/// The read API's routes: public so the app's tests can check its commands answer the same (ADR-003 §5).
pub mod routes;
mod server;
mod stop_signal;

use atm_common::PathText;
use std::sync::Arc;

use atm_common::dashboard::{WHOAMI, home_id, page_tags};
use atm_common::json_text::to_json;
use atm_common::{API_VERSION, ApiVersion};
use atm_common::{Instant, ServerIdentity, ServerRecord};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::Response;
use dashboard_page::{PAGE, page_csp, script_hashes};

/// How many ports from the first one the server tries.
const PORT_TRIES: u16 = 100;

/// What every request can see: the server's own facts, worked out once.
struct ServerFacts {
    /// Who it is: this process, its port, the page's version and build, the state folder's ID
    identity: ServerIdentity,
    hashes: Vec<String>,
    projects: routes::Projects,
    /// This start's session token (ATM-572): in the page it serves, asked of every write
    session: String,
    /// The page, with the session token in it
    page: Vec<u8>,
}

impl ServerFacts {
    /// The facts of a server on `port` serving `runtime`'s workspaces: the embedded page's tags and script hashes, the
    /// state folder it is recorded in, and a new session token, put in the page.
    fn of(runtime: &atm_lib::AtmRuntime, port: u16) -> Self {
        let (version, build) = page_tags(PAGE);
        let session = session_token();
        Self {
            identity: ServerIdentity {
                pid: std::process::id(),
                port,
                version: Some(version),
                build: Some(build),
                home: Some(home_id(runtime.config().state_dir())),
                folder: None,
            },
            hashes: script_hashes(PAGE),
            projects: routes::Projects::of(runtime.workspaces()),
            page: with_session(PAGE, &session),
            session,
        }
    }

    /// The server's record (docs/multi-project-api.md: `atm service` finds the server by it): who it is, the program
    /// serving (`plugin_root`) and when it started.
    fn record(&self, plugin_root: &str, started_at: Instant) -> ServerRecord {
        ServerRecord {
            server: self.identity.clone(),
            plugin_root: Some(plugin_root.to_string()),
            started_at: Some(started_at),
        }
    }

    /// The version of the dashboard it serves.
    fn version(&self) -> &str {
        self.identity.version.as_deref().unwrap_or_default()
    }
}

/// Whether `host` (a Host header, or an Origin without its scheme) names this machine: `localhost`, `127.0.0.1` or
/// `[::1]`, never another name pointed at it (DNS rebinding). ATM-682: the one check, for both. On any port, or none
/// (ATM-1030): an SSH tunnel's local end (`ssh -L 9000:127.0.0.1:<port>`) is another port than the server's, and the
/// browser names that one; a page of another site, or of another port, is still refused a change by its `Origin`,
/// which must be the Host's own (`review_change_refused`).
fn is_loopback_host(host: &str) -> bool {
    // `[::1]` has colons of its own: its port is after the `]`
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.ends_with(']') => (name, Some(port)),
        _ => (host, None),
    };
    let port_ok = port.is_none_or(|p| {
        !p.is_empty()
            && p.len() <= 5
            && p.bytes().all(|b| b.is_ascii_digit())
            && p.parse::<u16>().is_ok_and(|n| n > 0)
    });
    port_ok && matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

/// The header a review change carries the session token in.
const SESSION_HEADER: &str = "x-atm-session";
/// The largest body a review change may send.
const MAX_CHANGE_BYTES: usize = 1_000_000;

/// The methods of the review routes that change something (`routes::serve_review_change`); DELETE only a draft
/// (ATM-612), with the same checks and a JSON body (`{}`).
fn changes_something(method: &Method) -> bool {
    *method == Method::POST
        || *method == Method::PATCH
        || *method == Method::PUT
        || *method == Method::DELETE
}

/// A random token for this start: 244 bits from the system's source, as two v4 UUIDs.
fn session_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// The page with the session token in a `meta` tag the page reads (`atm-session`), right after `<head>`. Another
/// site's page can't read it (the same-origin policy), so it can't change anything.
fn with_session(page: &[u8], token: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(page);
    let tag = format!(r#"<meta name="atm-session" content="{token}">"#);
    match text.find("<head>") {
        Some(at) => {
            let end = at + "<head>".len();
            format!("{}{tag}{}", &text[..end], &text[end..]).into_bytes()
        }
        None => page.to_vec(),
    }
}

/// Whether two tokens are equal, comparing every byte (no early exit to time).
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Whether a request comes from another site's page (ATM-671): the browser says so (`Sec-Fetch-Site: cross-site`), or
/// its `Origin` isn't on this machine (`localhost` or `127.0.0.1`, any port: the dashboard's dev server, on another
/// port, sends its requests on). A client without these headers (atm itself, a script) is none.
fn from_another_site(headers: &HeaderMap) -> bool {
    let value = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    if value("sec-fetch-site").is_some_and(|s| s.eq_ignore_ascii_case("cross-site")) {
        return true;
    }
    value(header::ORIGIN.as_str()).is_some_and(|origin| {
        let host = origin
            .strip_prefix("http://")
            .and_then(|rest| rest.split(':').next())
            .unwrap_or_default();
        !(host == "localhost" || host == "127.0.0.1")
    })
}

/// Why a review change is refused before anything is read (docs/code-review-design.md §3.12): it must come from the
/// page this server served, with its token, as JSON. None when it may go on.
fn review_change_refused(
    served: &ServerFacts,
    host: &str,
    headers: &HeaderMap,
) -> Option<Response> {
    let value = |name: header::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    // The request's Origin is this server's own, as the browser reached it (the page atm serves, through a tunnel's
    // port too; never another site or another port's page, never none)
    let origin_ok = value(header::ORIGIN).is_some_and(|o| {
        o == format!("http://{host}") && o.strip_prefix("http://").is_some_and(is_loopback_host)
    });
    if !origin_ok {
        return Some(send_error(
            StatusCode::FORBIDDEN,
            "a change comes from atm's own page",
        ));
    }
    let token = headers.get(SESSION_HEADER).and_then(|v| v.to_str().ok());
    if !token.is_some_and(|t| same_token(t, &served.session)) {
        return Some(send_error(
            StatusCode::FORBIDDEN,
            "no session token, or not this server's",
        ));
    }
    // JSON, which a plain form can't send
    let json = value(header::CONTENT_TYPE).is_some_and(|t| {
        let kind = t.split(';').next().unwrap_or_default().trim();
        kind.eq_ignore_ascii_case("application/json")
    });
    if !json {
        return Some(send_error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is JSON",
        ));
    }
    None
}

/// A review change (ATM-572): checked, its body read (at most [`MAX_CHANGE_BYTES`]), then its route's atm-lib call
/// off the async workers.
async fn serve_checked_review_change(
    served: Arc<ServerFacts>,
    host: String,
    request: Request,
) -> Response {
    if let Some(refused) = review_change_refused(&served, &host, request.headers()) {
        return refused;
    }
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    // The revision a customization's change was made from (ATM-903)
    let if_match = request
        .headers()
        .get(header::IF_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let Ok(bytes) = axum::body::to_bytes(request.into_body(), MAX_CHANGE_BYTES).await else {
        return send_error(StatusCode::PAYLOAD_TOO_LARGE, "the body is too large");
    };
    let Some(body) = routes::RequestBody::parse(bytes.to_vec()) else {
        return send_error(StatusCode::BAD_REQUEST, "the body isn't JSON");
    };
    tokio::task::spawn_blocking(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // A task's change (ATM-1171, ATM-1182) or its conversation's (ATM-1169), or a workspaces' change
            // (ATM-841), behind the same checks, to its own routes
            if path == routes::CUSTOMIZATION_PATH {
                routes::serve_customization_change(
                    &served.projects,
                    &method,
                    &body,
                    if_match.as_deref(),
                )
            } else if routes::is_conversation_path(&path) {
                routes::serve_conversation_change(&served.projects, &method, &path, &body)
            } else if routes::is_task_path(&path) {
                routes::serve_task_change(&served.projects, &method, &path, &body)
            } else if routes::is_settlement_path(&path) {
                routes::serve_settlement(&served.projects, &method, &path, &body)
            } else if routes::is_workspaces_path(&path) {
                routes::serve_workspace_change(&served.projects, &method, &path, &body)
            } else {
                routes::serve_review_change(&served.projects, &method, &path, &body)
            }
        }))
        .unwrap_or_else(|_| send_error(StatusCode::INTERNAL_SERVER_ERROR, "internal error"))
    })
    .await
    .unwrap_or_else(|_| send_error(StatusCode::INTERNAL_SERVER_ERROR, "internal error"))
}

/// A response as atm sends them: `Cache-Control: no-store` unless `headers` say otherwise, no content sniffing, and
/// no other site may embed it (docs/security-review.md F11).
fn send(
    status: StatusCode,
    body: Vec<u8>,
    content_type: &str,
    etag: Option<&str>,
    headers: &[(&str, &str)],
) -> Response {
    let mut response = Response::builder().status(status);
    if !body.is_empty() || status == StatusCode::OK {
        response = response
            .header(header::CONTENT_TYPE, content_type)
            .header(header::CONTENT_LENGTH, body.len());
    }
    if let Some(etag) = etag {
        response = response.header(header::ETAG, etag);
    }
    let mut all: Vec<(&str, &str)> = vec![
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
    ];
    for (name, value) in headers {
        match all.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
            Some(entry) => entry.1 = value,
            None => all.push((name, value)),
        }
    }
    for (name, value) in all {
        response = response.header(name, value);
    }
    response.body(Body::from(body)).unwrap_or_else(|_| {
        // A header the builder refused (ATM-672, audit H11): a bare 500, never a 200 without the security headers
        let mut failed = Response::new(Body::empty());
        *failed.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
        let headers = failed.headers_mut();
        for (name, value) in [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
            ("cross-origin-resource-policy", "same-origin"),
        ] {
            headers.insert(name, header::HeaderValue::from_static(value));
        }
        failed
    })
}

/// An answer that says what went wrong.
#[derive(serde::Serialize)]
struct ErrorAnswer<'a> {
    error: &'a str,
}

/// What `SvelteKit` reads at `_app/version.json`: the page's version.
#[derive(serde::Serialize)]
struct AppVersionAnswer<'a> {
    version: &'a str,
}

/// `{"error": message}` with `status`.
fn send_error(status: StatusCode, message: &str) -> Response {
    send(
        status,
        to_json(&ErrorAnswer { error: message }).into_bytes(),
        "application/json",
        None,
        &[],
    )
}

/// 304 when the client already has this version (`If-None-Match`), else 200 with the body.
fn send_conditional(
    request: &HeaderMap,
    etag: &str,
    body: impl FnOnce() -> Vec<u8>,
    content_type: &str,
    headers: &[(&str, &str)],
) -> Response {
    let unchanged = request
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        == Some(etag);
    if unchanged {
        // Unchanged since the dashboard's last poll: it skips parsing and re-rendering (D-5.1)
        return send(
            StatusCode::NOT_MODIFIED,
            Vec::new(),
            content_type,
            Some(etag),
            headers,
        );
    }
    send(StatusCode::OK, body(), content_type, Some(etag), headers)
}

/// Whether `path` takes changes: a project's reviews, its tasks (an inbox item added, a task's definition and an inbox
/// item's status, ATM-1171, ATM-1182) and a task's conversation (ATM-1169), its clashes' settlements (ATM-1219), the
/// workspaces (ATM-841) and the customization (ATM-903). Every other path is read-only.
fn takes_changes(path: &str) -> bool {
    routes::is_reviews_path(path)
        || routes::is_conversation_path(path)
        || routes::is_task_path(path)
        || routes::is_settlement_path(path)
        || routes::is_workspaces_path(path)
        || path == routes::CUSTOMIZATION_PATH
}

/// whoami's answer: that it is an atm server, and who; the platform it runs on, which the app shows for a machine
/// (ATM-1042, docs/remote-projects-design.md §6); and the change API it speaks (ATM-1196), which a page or an app of
/// another release checks before it sends a change.
fn whoami(identity: &ServerIdentity) -> Response {
    #[derive(serde::Serialize)]
    struct WhoamiAnswer<'a> {
        atm: bool,
        #[serde(flatten)]
        identity: &'a ServerIdentity,
        os: &'static str,
        arch: &'static str,
        api: ApiVersion,
    }
    let info = WhoamiAnswer {
        atm: true,
        identity,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        api: API_VERSION,
    };
    send(
        StatusCode::OK,
        to_json(&info).into_bytes(),
        "application/json",
        None,
        &[],
    )
}

/// Every request the server takes: the Host checked, then the page, its assets, whoami, the read API, or a review
/// change.
async fn serve_request(State(served): State<Arc<ServerFacts>>, request: Request) -> Response {
    let method = request.method().clone();
    let changes_reviews = changes_something(&method) && takes_changes(request.uri().path());
    if method != Method::GET && method != Method::HEAD && !changes_reviews {
        // OPTIONS among them: no CORS preflight is ever answered, so no other site can send the session header; and
        // every path but a project's reviews, its tasks and their conversations (ATM-1169, ATM-1171, ATM-1182), the
        // workspaces (ATM-841) and the customization (ATM-903) is read-only
        return send_error(
            StatusCode::METHOD_NOT_ALLOWED,
            "only GET and HEAD, and POST, PATCH, PUT or DELETE on reviews, tasks and their comments, the \
             workspaces and the customization",
        );
    }
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if !is_loopback_host(&host) {
        // A page on another site that points its own domain at 127.0.0.1 (DNS rebinding) is refused
        return send_error(StatusCode::FORBIDDEN, "unexpected Host header");
    }
    if changes_reviews {
        return serve_checked_review_change(Arc::clone(&served), host, request).await;
    }
    let path = request.uri().path();
    // A read another site's page sends (ATM-671, audit H5): reads write too (`recent.conf`) and run git, so a GET
    // from elsewhere is refused. Opening the page itself from another site is fine, and so are its assets
    if !pages::is_page(path)
        && !path.starts_with(assets::PREFIX)
        && from_another_site(request.headers())
    {
        return send_error(StatusCode::FORBIDDEN, "a read comes from atm's own page");
    }
    if pages::is_page(path) {
        let policy = page_csp(&served.hashes, &format!("http://{host}"));
        return send(
            StatusCode::OK,
            served.page.clone(),
            "text/html; charset=utf-8",
            None,
            &[("Content-Security-Policy", &policy)],
        );
    }
    if let Some(rest) = path.strip_prefix(assets::PREFIX) {
        if let Some(asked) = assets::registry_path(rest) {
            // The registry proxy (ATM-897) waits on the network: on a thread of its own
            let (asked, host, method) = (asked.to_string(), host.clone(), method.clone());
            return tokio::task::spawn_blocking(move || {
                assets::serve_registry(&asked, &host, &method)
            })
            .await
            .unwrap_or_else(|_| send_error(StatusCode::BAD_GATEWAY, "the registry proxy failed"));
        }
        return assets::serve(rest, request.method(), request.headers());
    }
    if path == APP_VERSION {
        // SvelteKit's own check for a new deployment (when the tab regains focus): the page's version is atm's
        // (vite.config.ts `version.name`), and atm's own whoami decides when to offer a reload
        return send(
            StatusCode::OK,
            to_json(&AppVersionAnswer {
                version: served.version(),
            })
            .into_bytes(),
            "application/json",
            None,
            &[],
        );
    }
    if path == WHOAMI {
        return whoami(&served.identity);
    }
    // The read API works on the projects' files: off the async workers
    let (path, query) = (
        path.to_string(),
        request.uri().query().unwrap_or_default().to_string(),
    );
    let headers = request.headers().clone();
    let worker = Arc::clone(&served);
    tokio::task::spawn_blocking(move || {
        // One bad request, or one project's broken files, gets a 500, never a dead connection
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            routes::serve(
                &worker.projects,
                &path,
                routes::QueryString(&query),
                &headers,
            )
        }))
        .unwrap_or_else(|_| send_error(StatusCode::INTERNAL_SERVER_ERROR, "internal error"))
    })
    .await
    .unwrap_or_else(|_| send_error(StatusCode::INTERNAL_SERVER_ERROR, "internal error"))
}

/// The listeners of a port free on `127.0.0.1`, given its IPv4 one and what binding `[::1]` on it gave: both; none
/// when another has `[::1]` on it, so the port isn't free (no other local user may answer for localhost on our port:
/// docs/security-review.md F10); the IPv4 one alone where there is no IPv6, as nobody can listen on `[::1]` then.
fn with_ipv6<L>(v4: L, v6: std::io::Result<L>) -> Option<(L, Option<L>)> {
    match v6 {
        Ok(v6) => Some((v4, Some(v6))),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => None,
        Err(_) => Some((v4, None)),
    }
}

/// What no free port from `first_port` says.
fn no_free_port(first_port: u16) -> String {
    format!(
        "no free port in {first_port}-{}",
        first_port.saturating_add(PORT_TRIES - 1)
    )
}

/// The program serving, as the record names it (`plugin_root`): another install's server isn't this one's to restart.
fn program_serving() -> String {
    std::env::current_exe()
        .map(|p| p.shown())
        .unwrap_or_default()
}

pub use server::serve;

#[cfg(test)]
mod tests;

/// The server and its ports and signals, for real
#[cfg(all(test, unix))]
mod integration_tests;
