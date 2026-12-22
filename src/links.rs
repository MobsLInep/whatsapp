//! Opening links in the user's default browser, normally or in a private window.
use crate::util;
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
};

pub fn open(url: &str) {
    if util::is_external_link(url) {
        run("xdg-open", &[], url);
    }
}

pub fn open_private(url: &str) {
    if util::is_external_link(url)
        && let Some(argv) = private_command()
        && let Some((program, args)) = argv.split_first()
    {
        run(program, args, url);
    }
}

fn run(program: &str, args: &[String], url: &str) {
    let mut c = Command::new(program);
    c.args(args)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match c.spawn() {
        // Reap the child without blocking the UI thread.
        Ok(mut c) => drop(thread::spawn(move || c.wait())),
        Err(e) => eprintln!("whatsapp: could not run {program}: {e}"),
    }
}

/// How the default browser opens a private window, or `None` if it does not say.
pub fn private_command() -> Option<Vec<String>> {
    let out = Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .output()
        .ok()?;
    let id = String::from_utf8(out.stdout).ok()?;
    let home = env::var("HOME").unwrap_or_default();
    let dirs = env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    env::split_paths(&dirs)
        .chain([PathBuf::from(home).join(".local/share")])
        .find_map(|d| fs::read_to_string(d.join("applications").join(id.trim())).ok())
        .and_then(|entry| private_exec(&entry))
}

/// Browsers list "new private window" as an action in their desktop entry.
fn private_exec(entry: &str) -> Option<Vec<String>> {
    entry
        .lines()
        .filter_map(|l| l.strip_prefix("Exec="))
        .find_map(|exec| {
            let argv: Vec<String> = exec
                .split_whitespace()
                .filter(|a| !a.starts_with('%') && !a.starts_with("@@"))
                .map(|a| a.trim_matches('"').to_string())
                .collect();
            argv.iter()
                .any(|a| {
                    let flag = a.trim_start_matches('-');
                    a.starts_with('-')
                        && matches!(flag, "incognito" | "private-window" | "inprivate" | "private")
                })
                .then_some(argv)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_private_window_action() {
        let brave =
            "[Desktop Entry]\nExec=/usr/bin/brave %U\n[Desktop Action x]\nExec=/usr/bin/brave --incognito\n";
        assert_eq!(private_exec(brave).unwrap(), ["/usr/bin/brave", "--incognito"]);
        let flatpak =
            "Exec=/usr/bin/flatpak run @@u %u @@\nExec=/usr/bin/flatpak run org.x --private-window\n";
        assert_eq!(
            private_exec(flatpak).unwrap(),
            ["/usr/bin/flatpak", "run", "org.x", "--private-window"]
        );
        assert_eq!(private_exec("Exec=epiphany %U\n"), None);
    }
}
