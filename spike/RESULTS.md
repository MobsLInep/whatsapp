# Phase 1 spike results (in progress)

Machine: Linux Mint 22.3, XFCE on **X11**, 12 threads, 7.4 GiB RAM (about 2.5 GiB free with your apps open), PipeWire 1.0.5 with pipewire-pulse, `/dev/video0` present, xdg-desktop-portal 1.20 (gtk, kde and xapp backends), SNI watcher present.

Engines under test:

| ID | Engine | Version |
|---|---|---|
| S-A1 / S-A2 | CEF via `cef` 158.1.1+158.0.7 | CEF 158.0.7, Chromium **158.0.8127.108**, Chrome / Alloy runtime style |
| S-B | Qt WebEngine (PyQt6-WebEngine wheels) | Qt 6.12.0, WebEngine 6.140.1, Chromium **140.0.7339.264** (security level 158.0.8127.89) |
| S-C | WebKitGTK (distro) via wry 0.58.2 | **2.52.6** |

Privacy handling for every run:
- No script is injected into web.whatsapp.com.
- Logs are redacted: titles are reduced to the unread count, notifications to text lengths, URLs to hosts.
- Profiles live in `~/.cache/whatsapp-spike/` and are deleted after the spike.
- No screenshots of WhatsApp content are taken.

## Pre-session findings

### Capability probe
Source: `fixtures/capabilities.html`, our own local page, not WhatsApp.

| Engine | RTCPeerConnection | getUserMedia | getDisplayMedia | Notification API | RTCRtpScriptTransform | createEncodedStreams | Video codecs | Audio codecs |
|---|---|---|---|---|---|---|---|---|
| CEF Chrome style | yes | yes | yes | yes | yes | yes | VP8, AV1, VP9 (**no H.264**) | Opus, G722, PCMU, PCMA |
| CEF Alloy style | yes | yes | yes | yes | yes | yes | VP8, AV1, VP9 | same |
| Qt 6.140.1 | yes | yes | yes | yes | **no** | yes | VP8, AV1, VP9 | same |
| WebKitGTK 2.52.6 | **no** | yes | yes | yes | no | no | n/a | n/a |

Verdict input: WebKitGTK (distro build) **cannot place WebRTC calls** on this machine. This confirms §4.

### Sandbox (CEF)
Renderer and zygote processes run in separate user and pid namespaces with seccomp mode 2 (filter). `kernel.apparmor_restrict_unprivileged_userns=0` here, so no setuid `chrome-sandbox` is needed. Ubuntu-based systems with the restriction enabled will need an AppArmor profile (R8).

### S0, part 1: hosts before login
QR page only, nothing scanned. Log: `logs/S0-prelogin-hosts*.txt`.
- WhatsApp: `https://web.whatsapp.com`, `wss://web.whatsapp.com`, `https://static.whatsapp.net`.
- **CEF's own Google traffic** (privacy, H4):
  - `update.googleapis.com` (component updater)
  - `clients2.google.com/time` (network time)
  - `redirector.gvt1.com` / `*.gvt1.com` (spellcheck dictionary `en-gb-10-2.bdic` download)
  - `www.google.com` and `/async/folae`
- Effect of the switches in `logs/S0-privacy-flags.txt`:
  - **Chrome style:** no change.
  - **Alloy style:** removes the component updater and network time. The **dictionary download and `www.google.com` remain.**
- This becomes new risk R16, for P2/P6: it needs CEF preferences (spellcheck off or bundled dictionaries) plus a browser-process network block. It is not a calls blocker.

### Size and idle footprint
- CEF `libcef.so` from Spotify's "minimal" distribution is 1,493 MB unstripped and **285 MB stripped**.
- CEF on `about:blank` uses 412–472 MB PSS across 10–11 processes. Stripping does not change RAM.


### Memory: CEF vs plain Chromium, and tuning switches (2026-12-19)
Page: WhatsApp Web **QR page, logged out** (no account). PSS is summed over all processes and sampled 25–40 s after launch. Data: `logs/mem-flags-qrpage.csv` (single runs) and `logs/mem-qrpage-repeat.csv` (3 runs each).

| Config | Processes | PSS runs (MB) | Median |
|---|---|---|---|
| CEF 158 default (Chrome style) | 13 | 861, 875, 868 | **868** |
| CEF + `--enable-low-end-device-mode` | 12 | 793, 840, 870 | 840 |
| CEF + in-process GPU, 1 renderer, no spare renderer or BFCache, 50 MB disk cache, low-end | 12 | 850, 874, 847 | 850 |
| **Chromium 159 Flatpak `--app`** | ~20 | 553, 563, 674 | **563** |
| Chromium 159 + low-end mode | ~21 | 653, 654, 652 | 653 |

- The early single-run result "low-end mode −33%" (`mem-flags-qrpage.csv`) **did not reproduce**. Run-to-run variance on this page is ±100 MB or more.
- The tuning switches give no reliable saving. **CEF uses about 300 MB more than plain Chromium** on the same page.
- Per-process breakdown, one run:

| Process | CEF | Chromium |
|---|---|---|
| Main renderer | 357 MB | 240 MB |
| GPU (hardware, holds /dev/dri, no SwiftShader) | 182 MB | 150 MB |
| Browser | 129 MB | 124 MB |
| Extra V8 process | **160 MB** (unidentified; CEF children all report `--type=zygote`) | — |

- To investigate: the extra 160 MB process, the renderer difference, CEF's `minimal` build versus Chrome's PGO-optimized build, and a logged-in session (the QR page is not representative).

## Results table (§5.5)
To be filled in session 1.

| Test | S-A1 CEF Chrome | S-A2 CEF Alloy | S-B Qt | S-C WebKitGTK | Firefox | Chromium --app | Electron wrapper |
|---|---|---|---|---|---|---|---|
| T0 load | | | | | | | |
| T1 persist | | | | | | | |
| T2 text | | | | | | | |
| T3 media | | | | | | | |
| T4 voice note | | | | | | | |
| T5 voice call | | | | fail (no RTCPeerConnection) | | | |
| T6 video call | | | | fail (no RTCPeerConnection) | | | |
| T7 codecs | | | | n/a | | | |
| T8 camera path | | | | | | | |
| T9 screen share (X11) | | | | n/a | | | |
| T10 group call | | | | n/a | | | |
| T11 notification + click | | | | | | | |
| T12 unread | | | | | | | |
| T13 ring while hidden | | | | n/a | | | |
| T14 idle / call RAM, call CPU, start, size | | | | | | | |
