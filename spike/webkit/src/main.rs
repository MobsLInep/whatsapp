//! Phase-1 spike S-C: WebKitGTK (distro 2.52.x) through wry, for comparison.
//! Rules (spike/README.md): no JavaScript is run in or injected into any page.
//! Usage: spike-webkit --profile-dir=/abs/path [--ua=chrome]
use std::time::Instant;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use webkit2gtk::{
    NavigationPolicyDecisionExt, NotificationExt, PermissionRequestExt, PolicyDecisionExt,
    PolicyDecisionType, SettingsExt, URIRequestExt, UserMediaPermissionRequest, WebViewExt,
};
use webkit2gtk::glib::prelude::Cast;
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

fn log(t0: &Instant, ev: &str, d: &str) {
    println!("[{:>8}ms] {ev} {d}", t0.elapsed().as_millis());
}

fn host_only(url: &str) -> String {
    match url.split_once("://") {
        Some((s, r)) => format!("{s}://{}", r.split(['/', '?', '#']).next().unwrap_or("")),
        None => url.chars().take(16).collect::<String>() + "…",
    }
}

fn redact_title(t: &str) -> String {
    let t = t.trim();
    if t.starts_with("CAPS:") { return t.to_string(); }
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

fn main() {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let profile = args.iter().find_map(|a| a.strip_prefix("--profile-dir=")).expect("--profile-dir=/abs/path").to_string();
    let chrome_ua = args.iter().any(|a| a == "--ua=chrome");
    std::fs::create_dir_all(&profile).unwrap();
    let ver = unsafe { (webkit2gtk::ffi::webkit_get_major_version(), webkit2gtk::ffi::webkit_get_minor_version(), webkit2gtk::ffi::webkit_get_micro_version()) };
    log(&t0, "START", &format!("pid={} webkitgtk={}.{}.{}", std::process::id(), ver.0, ver.1, ver.2));

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new().with_title("spike-webkit").with_inner_size(tao::dpi::LogicalSize::new(1200.0, 800.0)).build(&event_loop).unwrap();
    let mut ctx = WebContext::new(Some(profile.clone().into()));
    use tao::platform::unix::WindowExtUnix;
    let vbox = window.default_vbox().unwrap();
    let wv = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(&args.iter().find_map(|a| a.strip_prefix("--url=")).unwrap_or("https://web.whatsapp.com/").to_string())
        .build_gtk(vbox)
        .unwrap();

    let w = wv.webview();
    if let Some(s) = WebViewExt::settings(&w) {
        s.set_enable_media_stream(true);
        s.set_enable_webrtc(true);
        s.set_enable_mediasource(true);
        log(&t0, "SETTINGS", &format!("media_stream={} webrtc={} default_ua={:?}", s.enables_media_stream(), s.enables_webrtc(), s.user_agent().map(|u| u.to_string())));
        if chrome_ua {
            let ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";
            s.set_user_agent(Some(ua));
            log(&t0, "USER_AGENT", &format!("override={ua:?}"));
        }
    }
    let t = t0;
    w.connect_title_notify(move |v| log(&t, "TITLE", &redact_title(&v.title().map(|s| s.to_string()).unwrap_or_default())));
    w.connect_permission_request(move |_v, req| {
        let kind = if let Some(um) = req.downcast_ref::<UserMediaPermissionRequest>() {
            use webkit2gtk::UserMediaPermissionRequestExt;
            format!("user-media audio={} video={}", um.is_for_audio_device(), um.is_for_video_device())
        } else {
            format!("{}", webkit2gtk::glib::prelude::ObjectExt::type_(req).name())
        };
        log(&t, "PERM", &format!("kind={kind} decision=grant (only whatsapp origin is loaded)"));
        req.allow();
        true
    });
    w.connect_show_notification(move |_v, n| {
        log(&t, "NOTIFICATION_FROM_PAGE", &format!("title_len={} body_len={}",
            n.title().map(|s| s.chars().count()).unwrap_or(0), n.body().map(|s| s.chars().count()).unwrap_or(0)));
        false // let WebKitGTK's default (desktop notification) show it
    });
    w.connect_web_process_terminated(move |_v, r| log(&t, "RENDERER_GONE", &format!("{r:?}")));
    w.connect_load_failed(move |_v, _ev, uri, err| { log(&t, "LOAD_ERROR", &format!("url={} err={}", host_only(uri), err)); false });
    w.connect_decide_policy(move |_v, d, ty| {
        if ty == PolicyDecisionType::NavigationAction || ty == PolicyDecisionType::NewWindowAction {
            if let Some(nd) = d.downcast_ref::<webkit2gtk::NavigationPolicyDecision>() {
                #[allow(deprecated)]
                let uri = nd.navigation_action().and_then(|mut a| a.request()).and_then(|r| r.uri()).map(|s| s.to_string()).unwrap_or_default();
                let ok = ty == PolicyDecisionType::NavigationAction && (host_only(&uri) == "https://web.whatsapp.com" || uri.starts_with("about:") || uri.starts_with("file://") || uri.starts_with("blob:") || uri.starts_with("data:"));
                log(&t, if ty == PolicyDecisionType::NewWindowAction { "POPUP" } else { "NAV" }, &format!("url={} {}", host_only(&uri), if ok { "allow" } else { "BLOCK" }));
                if !ok { d.ignore(); return true; }
            }
        }
        false
    });

    event_loop.run(move |event, _, cf| {
        *cf = ControlFlow::Wait;
        let _ = &wv;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *cf = ControlFlow::Exit;
        }
    });
}
