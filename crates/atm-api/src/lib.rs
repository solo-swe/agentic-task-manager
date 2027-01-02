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

const APP_VERSION: &str = "/_app/version.json";

mod assets;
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

const PORT_TRIES: u16 = 100;

struct ServerFacts {
    identity: ServerIdentity,
    hashes: Vec<String>,
    projects: routes::Projects,
    session: String,
    page: Vec<u8>,
}

impl ServerFacts {
    fn of(runtime: &atm_lib::AtmRuntime, port: u16) -> Self {
        let (version, build) = page_tags(PAGE);
        let session = session_token();
        Self {
            identity: ServerIdentity {
                pid: std::process::id(),
                port,
                version: Some(version),
                build: Some(build),
                checkout: None,
                home: Some(home_id(runtime.config().state_dir())),
                folder: None,
            },
            hashes: script_hashes(PAGE),
            projects: routes::Projects::of(runtime.workspaces()),
            page: with_session(PAGE, &session),
            session,
        }
    }

    fn built_from(mut self, checkout: Option<&str>) -> Self {
        self.identity.checkout = checkout.map(str::to_owned);
        self
    }

    fn record(&self, plugin_root: &str, started_at: Instant) -> ServerRecord {
        ServerRecord {
            server: self.identity.clone(),
            plugin_root: Some(plugin_root.to_string()),
            started_at: Some(started_at),
        }
    }

    fn version(&self) -> &str {
        self.identity.version.as_deref().unwrap_or_default()
    }
}

fn is_loopback_host(host: &str) -> bool {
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

const SESSION_HEADER: &str = "x-atm-session";
const MAX_CHANGE_BYTES: usize = 1_000_000;

fn changes_something(method: &Method) -> bool {
    *method == Method::POST
        || *method == Method::PATCH
        || *method == Method::PUT
        || *method == Method::DELETE
}

fn session_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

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

fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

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

fn review_change_refused(
    served: &ServerFacts,
    host: &str,
    headers: &HeaderMap,
) -> Option<Response> {
    let value = |name: header::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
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

#[derive(serde::Serialize)]
struct ErrorAnswer<'a> {
    error: &'a str,
}

#[derive(serde::Serialize)]
struct AppVersionAnswer<'a> {
    version: &'a str,
}

fn send_error(status: StatusCode, message: &str) -> Response {
    send(
        status,
        to_json(&ErrorAnswer { error: message }).into_bytes(),
        "application/json",
        None,
        &[],
    )
}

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

fn takes_changes(path: &str) -> bool {
    routes::is_reviews_path(path)
        || routes::is_conversation_path(path)
        || routes::is_task_path(path)
        || routes::is_settlement_path(path)
        || routes::is_workspaces_path(path)
        || path == routes::CUSTOMIZATION_PATH
}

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

async fn serve_request(State(served): State<Arc<ServerFacts>>, request: Request) -> Response {
    let method = request.method().clone();
    let changes_reviews = changes_something(&method) && takes_changes(request.uri().path());
    if method != Method::GET && method != Method::HEAD && !changes_reviews {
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
        return send_error(StatusCode::FORBIDDEN, "unexpected Host header");
    }
    if changes_reviews {
        return serve_checked_review_change(Arc::clone(&served), host, request).await;
    }
    let path = request.uri().path();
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
    let (path, query) = (
        path.to_string(),
        request.uri().query().unwrap_or_default().to_string(),
    );
    let headers = request.headers().clone();
    let worker = Arc::clone(&served);
    tokio::task::spawn_blocking(move || {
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

fn with_ipv6<L>(v4: L, v6: std::io::Result<L>) -> Option<(L, Option<L>)> {
    match v6 {
        Ok(v6) => Some((v4, Some(v6))),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => None,
        Err(_) => Some((v4, None)),
    }
}

fn no_free_port(first_port: u16) -> String {
    format!(
        "no free port in {first_port}-{}",
        first_port.saturating_add(PORT_TRIES - 1)
    )
}

fn program_serving() -> String {
    std::env::current_exe()
        .map(|p| p.shown())
        .unwrap_or_default()
}

pub use server::serve;

#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
mod integration_tests;
