//! Phase-1 spike S-A1 / S-A2: CEF (Chromium) host for WhatsApp Web.
//!
//! Rules (see spike/README.md):
//! - No JavaScript is ever executed in or injected into any page.
//! - Logs only: permission requests, title changes (reduced to the unread
//!   count), load errors, renderer crashes, navigation/popup hosts, download
//!   progress (sizes only), media-access changes. Never titles/bodies of
//!   notifications, file names, or URLs with paths/queries.
//!
//! Usage:
//!   spike-cef --profile-dir=/abs/path [--use-alloy-style] [--url=...]
//!             [any Chromium switch, e.g. --enable-features=WebRtcPipeWireCamera]
use cef::*;
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::Instant;

static T0: OnceLock<Instant> = OnceLock::new();

fn log(ev: &str, detail: &str) {
    let ms = T0.get().map(|t| t.elapsed().as_millis()).unwrap_or(0);
    println!("[{ms:>8}ms] {ev} {detail}");
}

/// Reduce a URL to scheme://host so paths/queries (which may carry phone numbers
/// or tokens) never reach the log.
fn host_only(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            format!("{scheme}://{host}")
        }
        None => url.chars().take(16).collect::<String>() + "…",
    }
}

fn is_whatsapp_origin(origin: &str) -> bool {
    host_only(origin) == "https://web.whatsapp.com"
}

/// "(3) WhatsApp" -> "unread=3"; "WhatsApp" -> "unread=0"; anything else is redacted.
fn redact_title(t: &str) -> String {
    let t = t.trim();
    if t.starts_with("CAPS:") { return t.to_string(); } // our own fixture page only
    if t == "WhatsApp" {
        return "unread=0".into();
    }
    if let Some(rest) = t.strip_prefix('(') {
        if let Some((n, tail)) = rest.split_once(')') {
            if tail.trim() == "WhatsApp" && n.chars().all(|c| c.is_ascii_digit()) {
                return format!("unread={n}");
            }
        }
    }
    format!("<other title, len={}>", t.chars().count())
}

fn media_bits(p: u32) -> String {
    let mut v = vec![];
    for (bit, name) in [
        (MediaAccessPermissionTypes::DEVICE_AUDIO_CAPTURE, "mic"),
        (MediaAccessPermissionTypes::DEVICE_VIDEO_CAPTURE, "camera"),
        (MediaAccessPermissionTypes::DESKTOP_AUDIO_CAPTURE, "desktop-audio"),
        (MediaAccessPermissionTypes::DESKTOP_VIDEO_CAPTURE, "desktop-video"),
    ] {
        if p & bit.get_raw() != 0 {
            v.push(name);
        }
    }
    v.join("+")
}

fn download_dir() -> String {
    std::env::var("SPIKE_DOWNLOAD_DIR").unwrap_or_else(|_| "/tmp/spike-cef-downloads".into())
}

// ---------------------------------------------------------------- handlers

wrap_display_handler! {
    struct Display;
    impl DisplayHandler {
        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            let t = title.map(|t| t.to_string()).unwrap_or_default();
            log("TITLE", &redact_title(&t));
            let mut b = browser.cloned();
            if let Some(bv) = browser_view_get_for_browser(b.as_mut()) {
                if let Some(w) = bv.window() {
                    // window title shows only the redacted form + spike label
                    let s = CefString::from(format!("spike-cef ({})", redact_title(&t)).as_str());
                    w.set_title(Some(&s));
                }
            }
        }
        fn on_media_access_change(&self, _browser: Option<&mut Browser>, has_video_access: ::std::os::raw::c_int, has_audio_access: ::std::os::raw::c_int) {
            log("MEDIA_ACCESS", &format!("video={has_video_access} audio={has_audio_access}"));
        }
    }
}

wrap_permission_handler! {
    struct Perms;
    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> ::std::os::raw::c_int {
            let origin = requesting_origin.map(|o| o.to_string()).unwrap_or_default();
            let ok = is_whatsapp_origin(&origin);
            log("PERM_MEDIA", &format!("origin={} kinds={} decision={}", host_only(&origin), media_bits(requested_permissions), if ok {"grant"} else {"deny"}));
            if let Some(cb) = callback {
                cb.cont(if ok { requested_permissions } else { 0 });
            }
            1
        }
        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> ::std::os::raw::c_int {
            let origin = requesting_origin.map(|o| o.to_string()).unwrap_or_default();
            let ok = is_whatsapp_origin(&origin);
            log("PERM_PROMPT", &format!("id={prompt_id} origin={} types=0x{requested_permissions:x} decision={}", host_only(&origin), if ok {"accept"} else {"deny"}));
            if let Some(cb) = callback {
                cb.cont(if ok { PermissionRequestResult::ACCEPT } else { PermissionRequestResult::DENY });
            }
            1
        }
    }
}

wrap_load_handler! {
    struct Load;
    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, http_status_code: ::std::os::raw::c_int) {
            if let Some(f) = frame {
                if f.is_main() != 0 {
                    log("LOAD_END", &format!("main url={} status={http_status_code}", host_only(&CefString::from(&f.url()).to_string())));
                }
            }
        }
        fn on_load_error(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, error_code: Errorcode, _error_text: Option<&CefString>, failed_url: Option<&CefString>) {
            let main = frame.map(|f| f.is_main() != 0).unwrap_or(false);
            let code = sys::cef_errorcode_t::from(error_code) as i32;
            log("LOAD_ERROR", &format!("main={main} code={code} url={}", host_only(&failed_url.map(|u| u.to_string()).unwrap_or_default())));
        }
    }
}

wrap_request_handler! {
    struct Req;
    impl RequestHandler {
        fn on_before_browse(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, user_gesture: ::std::os::raw::c_int, is_redirect: ::std::os::raw::c_int) -> ::std::os::raw::c_int {
            let main = frame.map(|f| f.is_main() != 0).unwrap_or(false);
            let url = request.map(|r| CefString::from(&r.url()).to_string()).unwrap_or_default();
            let allowed = !main || host_only(&url) == "https://web.whatsapp.com" || url.starts_with("file://");
            log("NAV", &format!("main={main} url={} gesture={user_gesture} redirect={is_redirect} {}", host_only(&url), if allowed {"allow"} else {"BLOCK"}));
            if allowed { 0 } else { 1 }
        }
        fn on_render_process_terminated(&self, _browser: Option<&mut Browser>, status: TerminationStatus, error_code: ::std::os::raw::c_int, _error_string: Option<&CefString>) {
            log("RENDERER_GONE", &format!("status={:?} code={error_code}", sys::cef_termination_status_t::from(status)));
        }
    }
}

wrap_life_span_handler! {
    struct Life;
    impl LifeSpanHandler {
        fn on_before_popup(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id: ::std::os::raw::c_int, target_url: Option<&CefString>, _target_frame_name: Option<&CefString>, _target_disposition: WindowOpenDisposition, user_gesture: ::std::os::raw::c_int, _popup_features: Option<&PopupFeatures>, _window_info: Option<&mut WindowInfo>, _client: Option<&mut Option<Client>>, _settings: Option<&mut BrowserSettings>, _extra_info: Option<&mut Option<DictionaryValue>>, _no_javascript_access: Option<&mut ::std::os::raw::c_int>) -> ::std::os::raw::c_int {
            let url = target_url.map(|u| u.to_string()).unwrap_or_default();
            log("POPUP_BLOCKED", &format!("url={} gesture={user_gesture} (would open in default browser)", host_only(&url)));
            1
        }
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let style = browser.and_then(|b| b.host()).map(|h| format!("{:?}", sys::cef_runtime_style_t::from(h.runtime_style()))).unwrap_or_default();
            log("BROWSER_CREATED", &format!("runtime_style={style}"));
        }
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            log("BROWSER_CLOSED", "");
            quit_message_loop();
        }
    }
}

wrap_download_handler! {
    struct Dl;
    impl DownloadHandler {
        fn on_before_download(&self, _browser: Option<&mut Browser>, _download_item: Option<&mut DownloadItem>, suggested_name: Option<&CefString>, callback: Option<&mut BeforeDownloadCallback>) -> ::std::os::raw::c_int {
            let name = suggested_name.map(|n| n.to_string()).unwrap_or_default();
            let ext = name.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default();
            let dir = download_dir();
            let _ = std::fs::create_dir_all(&dir);
            let path = format!("{dir}/{name}");
            log("DOWNLOAD_START", &format!("ext={ext}"));
            if let Some(cb) = callback {
                cb.cont(Some(&CefString::from(path.as_str())), 0);
            }
            1
        }
        fn on_download_updated(&self, _browser: Option<&mut Browser>, download_item: Option<&mut DownloadItem>, _callback: Option<&mut DownloadItemCallback>) {
            if let Some(d) = download_item {
                if d.is_complete() != 0 {
                    log("DOWNLOAD_DONE", &format!("bytes={}", d.received_bytes()));
                } else if d.is_canceled() != 0 {
                    log("DOWNLOAD_CANCELED", "");
                }
            }
        }
    }
}

wrap_client! {
    struct SpikeClient;
    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new()) }
        fn permission_handler(&self) -> Option<PermissionHandler> { Some(Perms::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(Load::new()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(Req::new()) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(Life::new()) }
        fn download_handler(&self) -> Option<DownloadHandler> { Some(Dl::new()) }
    }
}

// ---------------------------------------------------------------- views

wrap_window_delegate! {
    struct WinDelegate {
        browser_view: RefCell<Option<BrowserView>>,
        style: RuntimeStyle,
    }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size { Size { width: 1200, height: 800 } }
    }
    impl PanelDelegate {}
    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let bv = self.browser_view.borrow();
            if let (Some(w), Some(bv)) = (window, bv.as_ref()) {
                let mut v = View::from(bv);
                w.add_child_view(Some(&mut v));
                w.show();
            }
        }
        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            *self.browser_view.borrow_mut() = None;
        }
        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            let bv = self.browser_view.borrow();
            match bv.as_ref().and_then(|b| b.browser()) {
                Some(b) => b.host().map(|h| h.try_close_browser()).unwrap_or(1),
                None => 1,
            }
        }
        fn window_runtime_style(&self) -> RuntimeStyle { self.style }
    }
}

wrap_browser_view_delegate! {
    struct BvDelegate { style: RuntimeStyle }
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { self.style }
        fn chrome_toolbar_type(&self, _browser_view: Option<&mut BrowserView>) -> ChromeToolbarType { ChromeToolbarType::NONE }
    }
}

wrap_browser_process_handler! {
    struct BrowserProc;
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let cl = command_line_get_global().expect("command line");
            let alloy = cl.has_switch(Some(&CefString::from("use-alloy-style"))) != 0;
            let style = if alloy { RuntimeStyle::ALLOY } else { RuntimeStyle::DEFAULT };
            let url = CefString::from(&cl.switch_value(Some(&CefString::from("url")))).to_string();
            let url = if url.is_empty() { "https://web.whatsapp.com/".to_string() } else { url };
            log("CONTEXT_READY", &format!("alloy={alloy} url={}", host_only(&url)));
            let mut client = Some(SpikeClient::new());
            let mut bvd = BvDelegate::new(style);
            let bv = browser_view_create(client.as_mut(), Some(&CefString::from(url.as_str())), Some(&BrowserSettings::default()), None, None, Some(&mut bvd));
            let mut wd = WinDelegate::new(RefCell::new(bv), style);
            window_create_top_level(Some(&mut wd));
        }
    }
}

wrap_app! {
    struct SpikeApp;
    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> { Some(BrowserProc::new()) }
    }
}

fn main() {
    let _ = T0.set(Instant::now());
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::new();
    let cmd = args.as_cmd_line().expect("cmd line");
    let type_sw = CefString::from("type");
    let is_browser = cmd.has_switch(Some(&type_sw)) != 1;

    let mut app = SpikeApp::new();
    let code = execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if !is_browser {
        std::process::exit(code);
    }

    let profile = CefString::from(&cmd.switch_value(Some(&CefString::from("profile-dir")))).to_string();
    assert!(profile.starts_with('/'), "--profile-dir=/abs/path is required");
    std::fs::create_dir_all(&profile).expect("profile dir");
    log("START", &format!("pid={} cef_api_hash_ok", std::process::id()));

    let settings = Settings {
        no_sandbox: 0,
        root_cache_path: CefString::from(profile.as_str()),
        cache_path: CefString::from(profile.as_str()),
        persist_session_cookies: 1,
        log_severity: LogSeverity::WARNING,
        ..Default::default()
    };
    assert_eq!(initialize(Some(args.as_main_args()), Some(&settings), Some(&mut app), std::ptr::null_mut()), 1, "cef initialize failed");
    run_message_loop();
    shutdown();
    log("EXIT", "");
}
