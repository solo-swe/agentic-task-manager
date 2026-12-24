#![allow(unsafe_code)]

use std::sync::OnceLock;

use block2::DynBlock;
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2_web_kit::WKWebView as View;
use objc2_web_kit::{WKNavigationResponse as Response, WKNavigationResponsePolicy as Policy};

type Handler = DynBlock<dyn Fn(Policy)>;
type Decide = unsafe extern "C-unwind" fn(&AnyObject, Sel, &View, &Response, &Handler);

static WRY: OnceLock<Decide> = OnceLock::new();

unsafe extern "C-unwind" fn decide(obj: &AnyObject, sel: Sel, v: &View, r: &Response, h: &Handler) {
    let (main, response) = unsafe { (r.isForMainFrame(), r.response()) };
    let uri = response
        .URL()
        .and_then(|url| url.absoluteString())
        .map(|text| text.to_string());
    match WRY.get() {
        _ if main && !super::main_frame_loads(uri.as_deref()) => h.call((Policy::Cancel,)),
        Some(wry) => unsafe { wry(obj, sel, v, r, h) },
        None => h.call((Policy::Allow,)),
    }
}

/// `builder` with the guard on every webview it is made for.
pub fn guarded<R: tauri::Runtime>(builder: tauri::plugin::Builder<R>) -> tauri::plugin::Builder<R> {
    builder.on_webview_ready(|webview| {
        let _ = webview.with_webview(|platform| {
            let delegate = unsafe { (*platform.inner().cast::<View>()).navigationDelegate() };
            let delegate = delegate.expect("atm-app: no navigation delegate to guard");
            let object: &AnyObject = (*delegate).as_ref();
            let selector = objc2::sel!(webView:decidePolicyForNavigationResponse:decisionHandler:);
            let class = object.class();
            let method = class
                .instance_method(selector)
                .expect("atm-app: no response method");
            WRY.get_or_init(|| unsafe {
                let wry = method.set_implementation(std::mem::transmute::<Decide, Imp>(decide));
                std::mem::transmute::<Imp, Decide>(wry)
            });
        });
    })
}
