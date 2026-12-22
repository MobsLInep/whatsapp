//! Settings, XDG paths and the autostart entry.
use std::{env, fs, io, path::PathBuf};

pub const APP_ID: &str = "io.github.MobsLInep.WhatsApp";

fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").expect("HOME is not set")).join(fallback))
}

pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("whatsapp")
}

fn config_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("whatsapp/config")
}

fn autostart_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(format!("autostart/{APP_ID}.desktop"))
}

pub fn download_dir() -> PathBuf {
    let home = PathBuf::from(env::var_os("HOME").expect("HOME is not set"));
    let dirs =
        fs::read_to_string(xdg("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs")).unwrap_or_default();
    dirs.lines()
        .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))
        .map(|v| v.trim_matches('"').replace("$HOME", &home.to_string_lossy()))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join("Downloads"))
}

/// Closing the window keeps the app in the tray. On unless turned off.
pub fn close_to_tray() -> bool {
    !fs::read_to_string(config_file())
        .unwrap_or_default()
        .lines()
        .any(|l| l.replace(' ', "") == "close_to_tray=false")
}

pub fn set_close_to_tray(on: bool) -> io::Result<()> {
    let f = config_file();
    fs::create_dir_all(f.parent().expect("has parent"))?;
    fs::write(f, format!("close_to_tray={on}\n"))
}

pub fn autostart() -> bool {
    autostart_file().exists()
}

pub fn set_autostart(on: bool) -> io::Result<()> {
    let f = autostart_file();
    if !on {
        return fs::remove_file(f);
    }
    fs::create_dir_all(f.parent().expect("has parent"))?;
    fs::write(f, autostart_entry(&env::current_exe()?.to_string_lossy()))
}

fn autostart_entry(exe: &str) -> String {
    // Desktop Entry quoting: these characters are special inside a quoted Exec
    // argument, the file format unescapes backslashes once more, and % is a field code.
    let mut quoted = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=WhatsApp\nComment=Unofficial desktop client for WhatsApp Web\n\
         Exec=\"{quoted}\" --start-minimized\nIcon={APP_ID}\nTerminal=false\n"
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn autostart_exec_is_quoted() {
        let e = super::autostart_entry("/home/a b/50%/whatsapp");
        assert!(
            e.contains("Exec=\"/home/a b/50%%/whatsapp\" --start-minimized\n"),
            "{e}"
        );
    }
}
