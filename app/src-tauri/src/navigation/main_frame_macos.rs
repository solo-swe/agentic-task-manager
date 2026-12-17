//! The main frame's guard on macOS (ATM-1100): `WebKit`'s navigation response says whether it is the main frame's
//! (`isForMainFrame`), so a response that is the main frame's page is canceled unless
//! [`super::main_frame_may_load`] allows it. Nothing of a refused page is parsed, run or shown.
//!
//! wry's navigation delegate answers the response decision itself (a download or allow) and hands the app only the
//! URL of a navigation action, never its frame, and a webview has one delegate. So its class's response method is
//! replaced, once, by atm's, which cancels a refused main-frame page and hands every other response to wry's, so
//! downloads still work. The class is read from the webview's delegate, not named (objc2 names it by wry's module and
//! version). A webview without the delegate, or a delegate without the method, would run unguarded: the app stops.
// ATM-1100, approved by Hakan (2026-12-16): objc2's runtime calls, each with its `SAFETY:`
#![allow(unsafe_code)]

use std::sync::OnceLock;

use block2::DynBlock;
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2_web_kit::WKWebView as View;
use objc2_web_kit::{WKNavigationResponse as Response, WKNavigationResponsePolicy as Policy};

type Handler = DynBlock<dyn Fn(Policy)>;
/// `webView:decidePolicyForNavigationResponse:decisionHandler:`, as the Objective-C runtime calls it.
type Decide = unsafe extern "C-unwind" fn(&AnyObject, Sel, &View, &Response, &Handler);

/// wry's response method, which atm's hands every response it lets through.
static WRY: OnceLock<Decide> = OnceLock::new();

unsafe extern "C-unwind" fn decide(obj: &AnyObject, sel: Sel, v: &View, r: &Response, h: &Handler) {
    // SAFETY: WebKit calls the delegate on the main thread with a live response
    let (main, response) = unsafe { (r.isForMainFrame(), r.response()) };
    let uri = response
        .URL()
        .and_then(|url| url.absoluteString())
        .map(|text| text.to_string());
    match WRY.get() {
        _ if main && !super::main_frame_loads(uri.as_deref()) => h.call((Policy::Cancel,)),
        // SAFETY: wry's own implementation of this selector, called with what the runtime called this one with
        Some(wry) => unsafe { wry(obj, sel, v, r, h) },
        None => h.call((Policy::Allow,)),
    }
}

/// `builder` with the guard on every webview it is made for.
pub fn guarded<R: tauri::Runtime>(builder: tauri::plugin::Builder<R>) -> tauri::plugin::Builder<R> {
    builder.on_webview_ready(|webview| {
        let _ = webview.with_webview(|platform| {
            // SAFETY: on macOS the handle is the webview's `WKWebView`, alive while this runs, on the main thread
            let delegate = unsafe { (*platform.inner().cast::<View>()).navigationDelegate() };
            let delegate = delegate.expect("atm-app: no navigation delegate to guard");
            let object: &AnyObject = (*delegate).as_ref();
            let selector = objc2::sel!(webView:decidePolicyForNavigationResponse:decisionHandler:);
            let class = object.class();
            let method = class
                .instance_method(selector)
                .expect("atm-app: no response method");
            // SAFETY: `decide` has the method's signature (`Decide`) and calls the one it replaces, wry's, for
            // every response it lets through; replaced once, on the main thread
            WRY.get_or_init(|| unsafe {
                let wry = method.set_implementation(std::mem::transmute::<Decide, Imp>(decide));
                std::mem::transmute::<Imp, Decide>(wry)
            });
        });
    })
}
