<img src="assets/icons/128.png" width="96" alt="">

# WhatsApp for Linux

[![CI](https://github.com/MobsLInep/whatsapp/actions/workflows/ci.yml/badge.svg)](https://github.com/MobsLInep/whatsapp/actions/workflows/ci.yml)

A small Linux desktop app for [WhatsApp Web](https://web.whatsapp.com), written in Rust.

> **Unofficial.** Not affiliated with, endorsed by, or supported by WhatsApp LLC or Meta Platforms, Inc. "WhatsApp" and its logo are trademarks of their owner.

## Features

- **Tray icon** that shows unread chats. Closing the window keeps the app running.
- **Desktop notifications** with name, message and photo. Opening one opens the chat.
- **Start at login**, minimized to the tray (off by default, in the tray menu).
- **One window**: starting the app again brings up the running one.
- Links open in your default browser. Camera and microphone ask first.
- No telemetry, and no scripts are added to the WhatsApp page.

## Install

**Debian 13, Ubuntu 24.04+, Linux Mint 22+** (64-bit): download the `.deb` from [Releases](https://github.com/MobsLInep/whatsapp/releases), then:

```bash
sudo apt install ./whatsapp_0.1.0_amd64.deb
```

**From source, for your user only** (no root needed after the build tools):

```bash
sudo apt install build-essential cmake ninja-build
git clone https://github.com/MobsLInep/whatsapp && cd whatsapp
scripts/package.sh --no-deb
scripts/install.sh
```

You need [Rust](https://rustup.rs) 1.95 or newer. The first build downloads the web engine (several hundred MB). Set `CEF_PATH` to a folder to keep it between builds.

To remove it: `sudo apt remove whatsapp`, or `scripts/install.sh --uninstall`.

## Use

Open **WhatsApp** from the application menu and scan the QR code with your phone (*Settings → Linked devices*).

GNOME has no tray of its own; Fedora and Arch users need the *AppIndicator* extension. Without a tray, closing the window quits the app.

| What | Where |
|---|---|
| Session and cache (cache limited to 100 MB) | `~/.local/share/whatsapp` |
| Settings | `~/.config/whatsapp/config` |

## How it works

The Rust program embeds the Chromium engine through [CEF](https://github.com/tauri-apps/cef-rs) and shows the unmodified web page. Expect the memory use of a browser tab, a few hundred MB.

| File | Role |
|---|---|
| `src/browser.rs` | Window, navigation rules, permissions, downloads |
| `src/notify.rs` | Notification look and click handling |
| `src/tray.rs` | Tray icon and menu |
| `src/config.rs` | Settings, folders, start at login |
| `src/util.rs` | URL, title and file name helpers |

[`docs/SPEC.md`](docs/SPEC.md) is the original design plan and [`spike/`](spike/) the engine comparison behind it.

## Known limits

- Calls have not been tested yet.
- Raising the window from a notification needs `dbus-daemon`. With `dbus-broker` (Fedora, Arch) the chat opens but the window stays in the tray.
- Tested on Linux Mint 22.3 with XFCE on X11.

## Licence

[GPL-3.0-or-later](LICENSE). The bundled engine has its own licences, listed in `CHROMIUM-CREDITS.html` in the installed folder.
