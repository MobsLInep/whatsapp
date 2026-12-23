<img src="assets/icons/128.png" width="96" alt="">

# WhatsApp for Linux

[![CI](https://github.com/MobsLInep/whatsapp-linux-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/MobsLInep/whatsapp-linux-rust/actions/workflows/ci.yml)

A small Linux desktop app for [WhatsApp Web](https://web.whatsapp.com), written in Rust.

> **Unofficial.** Not affiliated with, endorsed by, or supported by WhatsApp LLC or Meta Platforms, Inc. "WhatsApp" and its logo are trademarks of their owner.

## Features

- **Tray icon** that shows unread chats. Closing the window keeps the app running.
- **Desktop notifications** with name, message and photo. Opening one opens the chat.
- **Start at login**, minimized to the tray (off by default, in the tray menu).
- **One window**: starting the app again brings up the running one.
- **Right-click menus**: spelling suggestions, copy or save a photo, open a link in your browser or in a private window.
- **Drag and drop** files into a chat.
- **Stays logged in**, and never clears WhatsApp's saved messages and media by itself.
- No permission pop-ups: WhatsApp Web may use the camera, microphone and notifications. No other site can. Screen sharing still asks which screen to share.
- No telemetry, and no scripts are added to the WhatsApp page.

## Install

**Debian 13, Ubuntu 24.04+, Linux Mint 22+** (64-bit): download the `.deb` from [Releases](https://github.com/MobsLInep/whatsapp-linux-rust/releases), then:

```bash
sudo apt install ./whatsapp_*_amd64.deb
```

**From source, for your user only** (no root needed after the build tools):

```bash
sudo apt install build-essential cmake ninja-build
git clone https://github.com/MobsLInep/whatsapp-linux-rust && cd whatsapp-linux-rust
scripts/package.sh --no-deb
scripts/install.sh
```

You need [Rust](https://rustup.rs) 1.95 or newer. The first build downloads the web engine (164 MB) to `~/.cache/whatsapp-engine`.

To remove it: `sudo apt remove whatsapp`, or `scripts/install.sh --uninstall`.

## Use

Open **WhatsApp** from the application menu and scan the QR code with your phone (*Settings → Linked devices*).

GNOME has no tray of its own; Fedora and Arch users need the *AppIndicator* extension. Without a tray, closing the window quits the app.

| What | Where |
|---|---|
| Session, messages and media | `~/.local/share/whatsapp` |
| Settings | `~/.config/whatsapp/config` |

## How it works

The Rust program embeds the Chromium engine through [CEF](https://github.com/tauri-apps/cef-rs) and shows the unmodified web page. Expect the memory use of a browser tab, a few hundred MB.

| File | Role |
|---|---|
| `src/browser.rs` | Window, navigation rules, permissions, downloads |
| `src/notify.rs` | Notification look and click handling |
| `src/links.rs` | Opening links, private windows |
| `src/tray.rs` | Tray icon and menu |
| `src/config.rs` | Settings, folders, start at login |
| `src/util.rs` | URL, title and file name helpers |

[`docs/SPEC.md`](docs/SPEC.md) is the original design plan and [`spike/`](spike/) the engine comparison behind it.

The engine is [compiled from the official CEF source](engine/build.sh) on GitHub, because the ready-made builds cannot play the H.264 video and AAC sound that WhatsApp uses for GIFs, videos and status updates. `engine/SHA256` pins the exact file.

H.264 and AAC are covered by patents in some countries. If you distribute this app, check whether you need a licence.

## Known limits

- WhatsApp itself logs out linked devices when the phone has been offline for about 14 days. No desktop app can prevent that.
- The spelling dictionary is downloaded once from Google. Other Google services built into the engine are blocked.
- The login is protected by your user account, not by the desktop keyring. Anyone who can read your files can use it.
- Calls have not been tested yet.
- Raising the window from a notification needs `dbus-daemon`. With `dbus-broker` (Fedora, Arch) the chat opens but the window stays in the tray.
- Tested on Linux Mint 22.3 with XFCE on X11.

## Licence

[GPL-3.0-or-later](LICENSE). The bundled engine has its own licences, listed in `CHROMIUM-CREDITS.html` in the installed folder.
