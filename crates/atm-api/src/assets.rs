use std::collections::HashMap;
use std::sync::OnceLock;

use atm_common::sha256::sha256_hex;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;

use super::{send_conditional, send_error};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// Where the assets are served.
pub const PREFIX: &str = "/assets/";

fn plain(segment: &str) -> bool {
    let mut chars = segment.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '@')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '@' | '-'))
}

fn content_type(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1 {
        "js" => Some("text/javascript; charset=utf-8"),
        "wasm" => Some("application/wasm"),
        "html" => Some("text/html; charset=utf-8"),
        _ => None,
    }
}

fn find(assets: &[(&str, &'static [u8])], path: &str) -> Option<(&'static [u8], &'static str)> {
    let segments: Vec<&str> = path.split('/').collect();
    if !segments.iter().all(|s| plain(s)) {
        return None;
    }
    let kind = content_type(segments.last()?)?;
    assets
        .iter()
        .find(|(served, _)| *served == path)
        .map(|(_, bytes)| (*bytes, kind))
}

fn etag(path: &str, bytes: &[u8]) -> String {
    static TAGS: OnceLock<std::sync::Mutex<HashMap<String, String>>> = OnceLock::new();
    let tags = TAGS.get_or_init(Default::default);
    let mut tags = tags
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    tags.entry(path.to_string())
        .or_insert_with(|| format!("\"{}\"", &sha256_hex(bytes)[..16]))
        .clone()
}

fn bundle() -> Option<&'static compmd_host::Bundle> {
    static BUNDLE: OnceLock<Option<compmd_host::Bundle>> = OnceLock::new();
    BUNDLE
        .get_or_init(|| usable(compmd_host::Bundle::embedded(COMPMD_BUNDLE)))
        .as_ref()
}

fn usable(
    read: Result<compmd_host::Bundle, compmd_host::BundleError>,
) -> Option<compmd_host::Bundle> {
    read.inspect_err(|e| eprintln!("atm: CompMD's bundle can't be read: {e}"))
        .ok()
}

const REGISTRY: &str = "registry/";

const REGISTRY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

fn proxy() -> Option<&'static compmd_host::registry::Proxy> {
    static PROXY: OnceLock<Option<compmd_host::registry::Proxy>> = OnceLock::new();
    PROXY.get_or_init(|| proxy_of(bundle()?)).as_ref()
}

fn proxy_of(bundle: &compmd_host::Bundle) -> Option<compmd_host::registry::Proxy> {
    let manifest = bundle.manifest();
    if manifest.fetch != compmd_host::FetchedBy::Host || manifest.registries.is_empty() {
        return None;
    }
    let mut options = compmd_host::registry::Options::new(manifest.registries.clone());
    options.max_pack_size = manifest
        .max_pack_size
        .unwrap_or(compmd_host::registry::DEFAULT_MAX_PACK_SIZE);
    Some(compmd_host::registry::Proxy::new(
        options,
        compmd_host::registry::Client::new(REGISTRY_TIMEOUT),
    ))
}

/// What follows the registry proxy's base in `path` (under `/assets/`), if it is a proxy path.
#[must_use]
pub fn registry_path(path: &str) -> Option<&str> {
    path.strip_prefix("compmd/")?
        .strip_prefix(COMPMD_VERSION)?
        .strip_prefix("/compmd/")?
        .strip_prefix(REGISTRY)
}

/// The registry proxy's answer to a `GET` of `rest` (after its base, `http://<host>/assets/compmd/<version>/compmd/
/// registry/`): a pack's metadata with its tarballs' URLs its own, or a tarball, from the configured registries only,
/// with nothing of the reader's request passed on (`compmd-host`'s `Proxy`). It blocks on the registry: call it off
/// the server's async threads. A 404 without registries; every answer with [`with_policy`].
pub fn serve_registry(rest: &str, host: &str, method: &Method) -> Response {
    registry_answer(proxy(), rest, host, method)
}

fn registry_answer(
    proxy: Option<&compmd_host::registry::Proxy>,
    rest: &str,
    host: &str,
    method: &Method,
) -> Response {
    let answer = match proxy {
        Some(_) if method != Method::GET && method != Method::HEAD => {
            send_error(StatusCode::METHOD_NOT_ALLOWED, "only GET and HEAD")
        }
        Some(proxy) => proxy
            .answer(
                rest,
                &format!("http://{host}{PREFIX}compmd/{COMPMD_VERSION}/compmd/{REGISTRY}"),
            )
            .map(axum::body::Body::from),
        None => send_error(StatusCode::NOT_FOUND, "no registry is configured"),
    };
    with_policy(answer)
}

fn serve_bundle(bundle: Option<&compmd_host::Bundle>, rest: &str, method: &Method) -> Response {
    let Some(bundle) = bundle else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    let asked = if method == Method::HEAD {
        Method::GET
    } else {
        method.clone()
    };
    let Ok(request) = axum::http::Request::builder()
        .method(asked)
        .uri(format!("/{rest}"))
        .body(())
    else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    compmd_host::respond(bundle, &compmd_host::NoStore, &request).map(axum::body::Body::from)
}

fn with_policy(mut response: Response) -> Response {
    let headers = response.headers_mut();
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "cross-origin"),
        ("access-control-allow-origin", "*"),
    ] {
        headers.insert(name, axum::http::HeaderValue::from_static(value));
    }
    response
}

/// The asset at `path` (after `/assets/`): `CompMD`'s bundle by its contract (`serve_bundle`); any other asked again
/// each time (no-cache), a 304 while it is unchanged. Its folder is named for the version, so a page never gets
/// another version's file. Every answer with [`with_policy`].
pub fn serve(path: &str, method: &Method, request: &HeaderMap) -> Response {
    with_policy(serve_asset(ASSETS, bundle(), path, method, request))
}

fn serve_asset(
    assets: &[(&str, &'static [u8])],
    bundle: Option<&compmd_host::Bundle>,
    path: &str,
    method: &Method,
    request: &HeaderMap,
) -> Response {
    if let Some(rest) = path
        .strip_prefix("compmd/")
        .and_then(|p| p.strip_prefix(COMPMD_VERSION))
        .and_then(|p| p.strip_prefix("/compmd/"))
    {
        return serve_bundle(bundle, rest, method);
    }
    let Some((bytes, kind)) = find(assets, path) else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    let mut headers = vec![("Cache-Control", "no-cache")];
    if kind.starts_with("text/html") {
        headers.push(("Content-Security-Policy", "sandbox allow-scripts"));
    }
    send_conditional(
        request,
        &etag(path, bytes),
        || bytes.to_vec(),
        kind,
        &headers,
    )
}

#[cfg(test)]
mod tests {
    use super::find;

    mod registry {
        use axum::body::to_bytes;
        use axum::http::{Method, StatusCode};
        use compmd_host::registry::{Client, LocalRegistry, Options, Proxy, ServedPack};

        use super::super::{COMPMD_VERSION, registry_answer, registry_path};

        const HOST: &str = "localhost:8765";

        fn proxy_of(registry: &LocalRegistry) -> Proxy {
            let registries = [("*".to_owned(), registry.url().to_owned())].into();
            Proxy::new(
                Options::new(registries),
                Client::new(std::time::Duration::from_secs(5)),
            )
        }

        async fn bytes(response: axum::response::Response) -> Vec<u8> {
            to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap()
                .to_vec()
        }

        async fn body(response: axum::response::Response) -> String {
            String::from_utf8(bytes(response).await).unwrap()
        }

        #[test]
        fn only_the_bundles_registry_folder_is_the_proxy() {
            let base = format!("compmd/{COMPMD_VERSION}/compmd/registry/");
            assert_eq!(
                registry_path(&format!("{base}@kit%2fbadge")),
                Some("@kit%2fbadge")
            );
            assert_eq!(
                registry_path(&format!("{base}-/tarball/@kit/badge/1.0.0")),
                Some("-/tarball/@kit/badge/1.0.0")
            );
            for path in [
                format!("compmd/{COMPMD_VERSION}/compmd/frames/x"),
                "compmd/0.0.0/compmd/registry/@kit%2fbadge".to_owned(),
                "compmd/registry/@kit%2fbadge".to_owned(),
                format!("compmd/{COMPMD_VERSION}/registry/@kit%2fbadge"),
            ] {
                assert_eq!(registry_path(&path), None, "{path}");
            }
        }

        #[tokio::test]
        async fn a_packs_metadata_comes_with_its_tarballs_on_the_proxy_and_the_tarball_through_it()
        {
            let registry = LocalRegistry::serve(&[ServedPack::new("@kit/badge").version(
                "1.0.0",
                &[("package.json", r#"{"name":"@kit/badge","version":"1.0.0"}"#)],
            )])
            .unwrap();
            let proxy = proxy_of(&registry);
            let metadata = registry_answer(Some(&proxy), "@kit%2fbadge", HOST, &Method::GET);
            assert_eq!(metadata.status(), StatusCode::OK);
            assert_eq!(metadata.headers()["access-control-allow-origin"], "*");
            assert_eq!(metadata.headers()["x-content-type-options"], "nosniff");
            let text = body(metadata).await;
            let tarball = format!(
                "http://{HOST}/assets/compmd/{COMPMD_VERSION}/compmd/registry/-/tarball/@kit/badge/1.0.0"
            );
            assert!(text.contains(&tarball), "{text}");
            assert!(
                !text.contains(registry.url()),
                "the registry's own URLs never reach the page: {text}"
            );
            let tgz = registry_answer(
                Some(&proxy),
                "-/tarball/@kit/badge/1.0.0",
                HOST,
                &Method::GET,
            );
            assert_eq!(tgz.status(), StatusCode::OK);
            assert_eq!(bytes(tgz).await[..2], [0x1f, 0x8b]);
        }

        #[test]
        fn a_pack_the_registry_hasnt_or_a_version_it_hasnt_is_not_found() {
            let registry =
                LocalRegistry::serve(&[ServedPack::new("@kit/badge").version("1.0.0", &[])])
                    .unwrap();
            let proxy = proxy_of(&registry);
            for asked in ["@kit%2fnone", "-/tarball/@kit/badge/9.9.9", "not a pack"] {
                let answer = registry_answer(Some(&proxy), asked, HOST, &Method::GET);
                assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{asked}");
            }
        }

        #[test]
        fn a_registry_that_cant_be_reached_is_a_bad_gateway() {
            let registry = LocalRegistry::serve(&[]).unwrap();
            let proxy = proxy_of(&registry);
            drop(registry);
            let answer = registry_answer(Some(&proxy), "@kit%2fbadge", HOST, &Method::GET);
            assert_eq!(answer.status(), StatusCode::BAD_GATEWAY);
        }

        #[test]
        fn without_registries_nothing_is_proxied_and_only_reads_are_answered() {
            let none = registry_answer(None, "@kit%2fbadge", HOST, &Method::GET);
            assert_eq!(none.status(), StatusCode::NOT_FOUND);
            assert_eq!(none.headers()["x-content-type-options"], "nosniff");
            let registry = LocalRegistry::serve(&[]).unwrap();
            let proxy = proxy_of(&registry);
            for method in [Method::POST, Method::PUT, Method::DELETE] {
                let answer = registry_answer(Some(&proxy), "@kit%2fbadge", HOST, &method);
                assert_eq!(answer.status(), StatusCode::METHOD_NOT_ALLOWED, "{method}");
            }
            assert!(
                registry.asked().is_empty(),
                "a refused request asks the registry nothing"
            );
        }
    }

    #[test]
    fn an_assets_type_is_its_extension() {
        use super::content_type;
        for (name, kind) in [
            ("a.js", Some("text/javascript; charset=utf-8")),
            ("a.wasm", Some("application/wasm")),
            ("a.html", Some("text/html; charset=utf-8")),
            ("a.css", None),
            ("js", None),
        ] {
            assert_eq!(content_type(name), kind, "{name}");
        }
    }

    #[test]
    fn each_asset_is_served_with_its_type_and_the_policy() {
        use axum::http::{HeaderMap, Method, StatusCode};
        for (path, _) in super::ASSETS {
            let answer = super::serve(path, &Method::GET, &HeaderMap::new());
            assert_eq!(answer.status(), StatusCode::OK, "{path}");
            let headers = answer.headers();
            let kind = super::content_type(path).expect("a type");
            assert_eq!(headers["content-type"], kind, "{path}");
            assert_eq!(headers["cache-control"], "no-cache", "{path}");
            assert_eq!(headers["x-content-type-options"], "nosniff", "{path}");
            assert_eq!(
                headers.get("content-security-policy").is_some(),
                kind.starts_with("text/html"),
                "{path}"
            );
            let mut asked = HeaderMap::new();
            asked.insert("if-none-match", headers["etag"].clone());
            assert_eq!(
                super::serve(path, &Method::GET, &asked).status(),
                StatusCode::NOT_MODIFIED,
                "{path}"
            );
        }
        let missing = super::serve("compmd/missing.js", &Method::GET, &HeaderMap::new());
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(missing.headers()["access-control-allow-origin"], "*");
    }

    #[test]
    fn the_bundles_paths_are_answered_by_its_contract() {
        use axum::http::{HeaderMap, Method, StatusCode};
        let version = super::COMPMD_VERSION;
        let frame = format!("compmd/{version}/compmd/frames/none/index.html");
        let get = super::serve(&frame, &Method::GET, &HeaderMap::new());
        let head = super::serve(&frame, &Method::HEAD, &HeaderMap::new());
        assert_ne!(get.status(), StatusCode::OK);
        assert_eq!(head.status(), get.status());
        assert_eq!(
            get.headers()["cross-origin-resource-policy"],
            "cross-origin"
        );
        let bad = super::serve(
            &format!("compmd/{version}/compmd/a b"),
            &Method::GET,
            &HeaderMap::new(),
        );
        assert_eq!(bad.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn the_registry_proxy_is_the_bundles_configuration() {
        use axum::http::{Method, StatusCode};
        let embedded = super::bundle().expect("the bundle");
        assert_eq!(
            super::proxy().is_some(),
            super::proxy_of(embedded).is_some()
        );
        let answer = super::serve_registry("@kit%2fbadge", "localhost:1", &Method::POST);
        assert!([StatusCode::METHOD_NOT_ALLOWED, StatusCode::NOT_FOUND].contains(&answer.status()));
    }

    fn bundle_fetching(fetch: &str, registries: serde_json::Value) -> compmd_host::Bundle {
        let (_, bytes) = super::COMPMD_BUNDLE
            .iter()
            .find(|(path, _)| *path == compmd_host::MANIFEST)
            .expect("a manifest");
        let mut manifest: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        manifest["fetch"] = fetch.into();
        manifest["registries"] = registries;
        compmd_host::Bundle::from_files([(
            compmd_host::MANIFEST,
            serde_json::to_vec(&manifest).unwrap(),
        )])
        .unwrap()
    }

    #[test]
    fn a_proxy_is_made_only_for_a_bundle_fetching_through_the_host_from_a_registry() {
        let npm = serde_json::json!({"*": "https://registry.npmjs.org/"});
        assert!(super::proxy_of(&bundle_fetching("host", npm.clone())).is_some());
        assert!(super::proxy_of(&bundle_fetching("host", serde_json::json!({}))).is_none());
        assert!(super::proxy_of(&bundle_fetching("direct", npm)).is_none());
    }

    #[test]
    fn a_bundle_that_cant_be_read_is_none_and_its_paths_not_found() {
        use axum::http::{HeaderMap, Method, StatusCode};
        let none: Vec<(&str, Vec<u8>)> = Vec::new();
        assert!(super::usable(compmd_host::Bundle::from_files(none)).is_none());
        let path = format!(
            "compmd/{}/compmd/frames/x/index.html",
            super::COMPMD_VERSION
        );
        let answer = super::serve_asset(&[], None, &path, &Method::GET, &HeaderMap::new());
        assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn an_html_asset_is_sandboxed_and_a_script_not() {
        use axum::http::{HeaderMap, Method};
        let assets: [(&str, &'static [u8]); 2] =
            [("frame/index.html", b"<p>x</p>"), ("frame/a.js", b"x")];
        let page = super::serve_asset(
            &assets,
            None,
            "frame/index.html",
            &Method::GET,
            &HeaderMap::new(),
        );
        assert_eq!(
            page.headers()["content-security-policy"],
            "sandbox allow-scripts"
        );
        let script =
            super::serve_asset(&assets, None, "frame/a.js", &Method::GET, &HeaderMap::new());
        assert!(script.headers().get("content-security-policy").is_none());
    }

    #[test]
    fn only_plain_paths_to_embedded_files_are_served() {
        let (served, _) = super::ASSETS
            .first()
            .expect("the CompMD runtime is embedded");
        assert!(find(super::ASSETS, served).is_some());
        for path in [
            "",
            "compmd/../x.js",
            "compmd/%2e%2e/x.js",
            "compmd//compmd.js",
            "compmd/.hidden.js",
            "compmd/missing.js",
        ] {
            assert!(find(super::ASSETS, path).is_none(), "{path}");
        }
    }
}
