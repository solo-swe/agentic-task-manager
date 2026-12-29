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
