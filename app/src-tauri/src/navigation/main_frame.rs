//! The main frame's guard on Linux (ATM-1099): `WebKitGTK`'s navigation decision doesn't say which frame it is for, but
//! its response decision does, so a response that is the main frame's own page is refused unless
//! [`super::main_frame_may_load`] allows it. Nothing of a refused page is parsed, run or shown. wry answers only the
//! navigation decisions and leaves the response ones to the handlers after it.

use webkit2gtk::glib::prelude::Cast;
use webkit2gtk::{
    PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt,
    URIRequestExt, WebViewExt,
};

/// `builder` with the guard on every webview it is made for.
pub fn guarded<R: tauri::Runtime>(builder: tauri::plugin::Builder<R>) -> tauri::plugin::Builder<R> {
    builder.on_webview_ready(|webview| {
        let _ = webview.with_webview(|platform| {
            platform
                .inner()
                .connect_decide_policy(|_view, decision, kind| {
                    let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() else {
                        return false;
                    };
                    if kind != PolicyDecisionType::Response
                        || !response.is_main_frame_main_resource()
                    {
                        return false;
                    }
                    let uri = response.request().and_then(|request| request.uri());
                    if super::main_frame_loads(uri.as_deref()) {
                        return false;
                    }
                    decision.ignore();
                    true
                });
        });
    })
}
