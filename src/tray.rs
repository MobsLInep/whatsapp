//! StatusNotifierItem tray icon. Callbacks run on the tray's own thread and only
//! post commands to the UI thread, so neither side can block the other.
use crate::{
    browser::{Cmd, post},
    config,
};
use ksni::{
    Icon, MenuItem, OfflineReason, ToolTip, Tray,
    blocking::{Handle, TrayMethods},
    menu::{CheckmarkItem, StandardItem},
};
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

static ONLINE: AtomicBool = AtomicBool::new(false);
static HANDLE: OnceLock<Handle<AppTray>> = OnceLock::new();

/// A tray is visible, so hiding the window cannot strand the user.
pub fn online() -> bool {
    ONLINE.load(Ordering::Relaxed)
}

pub fn set_unread(n: u32) {
    if let Some(h) = HANDLE.get() {
        h.update(|t| t.unread = n);
    }
}

/// Register the icon, retrying while the desktop's panel is still starting.
pub fn start() {
    thread::spawn(|| {
        for _ in 0..30 {
            match AppTray::new().spawn() {
                Ok(h) => {
                    ONLINE.store(true, Ordering::Relaxed);
                    let _ = HANDLE.set(h);
                    post(Cmd::TrayReady);
                    return;
                }
                Err(_) => thread::sleep(Duration::from_secs(1)),
            }
        }
        eprintln!("whatsapp: no system tray found; the window will stay visible");
        post(Cmd::TrayLost);
    });
}

struct AppTray {
    unread: u32,
    normal: Vec<Icon>,
    attention: Vec<Icon>,
}

macro_rules! icons {
    ($($file:literal),*) => { vec![$(decode(include_bytes!(concat!("../assets/icons/", $file)))),*] };
}

/// PNG (RGBA8) to the ARGB32 big-endian layout the tray protocol uses.
fn decode(bytes: &[u8]) -> Icon {
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("bundled icon");
    let mut data = vec![0; r.output_buffer_size().expect("icon size")];
    let info = r.next_frame(&mut data).expect("bundled icon");
    assert_eq!(info.color_type, png::ColorType::Rgba, "icons must be RGBA");
    for px in data.chunks_exact_mut(4) {
        px.rotate_right(1);
    }
    Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    }
}

impl AppTray {
    fn new() -> Self {
        Self {
            unread: 0,
            normal: icons!("22.png", "32.png", "48.png"),
            attention: icons!("unread-22.png", "unread-32.png", "unread-48.png"),
        }
    }
}

impl Tray for AppTray {
    fn id(&self) -> String {
        "whatsapp".into()
    }
    fn title(&self) -> String {
        "WhatsApp".into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        if self.unread == 0 {
            self.normal.clone()
        } else {
            self.attention.clone()
        }
    }
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "WhatsApp".into(),
            description: match self.unread {
                0 => "No unread chats".into(),
                1 => "1 unread chat".into(),
                n => format!("{n} unread chats"),
            },
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        post(Cmd::Toggle);
    }
    fn watcher_online(&self) {
        ONLINE.store(true, Ordering::Relaxed);
    }
    fn watcher_offline(&self, _reason: OfflineReason) -> bool {
        ONLINE.store(false, Ordering::Relaxed);
        post(Cmd::TrayLost);
        true
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Show / Hide".into(),
                activate: Box::new(|_| post(Cmd::Toggle)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Reload".into(),
                activate: Box::new(|_| post(Cmd::Reload)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            CheckmarkItem {
                label: "Keep running in tray when closed".into(),
                checked: config::close_to_tray(),
                activate: Box::new(|_| {
                    report(
                        "save settings",
                        config::set_close_to_tray(!config::close_to_tray()),
                    )
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Start at login".into(),
                checked: config::autostart(),
                activate: Box::new(|_| {
                    report("change autostart", config::set_autostart(!config::autostart()))
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|_| post(Cmd::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

fn report(what: &str, r: std::io::Result<()>) {
    if let Err(e) = r {
        eprintln!("whatsapp: could not {what}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_icons_decode() {
        let t = AppTray::new();
        for i in t.normal.iter().chain(&t.attention) {
            assert_eq!(i.data.len() as i32, i.width * i.height * 4);
        }
        assert_ne!(t.normal[0].data, t.attention[0].data);
    }
}
