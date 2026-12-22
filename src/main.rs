//! WhatsApp: an unofficial Linux desktop client for WhatsApp Web.
//!
//! Shows the unmodified https://web.whatsapp.com in Chromium (CEF) and adds a tray
//! icon, desktop notifications and autostart. No script is run in the page.
mod browser;
mod config;
mod links;
mod notify;
mod tray;
mod util;

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("whatsapp {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // Chromium names its desktop entry from this; a parent app may have leaked its own.
    // SAFETY: first thing in main, no other threads exist yet.
    unsafe { std::env::set_var("CHROME_DESKTOP", format!("{}.desktop", config::APP_ID)) };
    std::process::exit(browser::run());
}
