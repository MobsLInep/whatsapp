//! CEF host: one window showing WhatsApp Web, plus the policy around it.
//! Everything except `post` runs on CEF's UI thread.
use crate::{config, links, notify, tray, util};
use cef::*;
use std::{
    cell::{Cell, RefCell},
    os::raw::c_int,
    time::{Duration, Instant},
};

/// Google endpoints Chromium contacts on its own. WhatsApp Web uses none of them.
/// `redirector.gvt1.com` stays reachable: spelling dictionaries come from there.
const BLOCKED_HOSTS: &str = "MAP *.google.com ~NOTFOUND, MAP *.googleapis.com ~NOTFOUND";
/// The largest value the engine accepts, about 2 GB.
const DISK_CACHE_BYTES: &str = "2147483647";
const MENU_OPEN: c_int = sys::cef_menu_id_t::MENU_ID_USER_FIRST as c_int;
const MENU_OPEN_PRIVATE: c_int = MENU_OPEN + 1;

#[derive(Clone, Copy)]
pub enum Cmd {
    Show,
    Toggle,
    Reload,
    Quit,
    TrayReady,
    TrayLost,
}

#[derive(Default)]
struct Ui {
    window: RefCell<Option<Window>>,
    browser: RefCell<Option<Browser>>,
    quitting: Cell<bool>,
    last_crash: Cell<Option<Instant>>,
}

thread_local!(static UI: Ui = Ui::default());

/// Run a command on the UI thread. Callable from any thread.
pub fn post(cmd: Cmd) {
    post_task(ThreadId::UI, Some(&mut CmdTask::new(cmd)));
}

fn post_later(cmd: Cmd, delay: Duration) {
    post_delayed_task(
        ThreadId::UI,
        Some(&mut CmdTask::new(cmd)),
        delay.as_millis() as i64,
    );
}

wrap_task! {
    struct CmdTask { cmd: Cmd }
    impl Task {
        fn execute(&self) { handle(self.cmd); }
    }
}

fn start_minimized() -> bool {
    std::env::args().any(|a| a == "--start-minimized")
}

fn handle(cmd: Cmd) {
    // Clone out of the cells first: CEF may call back into our handlers.
    let window = UI.with(|u| u.window.borrow().clone());
    let browser = UI.with(|u| u.browser.borrow().clone());
    let Some(w) = window else { return };
    match cmd {
        Cmd::Show => show(&w),
        Cmd::Toggle => {
            if w.is_visible() != 0 && w.is_minimized() == 0 && tray::online() {
                w.hide();
            } else {
                show(&w);
            }
        }
        Cmd::Reload => {
            if let Some(b) = browser {
                b.reload();
            }
        }
        Cmd::Quit => {
            UI.with(|u| u.quitting.set(true));
            w.close();
        }
        Cmd::TrayReady => {}
        // Never leave a hidden window without a tray icon to bring it back.
        Cmd::TrayLost => {
            if w.is_visible() == 0 {
                w.show();
                w.minimize();
            }
        }
    }
}

fn show(w: &Window) {
    if w.is_minimized() != 0 {
        w.restore();
    }
    w.show();
    w.activate();
}

fn text(s: Option<&CefString>) -> String {
    s.map(|s| s.to_string()).unwrap_or_default()
}

fn is_main(frame: Option<&mut Frame>) -> bool {
    frame.is_some_and(|f| f.is_main() != 0)
}

// ------------------------------------------------------------ page handlers

wrap_display_handler! {
    struct Display;
    impl DisplayHandler {
        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            let n = util::unread(&text(title));
            tray::set_unread(n);
            if let Some(w) = UI.with(|u| u.window.borrow().clone()) {
                let t = if n > 0 { format!("({n}) WhatsApp") } else { "WhatsApp".into() };
                w.set_title(Some(&CefString::from(t.as_str())));
            }
        }
    }
}

wrap_permission_handler! {
    struct Permissions;
    impl PermissionHandler {
        fn on_request_media_access_permission(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, requesting_origin: Option<&CefString>, requested_permissions: u32, callback: Option<&mut MediaAccessCallback>) -> c_int {
            let trusted = util::is_home(&text(requesting_origin), &util::home_url());
            let screen = MediaAccessPermissionTypes::DESKTOP_VIDEO_CAPTURE.get_raw() | MediaAccessPermissionTypes::DESKTOP_AUDIO_CAPTURE.get_raw();
            if trusted && requested_permissions & screen != 0 {
                return 0; // the user still has to pick which screen or window to share
            }
            if let Some(cb) = callback { cb.cont(if trusted { requested_permissions } else { 0 }); }
            1
        }
        fn on_show_permission_prompt(&self, _browser: Option<&mut Browser>, _prompt_id: u64, requesting_origin: Option<&CefString>, _requested_permissions: u32, callback: Option<&mut PermissionPromptCallback>) -> c_int {
            let trusted = util::is_home(&text(requesting_origin), &util::home_url());
            if let Some(cb) = callback { cb.cont(if trusted { PermissionRequestResult::ACCEPT } else { PermissionRequestResult::DENY }); }
            1
        }
    }
}

wrap_load_handler! {
    struct Load;
    impl LoadHandler {
        fn on_load_error(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, error_code: Errorcode, _error_text: Option<&CefString>, _failed_url: Option<&CefString>) {
            // Typical at login, before the network is up. ERR_ABORTED is a cancelled load.
            if is_main(frame) && error_code != Errorcode::from(sys::cef_errorcode_t::ERR_ABORTED) {
                post_later(Cmd::Reload, Duration::from_secs(10));
            }
        }
    }
}

wrap_request_handler! {
    struct Requests;
    impl RequestHandler {
        fn on_before_browse(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, user_gesture: c_int, _is_redirect: c_int) -> c_int {
            let url = request.map(|r| CefString::from(&r.url()).to_string()).unwrap_or_default();
            if !is_main(frame) || util::is_home(&url, &util::home_url()) {
                return 0;
            }
            if user_gesture != 0 { links::open(&url); }
            1
        }
        fn on_open_urlfrom_tab(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, target_url: Option<&CefString>, _target_disposition: WindowOpenDisposition, user_gesture: c_int) -> c_int {
            if user_gesture != 0 { links::open(&text(target_url)); }
            1
        }
        fn on_render_process_terminated(&self, browser: Option<&mut Browser>, _status: TerminationStatus, _error_code: c_int, _error_string: Option<&CefString>) {
            // Reload once; if it dies again within a minute, leave the error page up.
            let recent = UI.with(|u| u.last_crash.replace(Some(Instant::now()))).is_some_and(|t| t.elapsed() < Duration::from_secs(60));
            if let (false, Some(b)) = (recent, browser) { b.reload(); }
        }
    }
}

wrap_life_span_handler! {
    struct LifeSpan;
    impl LifeSpanHandler {
        fn on_before_popup(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id: c_int, target_url: Option<&CefString>, _target_frame_name: Option<&CefString>, _target_disposition: WindowOpenDisposition, user_gesture: c_int, _popup_features: Option<&PopupFeatures>, _window_info: Option<&mut WindowInfo>, _client: Option<&mut Option<Client>>, _settings: Option<&mut BrowserSettings>, _extra_info: Option<&mut Option<DictionaryValue>>, _no_javascript_access: Option<&mut c_int>) -> c_int { if user_gesture != 0 { links::open(&text(target_url)); }
            1
        }
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            UI.with(|u| *u.browser.borrow_mut() = browser.cloned());
        }
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            UI.with(|u| *u.browser.borrow_mut() = None);
            quit_message_loop();
        }
    }
}

wrap_download_handler! {
    struct Downloads;
    impl DownloadHandler {
        fn on_before_download(&self, _browser: Option<&mut Browser>, _item: Option<&mut DownloadItem>, suggested_name: Option<&CefString>, callback: Option<&mut BeforeDownloadCallback>) -> c_int {
            let path = util::unique_path(&config::download_dir(), &util::safe_file_name(&text(suggested_name)));
            if let Some(cb) = callback {
                // 1 = show the "Save as" dialog
                cb.cont(Some(&CefString::from(path.to_string_lossy().as_ref())), 1);
            }
            1
        }
    }
}

fn menu_entry_allowed(id: c_int) -> bool {
    use sys::*;
    matches!(
        id,
        IDC_CONTENT_CONTEXT_COPY
            | IDC_CONTENT_CONTEXT_CUT
            | IDC_CONTENT_CONTEXT_PASTE
            | IDC_CONTENT_CONTEXT_PASTE_AND_MATCH_STYLE
            | IDC_CONTENT_CONTEXT_SELECTALL
            | IDC_CONTENT_CONTEXT_UNDO
            | IDC_CONTENT_CONTEXT_REDO
            | IDC_CONTENT_CONTEXT_COPYLINKLOCATION
            | IDC_CONTENT_CONTEXT_COPYIMAGE
            | IDC_CONTENT_CONTEXT_SAVEIMAGEAS
            | IDC_CONTENT_CONTEXT_SAVEAVAS
            | IDC_CONTENT_CONTEXT_NO_SPELLING_SUGGESTIONS
            | IDC_SPELLCHECK_ADD_TO_DICTIONARY
    ) || (IDC_SPELLCHECK_SUGGESTION_0..IDC_SPELLCHECK_LANGUAGES_FIRST).contains(&id)
}

wrap_context_menu_handler! {
    struct ContextMenu;
    impl ContextMenuHandler {
        /// Keep only the entries a messenger needs (spelling, edit, copy, save) and add
        /// the default browser for links.
        fn on_before_context_menu(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, params: Option<&mut ContextMenuParams>, model: Option<&mut MenuModel>) {
            let (Some(p), Some(m)) = (params, model) else { return };
            let separator = |i| m.type_at(i) == MenuItemType::SEPARATOR;
            for i in (0..m.count()).rev() {
                if !separator(i) && !menu_entry_allowed(m.command_id_at(i)) { m.remove_at(i); }
            }
            // Drop separators that no longer separate anything.
            for i in (0..m.count()).rev() {
                if separator(i) && (i == 0 || i + 1 == m.count() || separator(i - 1)) { m.remove_at(i); }
            }
            if util::is_external_link(&CefString::from(&p.link_url()).to_string()) {
                if m.count() > 0 { m.insert_separator_at(0); }
                if links::private_command().is_some() {
                    m.insert_item_at(0, MENU_OPEN_PRIVATE, Some(&CefString::from("Open link in private window")));
                }
                m.insert_item_at(0, MENU_OPEN, Some(&CefString::from("Open link in browser")));
            }
        }
        fn on_context_menu_command(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, params: Option<&mut ContextMenuParams>, command_id: c_int, _event_flags: EventFlags) -> c_int {
            let url = params.map(|p| CefString::from(&p.link_url()).to_string()).unwrap_or_default();
            match command_id {
                MENU_OPEN => links::open(&url),
                MENU_OPEN_PRIVATE => links::open_private(&url),
                _ => return 0,
            }
            1
        }
    }
}

wrap_keyboard_handler! {
    struct Keyboard;
    impl KeyboardHandler {
        /// Chromium runs its own accelerators before the command handler sees them,
        /// so browser shortcuts are stopped here.
        fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut sys::XEvent>, _is_keyboard_shortcut: Option<&mut c_int>) -> c_int {
            let Some(e) = event else { return 0 };
            // Typed characters carry a character code, not a key code: 't' equals F5, '{' equals F12.
            if e.type_ == KeyEventType::from(sys::cef_key_event_type_t::KEYEVENT_CHAR) { return 0; }
            let has = |f: sys::cef_event_flags_t| e.modifiers & f.0 != 0;
            let key = util::Key {
                code: e.windows_key_code,
                ctrl: has(sys::cef_event_flags_t::EVENTFLAG_CONTROL_DOWN),
                shift: has(sys::cef_event_flags_t::EVENTFLAG_SHIFT_DOWN),
                alt: has(sys::cef_event_flags_t::EVENTFLAG_ALT_DOWN),
            };
            if !util::is_browser_shortcut(key) { return 0; }
            let down = e.type_ == KeyEventType::from(sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN);
            if down && key.code == 'W' as i32
                && let Some(w) = UI.with(|u| u.window.borrow().clone()) { w.close(); }
            1
        }
    }
}

wrap_client! {
    struct AppClient;
    impl Client {
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> { Some(ContextMenu::new()) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new()) }
        fn download_handler(&self) -> Option<DownloadHandler> { Some(Downloads::new()) }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> { Some(Keyboard::new()) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(LifeSpan::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(Load::new()) }
        fn permission_handler(&self) -> Option<PermissionHandler> { Some(Permissions::new()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(Requests::new()) }
    }
}

// ------------------------------------------------------------ window

/// A string for a struct CEF reads back from us. cef-rs 158 turns owned strings in
/// such structs into empty ones, so pass a borrowed view and let CEF free the data.
fn returned_string(s: &str) -> CefString {
    let owned = std::mem::ManuallyDrop::new(CefString::from(s));
    let raw: *const sys::_cef_string_utf16_t = (&*owned).into();
    CefString::from(raw)
}

wrap_window_delegate! {
    struct WinDelegate { view: RefCell<Option<BrowserView>> }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size { Size { width: 1200, height: 800 } }
        fn minimum_size(&self, _view: Option<&mut View>) -> Size { Size { width: 480, height: 400 } }
    }
    impl PanelDelegate {}
    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(w) = window else { return };
            if let Some(v) = self.view.borrow().as_ref() {
                w.add_child_view(Some(&mut View::from(v)));
            }
            w.set_title(Some(&CefString::from("WhatsApp")));
            if let Some(mut icon) = image_create() {
                icon.add_png(1.0, Some(include_bytes!("../assets/icons/128.png")));
                w.set_window_icon(Some(&mut icon));
                w.set_window_app_icon(Some(&mut icon));
            }
            UI.with(|u| *u.window.borrow_mut() = Some(w.clone()));
            if !start_minimized() { w.show(); }
            tray::start();
            notify::start();
        }
        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            UI.with(|u| *u.window.borrow_mut() = None);
            *self.view.borrow_mut() = None;
        }
        // cef-rs answers "no" to these unless told otherwise.
        fn can_resize(&self, _window: Option<&mut Window>) -> c_int { 1 }
        fn can_maximize(&self, _window: Option<&mut Window>) -> c_int { 1 }
        fn can_minimize(&self, _window: Option<&mut Window>) -> c_int { 1 }
        fn can_close(&self, window: Option<&mut Window>) -> c_int {
            let quitting = UI.with(|u| u.quitting.get());
            if !quitting && tray::online() && config::close_to_tray() {
                if let Some(w) = window { w.hide(); }
                return 0;
            }
            let browser = self.view.borrow().as_ref().and_then(|v| v.browser());
            browser.and_then(|b| b.host()).map_or(1, |h| h.try_close_browser())
        }
        fn linux_window_properties(&self, _window: Option<&mut Window>, properties: Option<&mut LinuxWindowProperties>) -> c_int {
            let Some(p) = properties else { return 0 };
            p.wayland_app_id = returned_string(config::APP_ID);
            p.wm_class_class = returned_string(config::APP_ID);
            p.wm_class_name = returned_string("whatsapp");
            1
        }
    }
}

wrap_browser_view_delegate! {
    struct ViewStyle { toolbar: ChromeToolbarType }
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn chrome_toolbar_type(&self, _browser_view: Option<&mut BrowserView>) -> ChromeToolbarType { self.toolbar }
    }
}

// ------------------------------------------------------------ process

/// WhatsApp Web gets every permission up front, so it never has to ask. Persistent
/// storage stops the engine from evicting its data when the disk fills up.
fn configure_profile(home: &str) {
    use sys::cef_content_setting_types_t::*;
    let Some(ctx) = request_context_get_global_context() else {
        return;
    };
    let url = CefString::from(home);
    for kind in [
        CEF_CONTENT_SETTING_TYPE_NOTIFICATIONS,
        CEF_CONTENT_SETTING_TYPE_MEDIASTREAM_MIC,
        CEF_CONTENT_SETTING_TYPE_MEDIASTREAM_CAMERA,
        CEF_CONTENT_SETTING_TYPE_PERSISTENT_STORAGE,
        CEF_CONTENT_SETTING_TYPE_AUTOPLAY,
        CEF_CONTENT_SETTING_TYPE_AUTOMATIC_DOWNLOADS,
        CEF_CONTENT_SETTING_TYPE_CLIPBOARD_READ_WRITE,
    ] {
        ctx.set_content_setting(
            Some(&url),
            Some(&url),
            ContentSettingTypes::from(kind),
            ContentSettingValues::from(sys::cef_content_setting_values_t::CEF_CONTENT_SETTING_VALUE_ALLOW),
        );
    }
    set_pref(&ctx, "browser.enable_spellchecking", |v| v.set_bool(1));
    // 5 = do not reopen last session's windows; we always create our own.
    set_pref(&ctx, "session.restore_on_startup", |v| v.set_int(5));
}

fn set_pref(ctx: &RequestContext, name: &str, set: impl Fn(&Value) -> c_int) {
    let Some(mut v) = value_create() else { return };
    set(&v);
    // CEF rejects the call without an error buffer.
    let mut error = CefString::from(" ");
    if ctx.set_preference(Some(&CefString::from(name)), Some(&mut v), Some(&mut error)) == 0 {
        eprintln!("whatsapp: could not set preference {name}");
    }
}

wrap_browser_process_handler! {
    struct BrowserProcess;
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let home = util::home_url();
            configure_profile(&home);
            let view = browser_view_create(
                Some(&mut AppClient::new()),
                Some(&CefString::from(home.as_str())),
                Some(&BrowserSettings::default()),
                None,
                None,
                Some(&mut ViewStyle::new(ChromeToolbarType::NONE)),
            );
            window_create_top_level(Some(&mut WinDelegate::new(RefCell::new(view))));
        }
        /// A second launch lands here in the running instance.
        fn on_already_running_app_relaunch(&self, _command_line: Option<&mut CommandLine>, _current_directory: Option<&CefString>) -> c_int {
            handle(Cmd::Show);
            1
        }
    }
}

wrap_app! {
    struct WhatsAppApp;
    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> { Some(BrowserProcess::new()) }
        fn on_before_command_line_processing(&self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            let (true, Some(cl)) = (text(process_type).is_empty(), command_line) else { return };
            for s in ["disable-background-networking", "disable-component-update", "disable-domain-reliability", "disable-breakpad", "no-pings", "no-first-run"] {
                cl.append_switch(Some(&CefString::from(s)));
            }
            // "basic" keeps cookies readable when the desktop keyring is locked or missing,
            // so the session is never lost to it.
            for (k, v) in [("host-resolver-rules", BLOCKED_HOSTS), ("disk-cache-size", DISK_CACHE_BYTES), ("password-store", "basic")] {
                cl.append_switch_with_value(Some(&CefString::from(k)), Some(&CefString::from(v)));
            }
        }
    }
}

/// Entry point for the main process and for every Chromium child process.
pub fn run() -> i32 {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::new();
    let mut app = WhatsAppApp::new();
    let code = execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if code >= 0 {
        return code; // child process, finished
    }

    let data = config::data_dir();
    if let Err(e) = std::fs::create_dir_all(&data) {
        eprintln!("whatsapp: cannot create {}: {e}", data.display());
        return 1;
    }
    let path = CefString::from(data.to_string_lossy().as_ref());
    let settings = Settings {
        root_cache_path: path.clone(),
        cache_path: path,
        persist_session_cookies: 1,
        log_severity: LogSeverity::DISABLE,
        ..Default::default()
    };
    if initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    ) != 1
    {
        // Also the normal path when another instance took over: that exits with 0.
        let code = get_exit_code();
        return if code == sys::cef_resultcode_t::CEF_RESULT_CODE_NORMAL_EXIT_PROCESS_NOTIFIED as i32 {
            0
        } else {
            code
        };
    }
    run_message_loop();
    shutdown();
    0
}
