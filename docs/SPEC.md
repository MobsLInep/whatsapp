# WhatsApp: an unofficial Linux desktop client for WhatsApp Web

**Specification v0.2, 2026-12-18. Status: v0.1 approved with changes for PHASE 1 (spike) only. Phase 2 needs approval of the spike verdict.**

> This app is an unofficial, independent project. It is not affiliated with, endorsed by, or supported by WhatsApp LLC or Meta Platforms, Inc. "WhatsApp" is a trademark of its owner and is used here only to describe compatibility.

The app is simply called WhatsApp (D17). The app ID is `io.github.MobsLInep.WhatsApp` (GitHub owner MobsLInep, Q4). Licence: GPL-3.0-or-later (D15).

---

> **Status:** this is the original design plan. Version 0.1 implements a simpler subset; the README describes what exists.

## 0. How to read this document

| # | Section | # | Section |
|---|---|---|---|
| 1 | Summary and recommendation | 12 | Non-functional requirements |
| 2 | Goal, non-goals, hard constraints | 13 | Security and threat model |
| 3 | Research: WhatsApp Web calling | 14 | Accessibility |
| 4 | Engine research and decision matrix | 15 | Packaging, distribution, naming |
| 5 | Day-one spike plan | 16 | Repository layout and build guide |
| 6 | Media stack | 17 | Test plan |
| 7 | Permission model | 18 | Roadmap |
| 8 | Call fallback and engine abstraction | 19 | Open questions and risks |
| 9 | Architecture | 20 | Decisions log |
| 10 | Feature specifications | 21 | Sources |
| 11 | Data and storage map | | |

Priority labels: **MUST**, **SHOULD** and **COULD**. Each feature has an ID such as `F08`. Acceptance criteria have IDs such as `F08.a`. Test cases refer to those IDs.

Confidence labels:
- **[verified]** is backed by a cited source, read on 2026-12-18.
- **[reported]** comes from secondary or press sources only.
- **[unverified]** is my engineering judgement and must be confirmed in the spike or in the named phase.

### 0.1 Answers to the blocking questions

| Question | Your answer | Effect on the spec |
|---|---|---|
| Calls a hard requirement? | Yes. A clear "continue in browser" fallback is acceptable only if no engine can do calls. | The engine must pass the call tests, so a Chromium-class engine is required (§4). §8 defines the fallback. |
| Accounts | Multi-account in v1 | The profile manager is in the MVP architecture. Its UI lands in phase 4. |
| Packaging | Flatpak first; AppImage, .deb, .rpm and AUR in v1.x | §15. Flathub acceptance is a risk; see R2. |
| Targets | Ubuntu/Debian GNOME, Fedora GNOME/KDE, Arch/KDE Plasma, tiling WMs (best effort) | Test matrix in §17. I also added **Linux Mint 22.3 XFCE on X11**, because that is the development machine. |

### 0.2 Defaults I chose (change any of them at approval)

1. Engine: **CEF (Chromium) through the `cef` crate**. QtWebEngine is the runner-up. WebKitGTK is re-evaluated when 2.56 ships (§4).
2. Settings UI: a **separate GTK4/libadwaita process**, launched on demand, that talks to the main process over D-Bus (D07).
3. Tray: **StatusNotifierItem** (D-Bus, through `ksni`). No GTK3 or libappindicator dependency in the main process.
4. User agent: **not overridden**. CEF's own Chrome user agent is sent unchanged (§9.6).
5. No script is injected into WhatsApp Web by default. The only optional injection is user CSS, which is off by default (§9.5).
6. Shell license: GPL-3.0-or-later (D15). Shell code only; CEF keeps its own BSD licence.
7. Languages: English UI in v1, with Fluent-based i18n scaffolding. RTL layout is supported in the shell UI from day one.
8. Rust edition 2024, MSRV 1.95. The development machine has rustc 1.96.0.
9. Updates: Flatpak through its repository. Other formats are updated by their own package managers. There is no in-app updater, and no network call to any developer server (§F31).
10. Downloads go to `$XDG_DOWNLOAD_DIR` by default. There is an option to ask every time.

---

## 1. Summary and recommendation

**WhatsApp Web now supports calls.** Meta launched voice and video calling, both 1:1 and group, plus screen sharing, on 2026-07-28. The rollout is gradual [verified: WhatsApp blog]. The help center says calling works on Windows, Linux and macOS, "works better on Chrome, Edge, Safari and Firefox", and that "some browser versions may not work" [verified: WhatsApp FAQ 2092488194268012]. So calls are reachable from a correctly configured embedded engine. No user-agent tricks are needed, because the check is not Chromium-only: Firefox and Safari are listed.

**The engine decides whether calls work**:

- **WebKitGTK (Tauri/wry) cannot do calls today.** WebKitGTK 2.54, the current stable series (2.54.5 shipped 2026-12-14), **disables WebRTC entirely**. Its GStreamer backend is being replaced by a LibWebRTC backend "expected to be available in the next release cycle" (2.56, "spring of 2027") [verified: WebKitGTK 2.54 highlights]. Distro builds of earlier versions did not enable WebRTC either [reported]. This rules it out for v1. It stays on a re-test list because it would win on RAM and size.
- **CEF (Chromium 158 through the `cef` crate 158.1.1)** gives Chrome-equivalent WebRTC, getUserMedia, PipeWire screen capture and a real Chrome user agent. A Tauri-based team reported that "WebRTC simply worked" after moving from WebKitGTK to CEF on Linux [reported: Lupyd blog]. Costs:
  - The download is about 2× that of a WebKitGTK app.
  - RAM is roughly the same as Chrome.
  - On Wayland, CEF must own the window through its Views framework. Embedding CEF in a GTK window on Wayland is still unmerged upstream [verified: CEF #2804, PR #4233].
  - Support for the JavaScript Notification API is **unconfirmed** [verified: CEF #3150 says it was disabled in the Alloy runtime; Chrome-runtime status unknown]. Spike test N1 covers this.
  - Official CEF builds exclude H.264 [verified]. Whether WhatsApp calls need H.264 is unknown; spike test T7 covers it.
- **QtWebEngine** also does WebRTC. It has a clean notification-presenter API that routes clicks back to the page. However:
  - Its Chromium base is older: Qt 6.11 is based on Chromium 140, with security patches backported up to 155 [verified: Qt wiki].
  - Using it from Rust means C++ glue through cxx-qt.
  - It brings the whole Qt stack.

  It is the fallback if CEF fails N1 or the call tests.

**Recommendation:** build on CEF, behind a narrow engine-host abstraction. The spike (§5) must prove six things on CEF before the MVP starts:
1. A 1:1 voice call.
2. A 1:1 video call.
3. Screen share on Wayland and on X11.
4. A group call.
5. Notifications.
6. QR pairing.

QtWebEngine runs the same tests as the comparison. If CEF fails calls or notifications and Qt passes, we switch to Qt (decision rule in §5.6).

**Honest performance expectation:**
- Against the Electron wrapper, a Rust+CEF shell will be about the same on RAM: perhaps 30–70 MB less, because there is no Node main process. It will be slightly smaller on disk and slightly faster to start, but it **will not be dramatically lighter**. Chromium plus WhatsApp Web (about 300–500 MB) dominates.
- Against a plain `chrome --app` window, expect parity on RAM. Chrome itself costs nothing extra to download if it is already installed.

The case for this app is integration, privacy, lockdown and ban-safety, not raw memory. §12 sets targets and measures them against both baselines.

---

## 2. Goal, non-goals, hard constraints

### 2.1 Goal
A fast-starting, well-integrated Linux desktop app that renders the unmodified https://web.whatsapp.com and keeps every feature WhatsApp Web offers, calls included. It adds tray, notifications, badges, deep links, file handling, multi-account and permissions management.

### 2.2 Non-goals
- No WhatsApp protocol code: no whatsmeow, Baileys or whatsapp-rust.
- No message automation, scraping, bulk or scheduled sending, or chat export.
- No changes to WhatsApp's UI beyond opt-in user CSS.
- No backend, accounts, sync or telemetry of our own.
- No macOS or Windows builds. The architecture does not prevent them, but they are out of scope.

### 2.3 Hard constraints and how each is enforced

| # | Constraint | How it is enforced in the design | How it is verified |
|---|---|---|---|
| H1 | No protocol reimplementation | The dependency policy in `deny.toml` bans known WhatsApp protocol crates. The only WhatsApp code that runs is WhatsApp's own page. | `cargo deny check bans` in CI |
| H2 | Ban-safety | No JS bridge exists on WhatsApp frames (§9.4). The injected-code register (§9.5) is complete and CI-checked. The user agent is not spoofed (§9.6). There is no automation of any kind. | A test fails if any `execute_java_script` call site exists outside `inject/` (§17.2). Code review checklist. |
| H3 | Minimal, read-only page interaction | Unread count comes from the engine's title-change callback, with no script. Permissions and notifications go through engine callbacks. CSS injection is opt-in. | Register in §9.5, and the test above |
| H4 | Privacy | No telemetry, analytics, crash upload or update ping. CEF crash reporting is disabled. Chromium's background services are switched off where CEF allows it (§13.5). Logs stay local and contain no message content. | Network capture test T-PRIV in §17.3: a 30-minute idle session, with every non-allowlisted host listed |
| H5 | Navigation lockdown | A main-frame allowlist (`https://web.whatsapp.com` only), a subresource allowlist (§9.7), and all popups and other links handed to the OpenURI portal. | Integration tests NAV-* (§17.2) |

---

## 3. Research: WhatsApp Web calling

### 3.1 What WhatsApp Web supports (as of 2026-12-18)

| Capability | Status | Source |
|---|---|---|
| 1:1 voice and video calls in the browser | **Launched 2026-07-28; "rolling out gradually and will be available to everyone soon"** | WhatsApp blog [verified] |
| Group voice and video calls | Included in the launch ("both one-on-one and group") | WhatsApp blog [verified] |
| Group size limits | **Unverified.** WABetaInfo expected "up to 32 participants" during the beta. Some press repeats "32 voice / 8 video". Meta's post gives no number. | WABetaInfo [reported] |
| Screen sharing | Supported ("including screen sharing") | WhatsApp blog [verified]. A beta report says it needs an active video call [reported]. |
| Call links, waiting room, call transfer between devices, QuickHD, noise suppression | Announced with the launch | WhatsApp blog, Android Headlines [verified/reported] |
| Supported OS | Windows, Linux, macOS | WhatsApp FAQ [verified] |
| Browsers | "Works better on Chrome, Edge, Safari and Firefox"; "some browser versions may not work" | WhatsApp FAQ [verified, read in a Hindi rendering and translated] |
| Account types and regions | **No restriction published.** Meta says "rolling out gradually". The beta began with Web-beta enrollees. Business accounts are not mentioned. | [unverified] |
| Encryption | End-to-end encrypted, as on mobile | WhatsApp blog [verified] |
| Hardware advice | Headset recommended to avoid echo | WhatsApp FAQ [verified] |

### 3.2 What WhatsApp Web needs from the browser

Inferred from the supported-browser list and from how browser calling works. The specifics are **[unverified]** and the spike confirms them.

- WebRTC: `RTCPeerConnection`, ICE with STUN/TURN, DTLS-SRTP. Insertable streams or encoded transforms *may* be used for end-to-end encryption. Firefox and Safari both support `RTCRtpScriptTransform`, and Chrome supports insertable streams. Spike test T5 records which APIs the page uses, through the engine's feature-usage logs and not through page scripts.
- `navigator.mediaDevices.getUserMedia` for audio and video.
- `getDisplayMedia` for screen share.
- Codecs: Opus is near-certain. VP8 is the only video codec all four listed browsers share without licensing problems. H.264 is possible, since Firefox (OpenH264) and Safari both have it. **CEF official builds lack H.264**, so test T7 checks which codec is actually negotiated, using `chrome://webrtc-internals` in the CEF build.
- Version gating: WhatsApp Web shows an "update your browser" page for old user agents. Past thresholds were Chrome 36+, 49+ and 60+, and Firefox 115+ [reported: forum threads]. A current Chromium (CEF 158 against Chrome stable 159/160 [reported]) is well inside any plausible threshold.

### 3.3 What could not be verified
- The exact minimum browser versions for calling.
- Whether group calls or screen share are server-gated per account or region.
- Whether WhatsApp uses any Chrome-only API for calls.
- The video codec WhatsApp prefers.

All of these are spike items (§5) and are listed in §19.

---

## 4. Engine research and decision matrix

### 4.1 Candidates

| ID | Engine | Rust integration | Current version (verified 2026-12-18) |
|---|---|---|---|
| A | **CEF** (Chromium Embedded Framework) | `cef` crate (tauri-apps/cef-rs), raw FFI through `cef-dll-sys`. Optionally Tauri v3 `tauri-runtime-cef` (3.0.0-alpha.8, pre-release). | `cef` 158.1.1+158.0.7 → Chromium 158 |
| B | **QtWebEngine** | `cxx-qt` 0.10.0 plus C++ glue, or a small C++ host process driven from Rust | Qt 6.11.3: Chromium 140.0.7339.264, security level 155. Qt 6.12 moves to a new WebEngine versioning scheme (6.140.x, 6.152.0 unreleased). |
| C | **WebKitGTK** through Tauri/wry or `webkit6` | `wry` 0.58.2, `webkit2gtk` 3.1.0, `webkit6` 0.6.1 | Stable 2.54.5 (**WebRTC disabled**). Dev 2.55.2. 2.56 is expected in spring 2027. |
| D | **System browser in app mode** (`chromium --app=… --user-data-dir=…`) | Rust launches and supervises it. Title and unread count would come over the DevTools protocol, read-only. | Whatever the user has installed |
| E | Electron | Not Rust. Baseline only. | Electron 45.x [reported: releases page] |
| — | WPE WebKit | Same WebRTC status as WebKitGTK | Same as C |
| — | Servo | No production WebRTC | Not viable |
| — | Gecko (Firefox) | No supported desktop embedding API | Not viable, although Firefox itself is a supported calling browser. |

### 4.2 Evidence per candidate

**A. CEF**
- WebRTC, getUserMedia and getDisplayMedia are Chromium's own.
- PipeWire screen capture on Wayland goes through the ScreenCast portal.
- PipeWire camera goes through the Camera portal (`WebRtcPipeWireCamera`). Chrome 127+ supports it [reported]; whether it is on by default is unverified, so spike test T8 runs with and without it.
- Wayland works only when CEF creates the windows through its Views framework (`CefWindow`) [verified: maintainer comment on #2804]. Embedding into a foreign toolkit window on Wayland (#2804, PR #4233) is still open. **Implication:** our main window *is* a CEF Views window, and shell overlays (banners, offline view) are CEF Views or internal pages. That is fine for this app.
- Official CEF builds (from Spotify's CDN, pulled by `cef-dll-sys`) exclude H.264 and AAC [verified]. Enabling them means building Chromium ourselves (≥16 GB RAM, 120 GB disk, about 4 hours on 16 cores [reported]) and taking on **patent licensing**. Avoid unless T7 proves it necessary.
- Notifications: CEF historically disabled the Web Notification API (Alloy runtime) [verified: CEF #3150]. The Chrome runtime is now CEF's default bootstrap, with Alloy-style browsers as an option since M126 [reported], and is expected to carry Chrome's notification implementation [unverified]. **Spike test N1** settles this.
- In Flatpak, Chromium's sandbox needs **zypak** (`ZYPAK_CEF_LIBRARY_PATH`) [verified: zypak README]. There is no CEF-specific Flathub BaseApp, so we bundle CEF and zypak.
- Security cadence: CEF branches follow Chrome stable, and the `cef` crate is republished per CEF release (158.x published 2026-12-12). Chrome is at 159, with 160 in early stable [reported]. We trail Chrome by about one milestone.

**B. QtWebEngine**
- WebRTC is supported. Screen capture on Wayland depends on a build-time PipeWire flag (`webengine-webrtc-pipewire`), which distros differ on [verified: Gentoo, Arch packaging notes].
- Proprietary codecs are off by default.
- Notifications use `QWebEngineProfile::setNotificationPresenter`. `QWebEngineNotification::click()` dispatches the click to the page, so **WhatsApp opens the right chat itself**, with no hooking. This is Qt's main advantage.
- The Chromium base lags. Feature APIs are frozen at Chromium 140 while security fixes are backported. Risk: WhatsApp may start requiring something newer.
- Rust from Qt means cxx-qt or C++, and the Qt event loop owns the main thread.
- Flatpak: `io.qt.qtwebengine.BaseApp` exists [verified].

**C. WebKitGTK**
- WebRTC is disabled in 2.54 [verified]. The LibWebRTC backend is targeted for the next cycle [verified].
- Even when built, it needs `enable-media-stream` (wry leaves it off) [verified: memry PR #6017] and the `enable-webrtc` setting, plus GStreamer plugin bundling [reported].
- Hybrid-GPU Wayland camera issues needed `WEBKIT_DISABLE_DMABUF_RENDERER=1` [reported: Lupyd].
- The notification API exists (`WebKitNotification`, with `clicked`).
- Lowest RAM and size. Best "native" feel with GTK.
- **Verdict: fails calls today. Re-test at 2.56.**

**D. System browser in app mode**
- Calls work, because it is real Chrome or Chromium.
- The tray, badge (title through a DevTools-protocol read) and single-instance can be bolted on.
- Problems:
  - It needs the user's browser, which is not in the Flatpak.
  - It needs a `--remote-debugging-port`, which is a local attack surface.
  - There is no control over navigation lockdown or permissions.
  - There is no Firefox equivalent (Firefox removed its SSB feature).
- **Used only as the call-fallback target and the "plain Chromium" benchmark baseline.**

### 4.3 Decision matrix

Scores run from 1 (poor) to 5 (best). Weights reflect your stated priorities, with calls a hard requirement. A score of 1 on "Call support" is disqualifying regardless of total.

| Criterion (weight) | A: CEF | B: QtWebEngine | C: WebKitGTK 2.54 | D: System browser --app |
|---|---|---|---|---|
| Call support (×5, gate) | **5**: Chromium WebRTC; H.264 caveat | 4: works; PipeWire screen capture depends on the build | **1 (gate fail)**: WebRTC disabled | 5 |
| User agent and feature-detection compatibility (×4) | 5: real Chrome 158 user agent, no override | 3: Chrome/140 features; reports "QtWebEngine" unless the user agent is set | 2: needs a Safari or Chrome user agent; spoof risk | 5 |
| Idle RAM (×2) | 2: Chrome-class | 2: Chrome-class plus Qt | 4 | 2 (shared if the browser is already running) |
| RAM in a call (×2) | 2 | 2 | n/a | 2 |
| Download and binary size (×2) | 2: about 110–140 MB compressed [unverified] | 2: Qt BaseApp is large | 5: system library | 5: nothing bundled |
| Startup time (×2) | 3 | 3 | 4 | 3 |
| Wayland support (×4) | 4: native through Ozone with Views; no foreign embedding | 4: native | 5 | 4 |
| Build and packaging complexity (×3) | 3: prebuilt binaries, zypak in Flatpak, ships libcef | 2: cxx-qt and C++ glue, Qt build | 5 | 2: depends on what the user has; poor lockdown |
| Long-term maintenance (×3) | 3: cef-rs is young but Tauri-backed; the CEF API is stable | 3: mature, but Rust bindings are thin | 4 | 2 |
| Security update cadence (×4) | 4: tracks Chrome within about 1 milestone; we must re-ship | 3: Qt patch cadence, Chromium base lags | 4: distro or runtime updates | 5: the browser auto-updates |
| Notifications with click to page (×3) | **? (N1 decides)**: 4 if the Chrome runtime routes them, 2 if not | 5: presenter API with `click()` | 4 | 3 (browser-native) |
| Shell control (lockdown, permissions, downloads) (×3) | 5: full handler set | 5 | 4 | 1 |
| **Weighted total (max 185; N1 = 4)** | **140** (130 if N1 = 2) | 123 | gate fail | 129 |

D scores well on paper because it bundles nothing and inherits browser updates. But it scores 1 on shell control, and it cannot meet H5 (navigation lockdown) or the permission model. So it is a fallback target, not a product option.

**Recommendation: A (CEF).** Runner-up: B (QtWebEngine), which becomes primary if CEF fails the call or notification gates. C (WebKitGTK) is re-tested at 2.56. D is used as the fallback target and a baseline only.

---

## 5. Day-one spike plan

### 5.1 Goal and timebox
Produce a calls verdict and engine choice with evidence. Timebox: **5 working days.**

### 5.2 Prerequisites (from you)
- A WhatsApp account on a phone, to scan the QR code. Prefer a non-critical or secondary account for the first runs.
- A second WhatsApp account (or a friend) to receive and place calls. A third account for the group-call test.
- Hardware: the dev laptop (Mint 22.3, XFCE/X11, 12 threads, 7.6 GB RAM). A USB webcam if no built-in one exists. A Bluetooth headset if available.
- A Wayland session for the Wayland rows: a live USB of Fedora Workstation (GNOME) and of Kubuntu or Fedora KDE, or a second partition.

Note: QR pairing is something only you can do. I will stop and ask you to scan at each engine.

### 5.3 Spike builds

| ID | What | Size |
|---|---|---|
| S-A1 | `spike/cef`: Rust and `cef` 158.1.1, one `CefWindow` loading web.whatsapp.com with the Chrome runtime. Handlers: permission, display (title), download, life-span, request; logging only. Profile dir in a temp folder. | about 400 lines |
| S-A2 | Same binary with `--alloy-style` | flag |
| S-B | `spike/qt`: a minimal QtWebEngine host with a notification presenter and permission handling. It tests the *engine*, not the Rust bindings. **Changed in v0.2:** it uses the PyQt6-WebEngine 6.140.1 wheels (Chromium 140, security level 158) in a venv. The distro's Qt WebEngine is 6.4.2, which is Chromium 102 and not representative. | about 150 lines |
| S-C | `spike/webkit`: wry 0.58 with `enable-media-stream` and `enable-webrtc` on, against the distro's WebKitGTK 2.52.6 (installed) | about 150 lines |
| S-D | Baselines: Firefox (installed), Chrome or Chromium `--app` (to install), Electron wrapper (Flathub `io.github.mimbrero.WhatsAppDesktop`) | none |

Every spike build logs, to stdout: permission requests (kind, origin), title changes, notification events, load errors, and renderer crashes. **No script injection in any spike.**

### 5.4 Test cases and pass/fail criteria

| ID | Test | Pass | Fail |
|---|---|---|---|
| T0 | Load and engine accepted | The QR code is shown. No "update your browser" or "browser not supported" page appears. | Any blocking page |
| T1 | QR pairing and restart | Pairing works. After quit and relaunch the chat list appears without a QR code, within 10 s. | A QR code again |
| T2 | Text messaging | Send and receive, both directions, under 3 s | Fails or stalls |
| T3 | Media send and receive | Send an image through the file picker (portal on Wayland) and receive and open one. Download a document to disk. | Any step fails |
| T4 | Voice note | Record 10 s with the microphone. The other side hears it. Play back a received one. | No mic, silence, or a permission loop |
| T5 | 1:1 voice call | Outgoing and incoming. Two-way audio for 2 minutes. No echo with a headset. Hang-up works on both sides. Record WebRTC stats. | Call button missing, no connect, one-way audio, or a drop |
| T6 | 1:1 video call | Camera shows on both sides for 2 minutes at ≥15 fps. Camera on/off and mute work. | No camera, or a black or frozen frame |
| T7 | Codec record | Write down the negotiated audio and video codecs (from `chrome://webrtc-internals` or `about:webrtc`) | — (informational; drives D05) |
| T8 | Camera path | Camera works with the V4L2 path **and** with `WebRtcPipeWireCamera` (CEF/Chrome). Record which works under Flatpak-like sandboxing. | Neither works |
| T9 | Screen share | During a video call, share the whole screen and one window. Wayland: the portal picker appears and the other side sees content. X11: a picker (Chrome's, or ours if Alloy) appears and the other side sees content. | No picker, or a black stream |
| T10 | Group call | A 3-party video call for 2 minutes | Fails |
| T11 | Notifications (N1) | A message arrives while the window is unfocused or hidden. A native notification appears with sender and preview. **Clicking it focuses the window and opens that chat.** | No notification. A notification whose click does not open the chat counts as a partial pass and is recorded as such. |
| T12 | Unread count | The title shows `(n) WhatsApp`, and the handler receives it within 1 s | Not received |
| T13 | Incoming call while hidden | The ringtone is audible and the window can be raised to answer | Silent or missed |
| T14 | Measurements | Idle RAM (PSS, all processes) after 10 minutes. RAM and CPU during a 5-minute video call. Cold start to chat list. Install size. (Methods in §12.) | — (informational) |

Each test runs on: X11 (Mint XFCE), GNOME Wayland (Fedora live) and KDE Wayland (Fedora KDE live). T5, T6, T9 and T11 are mandatory in all three sessions. The rest run in at least one.

### 5.5 Results table (to be filled in during the spike)

| Test | S-A1 CEF Chrome-style | S-A2 CEF Alloy-style | S-B Qt | S-C WebKitGTK 2.52 | Firefox | Chrome --app | Electron wrapper |
|---|---|---|---|---|---|---|---|
| T0 load | | | | | | | |
| T1 persist | | | | | | | |
| T2 text | | | | | | | |
| T3 media | | | | | | | |
| T4 voice note | | | | | | | |
| T5 voice call | | | | | | | |
| T6 video call | | | | | | | |
| T7 codecs | | | | | | | |
| T8 camera path | | | | | | | |
| T9 screen share X11 / GNOME-W / KDE-W | | | | | | | |
| T10 group call | | | | | | | |
| T11 notification + click | | | | | | | |
| T12 unread | | | | | | | |
| T13 ring while hidden | | | | | | | |
| T14 idle RAM / call RAM / call CPU / start / size | | | | | | | |

### 5.6 Decision rule
1. **CEF is chosen** if T0–T6, T9 and T10 pass on all three sessions, and T11 passes or partially passes.
   - If T11 is only a partial pass (no click-to-chat), the title-based notification fallback applies (§F08). The gap is reported to you before the MVP starts.
2. Else, if **Qt** passes those tests, Qt is chosen, and §9 is re-issued with a Qt engine host. Expect about 1 extra week.
3. If **neither** passes calls, I stop and report, with the §8 fallback as the proposal.
4. If T7 shows that H.264 is **required**, I stop and ask. The choices are a custom CEF build with licensing implications (D05), or Qt with a codec-enabled build.

Spike output: `spike/RESULTS.md` (the filled table, logs, screenshots, measurements) plus a one-page verdict.

---

## 6. Media stack

| Layer | Design (CEF) | Notes |
|---|---|---|
| Audio I/O | Chromium's PulseAudio backend, which talks to **pipewire-pulse** on modern distros and to PulseAudio on older ones. ALSA is a last resort (Chromium's built-in fallback). | Chromium has no native PipeWire audio path [unverified]. The Pulse API through pipewire-pulse is the standard route. |
| Camera | Default: V4L2 directly (needs `--device=all` in Flatpak). Preferred: **Camera portal with PipeWire** (`--enable-features=WebRtcPipeWireCamera`) when T8 shows it works, which lets the Flatpak drop `--device=all`. | D06 |
| Screen capture | Wayland: the **ScreenCast portal with PipeWire** (Chromium's default on Wayland). X11: Chromium's X11 capturer with its picker. In Alloy style, which has no picker, we build our own source picker (D04). | The portal shows its own source picker, so there is no double prompt in our UI. |
| Echo cancellation | Chromium's WebRTC audio processing (AEC3, noise suppression, AGC) is used when the page asks for `echoCancellation`, which is the default. We **do not** load PipeWire's echo-cancel module. If the user has it loaded, double processing is possible, and the docs say so. | WhatsApp also offers its own noise suppression toggle in calls [verified]. |
| Device selection | WhatsApp Web's in-call device menu picks among `enumerateDevices()`. The shell does **not** add a second device chooser. Settings links to the system sound settings and shows the current default input and output (read from PipeWire or Pulse through `pactl`-equivalent D-Bus, read-only). | Avoids conflicting device logic. |
| Bluetooth headsets | Profile switching (A2DP ↔ HFP/mSBC/LC3) is handled by PipeWire and WirePlumber. We document the "mic is silent because the headset is in A2DP" case and link to the fix. | Hardware matrix §17.5 |
| No camera | `getUserMedia({video})` fails with NotFoundError, and WhatsApp shows its own message. Voice calls still work. The shell adds nothing. | Acceptance C2.d |
| No microphone | WhatsApp shows its error. The shell shows a one-time info banner: "No microphone detected. Calls and voice notes need one." Detection: an engine media-access failure plus no Pulse source present. | C1.e |
| Busy device | Another app holds the camera, so NotReadableError, and WhatsApp handles it. | — |

---

## 7. Permission model

### 7.1 Two layers
1. **Engine permissions** (ours): a per-profile, per-origin decision store. Only `https://web.whatsapp.com` can ever be granted anything. Every other origin is denied silently.
2. **Desktop portal permissions** (the system's): Camera, ScreenCast and Background portal grants live in the xdg permission store. We cannot read or revoke these portably. Settings explains them and offers to run `flatpak permission-reset <app-id>` for you.

### 7.2 Policy table

| Permission | Default on first run | Prompt | Remembered | Notes |
|---|---|---|---|---|
| Notifications | Asked in the **first-run dialog** (pre-grant screen) | First run only | Yes | If you decline, unread badges still work |
| Microphone | Ask on first use | Native dialog: "Allow WhatsApp Web to use your microphone? [Allow] [Allow once] [Deny]" | If "Allow" | Voice notes and calls |
| Camera | Ask on first use | Same | If "Allow" | Video calls |
| Screen capture | Always handled by the portal or system picker each time | Portal picker (Wayland), engine picker (X11) | Never by us | The capture indicator stays visible |
| Clipboard read (async API) | Deny, ask on first request | Native dialog | If "Allow" | Paste with Ctrl+V uses the paste event and does **not** need this |
| Clipboard write | Allowed (Chromium default for user-gesture writes) | — | — | |
| Geolocation | **Deny**, no prompt | — | — | WhatsApp "share location" will show an error. Documented. Option to allow it per D13. |
| MIDI, USB, serial, HID, Bluetooth, sensors, storage-access, window-management, idle-detection | Deny, no prompt | — | — | |
| Persistent storage | Grant silently | — | — | Prevents eviction of the session |
| Downloads (multiple automatic) | Allow | — | — | WhatsApp saves media |

### 7.3 Behaviour
- Decisions are stored in `config.toml` under `[profiles.<id>.permissions]`.
- **Revoke** in Settings takes effect for new requests immediately. For streams that are already live, revoking reloads the page after a confirmation, because the engine cannot stop a live track.
- Prompts are modal to the window that asked and name the profile ("Work account wants to use your camera").
- Prompts are never shown while the window is hidden. The request waits until the window is shown, or times out after 30 s and is denied. For an incoming call while hidden, the tray icon pulses and a notification says "Call needs microphone permission". Clicking it shows the window and the prompt.

---

## 8. Call fallback strategy and engine abstraction

### 8.1 If the chosen engine cannot do calls reliably
- **Detection:** this is engine-level only, with no page hooks.
  - (a) The spike or release QA marks the engine and session combination "calls unsupported" in a capability table compiled into the build.
  - (b) At runtime, repeated `getUserMedia` or display-capture failures raised by the engine within one minute show the banner below.
- **User-visible:** a dismissible banner in the window: "Calls aren't working in this app on your system. [Open WhatsApp Web in your browser] [Learn why]". Help and the tray menu have a permanent "Open WhatsApp Web in browser" item.
- **What "open in browser" means:**
  - It opens `https://web.whatsapp.com` through the OpenURI portal.
  - The browser is a **separate linked device**. You link it once by QR. WhatsApp allows multiple linked devices, so both sessions can stay open.
  - We cannot transfer the call into the browser, except through WhatsApp's own Call Transfer feature, which is announced [verified] but untested by us.
- Honest limit: we cannot detect "you just clicked the call button" without hooking WhatsApp, so the banner is triggered by engine-level media failures, not by the click.

### 8.2 Engine abstraction

Every candidate engine needs to own the main loop and the top-level window: CEF Views on Wayland, Qt's event loop, GTK for WebKitGTK. So the seam sits at the **engine host** level. Below it, an engine-agnostic **core** holds all policy and desktop integration.

```rust
// crates/engine-api
pub trait EngineHost {
    fn run(self, core: CoreHandle) -> ExitCode;        // owns the main thread and loop
}
pub enum EngineEvent {                                 // engine → core
    TitleChanged { profile: ProfileId, title: String },
    PermissionRequest { profile: ProfileId, req_id: u64, origin: Origin, kinds: PermSet },
    NotificationShown { profile: ProfileId, id: u64, title: String, body: String, icon: Option<Vec<u8>> },
    NavigationRequested { profile: ProfileId, url: Url, kind: NavKind, user_gesture: bool },
    DownloadStarted { .. }, DownloadProgress { .. }, DownloadFinished { .. },
    LoadFailed { profile: ProfileId, code: i32 }, RendererGone { profile: ProfileId, reason: GoneReason },
    MediaAccessChanged { profile: ProfileId, audio: bool, video: bool },
    HoverUrl { profile: ProfileId, url: Option<Url> },
    WindowStateChanged { .. }, CloseRequested { profile: ProfileId },
}
pub enum EngineCommand {                               // core → engine
    CreateView { profile: ProfileId, url: Url, storage_dir: PathBuf, state: WindowState },
    Navigate { profile: ProfileId, url: Url }, Reload { .. }, SetZoom { .. },
    Show { .. }, Hide { .. }, Toggle { .. }, Focus { .. },
    PermissionDecision { req_id: u64, grant: PermSet },
    NotificationClicked { id: u64 }, NotificationClosed { id: u64 },
    SetAudioMuted { .. }, InjectUserCss { .. }, ShowBanner { .. }, DestroyView { .. }, Quit,
}
```

Swapping the engine means writing a new `engine-*` crate: about 1.5–3k lines and an estimated 1–2 weeks [unverified estimate]. The core, tray, notifications, portals, profiles, settings and packaging recipes do not change, apart from Flatpak base and finish arguments.

---

## 9. Architecture

### 9.1 Component diagram

```mermaid
flowchart LR
  subgraph MainProcess["whatsapp (browser process, Rust)"]
    direction TB
    EH["Engine host (engine-cef)<br/>CEF Views windows, handlers<br/>main thread = CEF UI thread"]
    CORE["Core (engine-agnostic)<br/>state machine per profile"]
    PM["Profile manager"]
    PB["Permission broker"]
    NAV["Navigation policy<br/>+ link opener"]
    NS["Notification service"]
    TRAY["Tray (SNI via ksni)<br/>+ launcher badge"]
    SS["Settings store<br/>config.toml / state.toml"]
    DBUS["D-Bus service<br/>io.github.MobsLInep.WhatsApp1<br/>single-instance + CLI + settings IPC"]
    PORT["Portal client (ashpd)<br/>OpenURI, FileChooser, Background,<br/>GlobalShortcuts, NetworkMonitor, Settings"]
    UPD["Update notifier<br/>(engine version / EOL check, offline)"]
    EH <-- "EngineEvent / EngineCommand<br/>(channels)" --> CORE
    CORE --- PM & PB & NAV & NS & SS & UPD
    CORE --- TRAY & DBUS & PORT
  end
  subgraph CEFChildren["Chromium child processes (sandboxed)"]
    R1["Renderer: web.whatsapp.com<br/>profile 1"]
    R2["Renderer: profile 2"]
    GPU["GPU process"]
    NET["Network service"]
    AUD["Audio / video capture utility"]
  end
  EH --- CEFChildren
  SET["whatsapp-settings<br/>(GTK4/libadwaita, separate process)"] -- D-Bus --> DBUS
  CLI["whatsapp --toggle / URL handler<br/>(second instance)"] -- D-Bus Activate --> DBUS
  NS -- "org.freedesktop.Notifications<br/>or Notification portal" --> DESK["Desktop shell"]
  TRAY -- "StatusNotifierItem<br/>com.canonical.Unity.LauncherEntry" --> DESK
  PORT -- D-Bus --> XDP["xdg-desktop-portal"]
```

### 9.2 Components

| Component | Responsibility | Crate |
|---|---|---|
| Engine host | Initializes CEF. Creates one `CefWindow` and browser per open profile. Implements the CEF handlers: display, permission, request, resource-request, life-span, download, dialog, context-menu, load, keyboard, JS-dialog. Translates them into `EngineEvent`s and executes `EngineCommand`s. | `engine-cef` |
| Core | Pure logic plus orchestration. Holds the per-profile state machine (Loading, Ready, Offline, Crashed, Locked, Hidden). Parses unread counts. Applies policies. | `core` |
| Profile manager | Creates, lists, renames and deletes profiles. Maps each profile to a storage dir and a CEF `RequestContext`. Wipes profiles. | `core::profile` |
| Permission broker | Applies the §7 policy table. Queues prompts. Stores decisions. Handles the hidden-window deferral. | `core::perm` |
| Navigation policy | Main-frame and subresource allowlists, deep-link rewriting, tracking-parameter stripping, the external opener. | `core::nav` |
| Notification service | Mute, DnD and per-profile settings. Chooses the backend (portal or `org.freedesktop.Notifications`). Maps actions back. Applies sound policy. | `desktop::notify` |
| Tray and badge | Tray icon (per profile, or merged) with menu. Unread overlay icon rendered in Rust (`tiny-skia`). Unity LauncherEntry signal. | `desktop::tray` |
| D-Bus service | Owns the well-known name, which gives single-instance. Activation, CLI verbs, and the settings API. | `desktop::dbus` |
| Portal client | All `ashpd` calls, with fallbacks outside portals (`xdg-open`, `global-hotkey` on X11). | `desktop::portal` |
| Settings store | Typed config with versioned migrations and atomic writes (write temp file, fsync, rename). Watches for changes. | `core::config` |
| Settings UI | Separate binary. GTK4 and libadwaita through relm4. Talks only to the D-Bus API. | `settings-ui` |
| Update notifier | Offline only. Compares the compiled-in engine release date against a support window. After 60 days it shows "This build's browser engine is getting old; update the app". No network call. | `core::update` |

### 9.3 Process and threading model

- **Processes:**
  - `whatsapp`, the browser process. Its main thread runs `cef::run_message_loop()`.
  - Chromium child processes: renderer per site-instance, GPU, network, utility and audio. They are spawned by CEF using the same executable with `--type=…`, so `main()` calls `cef::execute_process` first.
  - `whatsapp-settings`, only while Settings is open.
- **Threads in `whatsapp`:**
  - **Main / CEF UI thread.** All CEF Views and browser calls happen here.
  - **CEF-internal threads** (IO, file, and others), owned by CEF. Handlers that CEF calls off the UI thread post their work to the UI thread or the core.
  - **Tokio runtime**, multi-thread with 2 workers. It runs zbus (D-Bus service, tray, notifications), ashpd portal calls, timers (reconnect backoff, crash-loop window) and config I/O.
- **Cross-thread contract:**
  - Engine to core: a `tokio::sync::mpsc::UnboundedSender<EngineEvent>`.
  - Core to engine: `EngineCommand`s posted with `cef::post_task(ThreadId::UI, …)`.
  - The core never touches CEF objects. The engine never does blocking I/O on the UI thread.
- **Profiles:** each profile has its own `CefRequestContext` with `cache_path = <data>/profiles/<id>/engine`, which separates cookies, IndexedDB, Local Storage, Service Workers and the HTTP cache. All profiles share one browser process, so isolation is per storage partition and per renderer process (site isolation), not per OS process tree.

### 9.4 IPC contract

**(a) WhatsApp page ↔ shell: none.**
- No JavaScript bridge, `CefMessageRouter`, `window.*` object, or V8 extension is exposed to `web.whatsapp.com` frames.
- Everything the shell learns about the page comes from engine callbacks:

| Information | Engine callback (CEF) | Script needed? |
|---|---|---|
| Unread count | `CefDisplayHandler::OnTitleChange` | No |
| Permission requests | `CefPermissionHandler::OnRequestMediaAccessPermission`, `OnShowPermissionPrompt` | No |
| Notifications | Chrome-runtime native routing, or the title-based fallback (see F08) | No |
| Navigation and popups | `CefRequestHandler::OnBeforeBrowse`, `CefLifeSpanHandler::OnBeforePopup`, `OnOpenURLFromTab` | No |
| Subresource policy | `CefResourceRequestHandler::OnBeforeResourceLoad` | No |
| Downloads | `CefDownloadHandler` | No |
| File chooser | `CefDialogHandler::OnFileDialog`, routed to the FileChooser portal | No |
| Hovered link | `CefDisplayHandler::OnStatusMessage` | No |
| Media in use (call active) | `CefDisplayHandler::OnMediaAccessChange` | No |
| Crashes | `CefRequestHandler::OnRenderProcessTerminated` | No |
| Load errors | `CefLoadHandler::OnLoadError` | No |

**(b) Internal pages ↔ shell.** Bundled pages are served from a custom scheme `whatsapp://` (offline, call-unavailable, crash-loop, about). They contain no JS bridge either. Buttons are plain links to `whatsapp://action/<verb>`, which `OnBeforeBrowse` intercepts and cancels. The complete verb allowlist:

| Verb | Allowed from | Effect |
|---|---|---|
| `retry` | offline, crash-loop | Navigate the profile to `https://web.whatsapp.com/` |
| `open-in-browser` | call-unavailable, crash-loop | OpenURI `https://web.whatsapp.com/` |
| `disable-gpu-and-restart` | crash-loop | Set `hardware_acceleration=false` and restart |
| `open-settings` | all | Launch `whatsapp-settings` |

Any other `whatsapp://` URL is cancelled and logged. `whatsapp://` pages are refused if requested from a `https://` origin (scheme registered as local, non-fetchable from the web, CORS-disabled).

**(c) D-Bus API** (`io.github.MobsLInep.WhatsApp1` at `/io/github/MobsLInep/WhatsApp`, session bus). It is used by the second instance, the CLI and `whatsapp-settings`. Every method:

| Member | Signature | Purpose |
|---|---|---|
| `Activate(a{sv} platform_data)` | method | Show and focus the default profile. Forwards `activation-token`. |
| `Open(s uri, a{sv} platform_data)` | method | Deep link: validated and mapped by `core::nav` |
| `Toggle(s profile_id)` | method | Show or hide. Used by `whatsapp --toggle` and global shortcuts. |
| `Quit()` | method | Clean shutdown |
| `GetConfig() → s toml` | method | Full config, without secrets |
| `SetConfig(s key, v value) → b` | method | Validated by schema. Rejects unknown keys. |
| `ListProfiles() → a(ssbu)` | method | id, name, enabled, unread |
| `CreateProfile(s name) → s id` | method | |
| `RenameProfile(s id, s name)` | method | |
| `RemoveProfile(s id)` | method | **The main app shows a native confirmation dialog.** The D-Bus call alone never wipes data. |
| `ListPermissions(s id) → a(ssu)` | method | origin, kind, decision |
| `SetPermission(s id, s kind, u decision)` | method | |
| `ClearCache(s id)` | method | Deletes cache subfolders only; the session stays |
| `GetVersions() → a{ss}` | method | app, CEF, Chromium, runtime |
| `ConfigChanged(s key)` | signal | Settings UI refresh |
| `UnreadChanged(s id, u count)` | signal | Lets other tools build integrations |

The bus is same-user. Any process running as you can call this API, which matches the threat model (§13).

### 9.5 Register of injected scripts and styles (complete)

| ID | Kind | Default | Where | Exact content and purpose | Why it is safe |
|---|---|---|---|---|---|
| I1 | CSS (inserted through a one-line JS that appends `<style id="whatsapp-user-css">` with the CSS text JSON-escaped) | **Off** | Main frame of `web.whatsapp.com`, re-applied on each `OnLoadEnd` | User-supplied CSS from `<config>/themes/*.css`, or the bundled optional "compact" theme. Theming only. | Adds style only. Reads nothing, sends nothing. The script body is a fixed template; only the CSS string varies. |
| — | Zoom | — | — | Uses `CefBrowserHost::SetZoomLevel`, not CSS | — |
| — | Dark mode | — | — | Uses the engine colour scheme (`prefers-color-scheme`), not CSS | — |

Nothing else is injected. CI enforces this: a test greps the workspace and fails if `execute_java_script` or `ExecuteJavaScript` appears outside `crates/engine-cef/src/inject.rs`, and `inject.rs` may only contain I1's template.

### 9.6 User agent and fingerprint

- **Nothing is changed by default.** CEF sends Chromium's own user agent: `Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36` [unverified exact string; recorded in the spike]. It also sends its own UA client hints.
- Reason: it is a real, current Chrome-compatible engine, so no spoofing is needed.
- **Advanced override** (Settings → Advanced): a free-text user agent with a "reset" button and a warning. It exists only for the case where WhatsApp rejects the engine. If an override is ever made the default, it goes in the decisions log with a reason.
- Nothing else is altered: no canvas, WebGL, fonts, timezone, or languages spoofing.

### 9.7 Navigation and origin policy

**Main frame:** only `https://web.whatsapp.com/*`, plus internal `whatsapp://` pages.

**WhatsApp's own subresource hosts.** These come from WhatsApp's public network documentation as I recall it, which is **[unverified]**. Spike step S0 confirms them with a full session log.
- `web.whatsapp.com`
- `*.whatsapp.net`: `static.`, `mmg.` (media), `pps.` (profile photos), `media-*.cdn.`
- `*.whatsapp.com`
- `blob:` and `data:` from the page

The subresource policy ships in **log-only mode** in the MVP and is switched to **enforce** in phase 6, once a 2-week log shows no misses. Enforcing too early could break media silently.

WebRTC (ICE, STUN, TURN, and media) is not URL-based and is not affected by the subresource policy.

**Everything else:**
- Clicked links, `window.open`, `target=_blank` and popups are cancelled in the app and opened externally through the **OpenURI portal**, or `xdg-open` outside a portal.
- Before opening externally: the scheme must be `http`, `https`, `mailto` or `tel`; any other scheme is refused and logged. Tracking parameters are stripped when that option is on (F12).
- `https://web.whatsapp.com/send?...` and deep-link targets are handled internally (F11).

### 9.8 Crate and dependency list

Versions are from crates.io, queried 2026-12-18.

| Crate | Version | Purpose | Why this one |
|---|---|---|---|
| `cef` | 158.1.1+158.0.7 | CEF bindings (Chromium 158) | The only maintained Rust CEF binding (tauri-apps). Pulls prebuilt CEF through `cef-dll-sys`. |
| `cef-dll-sys` | 158.1.1+158.0.7 | FFI and binary download | Transitive. Pinned with `cef` |
| `tokio` | 1.54.2 | Async runtime for D-Bus and portals | zbus and ashpd integrate with it |
| `zbus` | 6.7.0 | D-Bus service and client | Pure Rust; no libdbus |
| `ashpd` | 0.14.3 | xdg-desktop-portal client | Complete portal coverage, including GlobalShortcuts, Background and NetworkMonitor |
| `ksni` | 0.3.9 | StatusNotifierItem tray | Pure D-Bus. Does not need a GTK main loop (unlike `tray-icon` 0.28, which needs GTK3 on Linux). [Its zbus backend is unverified; checked in phase 2] |
| `notify-rust` | 4.19.0 | `org.freedesktop.Notifications` outside Flatpak | Actions and close reasons. In Flatpak we use the portal through ashpd. |
| `global-hotkey` | 0.11.0 | X11 global shortcut fallback | Wayland uses the GlobalShortcuts portal |
| `serde` | 1.0.230 | Config serialization | Standard |
| `toml` | 1.2.3 | Config format | Human-editable |
| `directories` | 6.0.0 | XDG paths | Standard. Last release 2025-01, stable API |
| `url` | 2.5.9 | URL parsing for the policy | WHATWG-compliant |
| `tracing`, `tracing-subscriber` | 0.1.45 / 0.3.24 | Local logs | Rolling file, no network |
| `thiserror`, `anyhow` | 2.0.21 / 1.0.105 | Errors | Standard |
| `oo7` | 0.7.3 | Secret Service (app-lock secret) | Pure Rust. Uses the Secret portal in Flatpak |
| `gtk4`, `libadwaita`, `relm4` | 0.11.5 / 0.9.2 / 0.11.0 | Settings UI (separate process) | Native, accessible (AT-SPI), follows dark mode |
| `open` | 5.4.5 | `xdg-open` fallback when no portal | Small |
| `tiny-skia` | verify in phase 2 | Render the badge onto the tray icon | No C dependencies |
| `argon2` | verify in phase 4 | App-lock password hashing | RustCrypto |
| `fluent` | 0.17.0 | Shell UI i18n | RTL-aware |
| Tools: `cargo-deny`, `cargo-audit` | 0.22.3 / 0.23.0 | Supply-chain checks | CI-gated |

Considered and rejected:
- `single-instance` 0.3.3: unmaintained since 2021. A D-Bus name is better and works in Flatpak.
- `tray-icon` 0.28: needs the GTK3 loop.
- `wry` 0.58.2, `webkit6` 0.6.1: WebKitGTK path, spike only.
- `tauri` 2.13 or 3.0-alpha with `tauri-runtime-cef` 3.0.0-alpha.8: pre-release. The extra Tauri layer adds little for a single-page app, and it hides the CEF handlers we need.
- `cxx-qt` 0.10: only if Qt wins the spike.
- `keyring` 4.2.0: oo7 covers the Secret portal.

---

## 10. Feature specifications

Each feature is laid out as **Description / Behavior / Approach / Edge cases / Acceptance**. The phase in brackets is when the feature lands (§18).

### 10.1 Calls and media (highest risk)

**C1. Voice calls. MUST [P1 verdict, P3 polish]**
- *Description:* WhatsApp Web voice calls (1:1 and group) work in-app.
- *Behavior:*
  - The first call asks for microphone permission (§7).
  - The tray icon shows a "call active" state while a call runs.
  - Closing the window during a call asks "A call is in progress. Hide to tray / End call and quit / Cancel".
- *Approach:* engine WebRTC. Call-active comes from `OnMediaAccessChange`. When "close to tray" is off, the shell still hides instead of quitting while media is active.
- *Edge cases:*
  - Incoming call while hidden: the ringtone plays (page audio is never muted during a ring, see F10), and the notification raises the window.
  - Suspend or resume mid-call.
  - Headset (un)plugged mid-call: PipeWire moves the stream; WhatsApp re-enumerates.
- *Acceptance:*
  - C1.a: T5 passes in all 3 sessions.
  - C1.b: An incoming call while in tray rings and can be answered in 2 clicks or fewer.
  - C1.c: Closing the window mid-call never ends the call silently.
  - C1.d: 30-minute call with no drop on a stable network.
  - C1.e: With no microphone, the banner appears.

**C2. Video calls. MUST**
- *Description:* Video calls (1:1 and group) work in-app.
- *Behavior:* camera permission is requested on first use. The camera indicator is the system's.
- *Approach:* V4L2 or the PipeWire camera portal (D06).
- *Edge cases:*
  - The camera is used by another app.
  - Multiple cameras: picked in WhatsApp's own menu.
  - IR cameras listed as devices.
- *Acceptance:*
  - C2.a: T6 in 3 sessions.
  - C2.b: Switching cameras in WhatsApp's menu works.
  - C2.c: No black frames after suspend and resume.
  - C2.d: No camera means voice calls still work.

**C3. Screen share. MUST**
- *Description:* Share a screen or window during a video call.
- *Behavior:*
  - On Wayland, the portal picker appears.
  - On X11, the engine's picker appears, or ours in Alloy style (D04).
- *Approach:* `getDisplayMedia`, using the ScreenCast portal on Wayland.
- *Edge cases:*
  - Portal missing (tiling WMs without `xdg-desktop-portal-wlr` or `-hyprland`): show "Screen sharing needs xdg-desktop-portal-wlr / -hyprland" with a docs link.
  - NVIDIA with DMA-BUF.
  - A fractional-scaled monitor.
- *Acceptance:*
  - C3.a: T9 on X11, GNOME-W and KDE-W.
  - C3.b: Sway and Hyprland with their portal: pass or documented.
  - C3.c: A missing portal shows the message rather than failing silently.

**C4. Group calls. MUST.** As C1/C2 with 3 or more participants. *Acceptance:* T10 passes.

**C5. Devices and echo. SHOULD**
- *Approach:* as §6. Settings → Calls shows the current system default devices read-only, with "Open sound settings" (launches `gnome-control-center sound`, `systemsettings kcm_pulseaudio`, or `pavucontrol` if present).
- *Acceptance:*
  - C5.a: Bluetooth headset in HFP works for calls.
  - C5.b: Changing the system default during a call, then the WhatsApp device menu, moves audio.

**C6. Call fallback. MUST.** As §8.1. *Acceptance:* C6.a: forcing media failure (deny the portal) shows the banner, and "Open in browser" opens the default browser.

### 10.2 Core

**F01. Persistent session. MUST [P2]**
- *Behavior:* scan the QR code once. You stay logged in across restarts, reboots and app updates, until you log out in WhatsApp or remove the profile.
- *Approach:*
  - A per-profile persistent `CefRequestContext` cache path under `$XDG_DATA_HOME`.
  - "Persistent storage" is granted so the session is not evicted.
  - A clean shutdown flushes cookies and storage (`CefCookieManager::FlushStore`, then wait for browsers to close before `cef::shutdown`).
- *Edge cases:*
  - Engine major upgrade: Chromium migrates profiles forward.
  - **Downgrade:** Chromium may refuse a newer profile. We detect the version stamp in the profile and show "This profile was used by a newer version" rather than silently corrupting it.
  - Disk full: show an error.
  - WhatsApp's own 14-day inactivity logout of linked devices cannot be prevented, and we say so.
- *Acceptance:*
  - F01.a: Log in, reboot, launch: chat list without QR (T1).
  - F01.b: Upgrading the app from version N to N+1 keeps the session.
  - F01.c: `kill -9` of the main process, then relaunch, keeps the session.

**F02. Single instance. MUST [P2]**
- *Behavior:* launching again focuses the existing window. A deep link passed to the second launch is forwarded.
- *Approach:* own `io.github.MobsLInep.WhatsApp` on the session bus at start-up (`DoNotQueue`). If the name is taken, call `Activate` or `Open` on the owner and exit 0. CEF's `root_cache_path` lock is a second line of defence.
- *Edge cases:*
  - No session bus (exotic setups): fall back to a lock file plus a Unix socket in `$XDG_RUNTIME_DIR`.
  - Focus stealing prevention on Wayland: forward `XDG_ACTIVATION_TOKEN` (see F05).
- *Acceptance:*
  - F02.a: A second launch exits within 300 ms, and the first window shows.
  - F02.b: `whatsapp https://wa.me/15551234567` on the second launch opens that chat in the first.

**F03. Window state. MUST [P2]**
- *Behavior:* size, maximized state, fullscreen and zoom are remembered. Position is remembered on X11 only.
- *Approach:*
  - `state.toml` is keyed by a *monitor-setup fingerprint*: a hash of `(display count, each display's bounds and scale)` from `CefDisplay::GetAllDisplays`. A new setup inherits the closest previous one.
  - Zoom is stored per profile.
- *Edge cases:*
  - **Wayland does not let clients set their position.** That is the compositor's decision, so position is not restored on Wayland. This is a documented limitation.
  - A saved size larger than the current monitor is clamped.
  - A monitor removed: on X11, move to the primary display.
- *Acceptance:*
  - F03.a: Restart restores size and maximized state on all sessions, and position on X11.
  - F03.b: Unplugging an external monitor, then launching, opens the window fully visible.

**F04. Keyboard shortcuts. MUST (global: SHOULD) [P2, global P4]**

| Action | Default | Notes |
|---|---|---|
| Zoom in / out / reset | Ctrl+= / Ctrl+- / Ctrl+0 (also Ctrl+Plus, Ctrl+scroll) | Steps 50% to 300%. Stored per profile |
| Reload | Ctrl+R, F5 | Ctrl+Shift+R bypasses the cache |
| Quit | Ctrl+Q | Asks first if a call is active |
| Fullscreen | F11 | |
| Hide window | Ctrl+W, Esc in an empty state | Only if close-to-tray is on |
| Settings | Ctrl+, | |
| Next / previous profile | Ctrl+Shift+Tab / Ctrl+Tab | Multi-account |
| Show/hide (global) | Configurable, unset by default | |

- *Approach:*
  - App shortcuts are handled in `CefKeyboardHandler::OnPreKeyEvent`. **They must not shadow WhatsApp's own shortcuts** (Ctrl+Alt+…, Ctrl+Shift+…); the conflict table is checked in a test.
  - Global shortcut on Wayland: the **GlobalShortcuts portal** (KDE; GNOME since the 48 cycle [reported]; Hyprland).
  - Global shortcut on X11: `global-hotkey`.
  - Everywhere: the `whatsapp --toggle` CLI, which you can bind in any compositor or WM, including Sway.
- *Acceptance:*
  - F04.a: All app shortcuts work. Typing in WhatsApp is unaffected.
  - F04.b: The global toggle works on KDE-W, GNOME-W and X11, or the UI says why not.

### 10.3 Desktop integration

**F05. System tray. MUST [P2]**
- *Behavior:*
  - Icon with an unread badge.
  - **Left click** toggles the window.
  - **Menu:** Show/Hide, a list of profiles (multi-account), Mute notifications (checkbox), Open WhatsApp Web in browser, Settings, Quit.
- *Approach:* StatusNotifierItem through `ksni`. Unread is drawn on the icon (`IconPixmap`). `Activate` is left click, `ContextMenu` is right click, and `ProvideXdgActivationToken` (KDE) is used for focus.

| Desktop | Behaviour (documented to users) |
|---|---|
| KDE Plasma 6 | Native SNI. Works fully. |
| GNOME | **No tray without an extension.** Ubuntu ships "Ubuntu AppIndicators" enabled. Fedora and Arch need "AppIndicator and KStatusNotifierItem Support". Without it, close and minimize to tray are disabled automatically. |
| XFCE (Mint) | SNI through the status-notifier plugin, or the panel's systray with SNI support [verify on the dev machine] |
| Cinnamon, MATE, Budgie | SNI or AppIndicator supported [verify] |
| Sway/Hyprland | Waybar's `tray` module (SNI) |

- *Edge cases:*
  - No SNI host: detect through `org.kde.StatusNotifierWatcher.IsStatusNotifierHostRegistered`, or the watcher's absence. Disable the tray options and show a hint in Settings.
  - The watcher restarts (plasmashell crash): re-register.
- *Acceptance:*
  - F05.a: On KDE-W, GNOME (with extension), XFCE and Sway+Waybar, the icon, badge, left-click toggle and menu all work.
  - F05.b: On GNOME without the extension, the window never becomes unreachable.

**F06. Minimize/close to tray, start minimized, autostart. MUST (autostart SHOULD) [P2]**
- *Behavior:* close-to-tray and minimize-to-tray are both off by default, and only offered when a tray host exists. The first close with close-to-tray on shows a one-time hint: "WhatsApp is still running in the tray".
- *Approach:*
  - Autostart outside Flatpak: write `~/.config/autostart/io.github.MobsLInep.WhatsApp.desktop` with `Exec=whatsapp --start-minimized`.
  - Autostart in Flatpak: **Background portal** `RequestBackground(autostart=true, commandline=["whatsapp","--start-minimized"])`.
  - `--start-minimized` creates the browser hidden (it still loads, so notifications work). With no tray host, it starts minimized to the taskbar instead.
- *Acceptance:*
  - F06.a: Each toggle works.
  - F06.b: Autostart survives a reboot in Flatpak and in a native install.
  - F06.c: Start minimized with no tray host still leaves the window reachable.

**F07. Launcher/dock unread badge. SHOULD [P4]**
- *Approach:* emit `com.canonical.Unity.LauncherEntry.Update("application://io.github.MobsLInep.WhatsApp.desktop", {count, count-visible, urgent})`.
  - Supported by: KDE Plasma task manager, Ubuntu Dock / Dash-to-Dock, Plank, Latte.
  - **Not supported** by GNOME's stock dash without an extension. Documented.
  - Flatpak needs `--talk-name=com.canonical.Unity` [verify].
- *Behavior:* the count is the sum over enabled profiles, or the focused profile only (setting). The "urgent" hint is set for an incoming call.
- *Acceptance:* F07.a: The badge matches the title count within 1 s on KDE and Ubuntu Dock.

**F08. Native notifications. MUST [P2]**
- *Description:* WhatsApp's notifications appear as desktop notifications with sender and preview when WhatsApp provides them. WhatsApp's own setting controls previews.
- *Path A (preferred, if spike N1 passes):* the engine routes the page's `new Notification(...)` to our notification service, or to the OS directly.
  - Click is delivered to the page's own handler, so **WhatsApp opens the right chat itself**. No hooking: this is standard browser behaviour.
  - Our service adds the profile name, the mute state and the click-to-focus action.
- *Path B (if the engine shows notifications natively but gives us no hook):* the engine's own D-Bus notifications are used as-is. Mute and DnD are then implemented by toggling the notification permission for the session [verify behaviour]. Click-to-chat works if the engine routes it.
- *Path C (fallback, if the engine has no Notification API):*
  - **Title-based notifications.** When the unread count rises while the window is unfocused or hidden, show "WhatsApp: 3 unread chats" (no sender or preview, since we cannot get them without hooking). Click focuses the window only.
  - **Click-to-open-chat is not possible in path C** without reading WhatsApp's DOM or internals, which constraint H3 forbids.
  - Nearest acceptable alternative: WhatsApp itself highlights unread chats at the top of the list.
  - A rejected alternative, a polyfill that replaces `window.Notification`, is recorded in D10 and needs your explicit approval.
- *Backend:*
  - Flatpak: the Notification portal (actions are routed back through `org.freedesktop.Application.ActivateAction`, so the .desktop file must have `DBusActivatable=true` and we must implement `org.freedesktop.Application`).
  - Native: `org.freedesktop.Notifications` through `notify-rust`, with `default` action and `x-kde-origin-name`.
- *Edge cases:*
  - Many messages at once: coalesce per profile, at most one notification per chat tag (the engine's tag replacement).
  - Notification server absent: no-op.
  - Notifications are never shown while the window is focused and the profile is visible.
- *Acceptance:*
  - F08.a: Message to a hidden window gives a notification within 3 s (T11).
  - F08.b: Click focuses the window (all paths). Opens the chat (paths A and B).
  - F08.c: Mute suppresses all notifications.
  - F08.d: Notifications carry the profile name when multiple accounts exist.

**F09. Do-not-disturb and in-app mute. SHOULD [P4]**
- *Behavior:* tray "Mute notifications" with durations (1 h, 8 h, until I turn it back on).
- *DnD:* the desktop's own DnD already suppresses banners (GNOME, KDE). We additionally read:
  - KDE's `org.freedesktop.Notifications` `Inhibited` property.
  - GNOME's `org.gnome.desktop.notifications show-banners` through the Settings portal, if exposed [verify].

  While DnD is on, we also suppress *our* optional sound.
- *Acceptance:* F09.a: Mute or DnD on means no banners and no shell sound. The badge still updates.

**F10. Notification sounds. SHOULD [P4]**
- *Honest constraint:* WhatsApp Web plays its own in-page sounds. The only engine-level control is muting **all** page audio, which would also silence incoming-call ringing and voice-note playback.
- *Design:*
  - Native notifications are sent with `suppress-sound=true`, so the sound is never doubled.
  - "Notification sound" setting: **Use WhatsApp's sound** (default), or **Silent**. Silent is documented as: "turn off sounds in WhatsApp → Settings → Notifications; WhatsApp won't add any".
  - A separate tray toggle, **Mute all app audio**, calls `SetAudioMuted`. It warns that it also mutes calls and voice notes, and it auto-unmutes when a call starts (`OnMediaAccessChange`).
- *Acceptance:* F10.a: No doubled sounds. F10.b: Mute-all auto-unmutes when a call starts.

**F11. Deep links. SHOULD [P4]**
- *Behavior:* clicking `whatsapp://send?phone=…&text=…`, `https://wa.me/<number>[?text=…]` or `https://api.whatsapp.com/send?phone=…&text=…` in any app opens the chat in WhatsApp, with the text **prefilled, never sent**.
- *Approach:*
  - The .desktop file declares `MimeType=x-scheme-handler/whatsapp;`.
  - `https://wa.me` cannot be claimed system-wide from a .desktop file. Browsers handle https links. So https links work when passed on the command line or forwarded from an internal link, and we document "open with WhatsApp" for them.
  - Mapping: validate `phone` (digits only, 6–15 characters), percent-decode and re-encode `text` (max 4096 characters), then navigate to `https://web.whatsapp.com/send?phone=<n>&text=<t>`. This is WhatsApp's own supported URL. No script is used.
  - Multi-account: open in the last-focused profile, or ask (setting).
- *Edge cases:*
  - `wa.me/message/<code>` (business short links) and `chat.whatsapp.com/<invite>` (group invites): open in web.whatsapp.com if WhatsApp Web supports them, otherwise externally [verify].
  - Malformed input: show a notification "Invalid WhatsApp link".
  - Navigating reloads WhatsApp Web (a few seconds). Accepted.
- *Acceptance:*
  - F11.a: Each of the three forms opens the right chat, with text prefilled and not sent.
  - F11.b: Malicious inputs (`javascript:`, overlong, CRLF) are rejected; fuzz-tested.

**F12. External links, hover preview, tracking stripping. MUST / SHOULD / COULD [P2, P4]**
- *Behavior:*
  - (MUST) Every non-allowlisted link opens in the default browser through the OpenURI portal.
  - (SHOULD) Hovering a link shows its real target in a bottom-left status bubble (from `OnStatusMessage`). It shows the decoded host first, with punycode or IDN made visible.
  - (COULD, off by default) Strip `utm_*`, `fbclid`, `gclid`, `mc_eid`, `igshid` and other parameters before opening. The list is editable.
  - WhatsApp's own `l.facebook.com`/`l.wl.co` redirect wrappers are unwrapped to the target only if the target is in the `u=` parameter [verify format].
- *Acceptance:*
  - F12.a: NAV-1..6 tests pass.
  - F12.b: The hover bubble matches the opened URL.

**F13. Clipboard and drag-and-drop. MUST [P2]**
- *Behavior:* paste images, files and text into chats. Copy text and images out. Drag files from the file manager into a chat.
- *Approach:* engine-native (Chromium handles `paste` events, `text/uri-list` drops and image copy through the context menu). Wayland clipboard is through Ozone.
- *Edge cases:*
  - Paste of a file *path* from some file managers is `x-special/gnome-copied-files`. Chromium support for it is [unverified]; spike T3 includes it.
  - Flatpak drag from the host file manager uses the document portal automatically.
- *Acceptance:*
  - F13.a: Paste a screenshot (`PrtSc` then Ctrl+V) into a chat.
  - F13.b: Drag 3 files from Nautilus, Dolphin and Thunar.
  - F13.c: Copy an image from a chat and paste it into GIMP or LibreOffice.

**F14. File upload and download. MUST [P2]**
- *Behavior:*
  - Attach opens the **FileChooser portal** (native dialog for your desktop).
  - Downloads go to the configured folder (default `$XDG_DOWNLOAD_DIR`, or "ask every time").
  - On completion, a notification "Downloaded photo.jpg" with actions **Open** and **Open folder**.
- *Approach:*
  - `OnFileDialog` goes to ashpd FileChooser. Accept types are mapped to filters, and multi-select is preserved.
  - `OnBeforeDownload` sets the path with collision-safe naming. Completion uses OpenURI `OpenFile` or `OpenDirectory`.
- *Edge cases:*
  - Folder missing or not writable: fall back to asking.
  - Flatpak: the download folder must be granted (`--filesystem=xdg-download`). This is the only filesystem permission, and documented.
  - Dangerous file types (`.desktop`, `.sh`, `.AppImage`, executables): never auto-opened. "Open" goes through OpenURI, so the desktop decides, and the file is saved without exec bits.
- *Acceptance:*
  - F14.a: Upload single and multiple files through the portal on GNOME and KDE.
  - F14.b: Download a document, get the notification, and Open folder selects it.
  - F14.c: A `.desktop` attachment is not made executable.

**F15. Camera photo and screenshot for sending. COULD [P4]**
- *Behavior:* WhatsApp Web's own "Camera" attachment (if present) uses getUserMedia and works under C2. The tray item **"Take screenshot to clipboard"** uses the **Screenshot portal** and puts the image on the clipboard; you paste it with Ctrl+V.
- We do not insert it into the chat automatically, because that would require scripting.
- *Acceptance:* F15.a: The screenshot lands on the clipboard on GNOME and KDE.

**F16. Printing and saving media. SHOULD [P4]**
- *Behavior:* `window.print()` or Ctrl+P on an opened document uses the engine's print path (Chromium preview, or the GTK print dialog). "Save as" from WhatsApp's media viewer goes through the download flow (F14).
- *Acceptance:* F16.a: Print a PDF opened from a chat to "Print to file".

**F17. Emoji. SHOULD [P2 fonts, P4 picker]**
- *Behavior:*
  - WhatsApp's own picker works (it renders emoji as images in most places).
  - Emoji typed in text render in colour. Fontconfig fallback to **Noto Color Emoji**, which we bundle in Flatpak and AppImage, and declare as a dependency for deb, rpm and AUR.
  - System pickers: IBus (Ctrl+Shift+E / Super+.), Fcitx5 emoji, GNOME Characters and KDE's emoji selector (Meta+.) work through the IME or clipboard. We add a context-menu entry "Emoji picker…" that launches the desktop's picker if one is detectable.
- *Acceptance:* F17.a: A typed emoji renders in colour. F17.b: IBus and KDE pickers insert into the composer.

**F18. Spellcheck and context menu. SHOULD [P4]**
- *Behavior:*
  - Right click on editable text shows: suggestions, Add to dictionary, Cut, Copy, Paste, Paste as plain text, Select all, and the Spellcheck languages submenu.
  - On a selection: Copy, **Search the web for "…"** (opens the default search URL in the browser; the engine is configurable, default DuckDuckGo).
  - On links: Open link (external), Copy link address.
  - On images: Copy image, Save image as.
- *Approach:*
  - Chromium Hunspell through CEF preferences `spellcheck.dictionaries`.
  - **Dictionary download from Google's servers is disabled**, for privacy (H4). We bundle `.bdic` dictionaries for about 10 common languages and offer an **opt-in** "download more dictionaries", which states that it contacts Google.
  - Alternative: convert system Hunspell `.dic`/`.aff` to `.bdic` at install time [unverified feasibility].
  - `CefContextMenuHandler` builds the menu. Suggestions come from `GetDictionarySuggestions`.
- *Acceptance:* F18.a: A misspelt word shows suggestions in en-US and in a second language, with no network call to Google (proved by capture).

**F19. RTL, IME, compose, non-Latin input. MUST [P2]**
- *Approach:*
  - Chromium handles bidi.
  - X11: GTK IM module (IBus, Fcitx5).
  - Wayland: Chromium text-input-v3, enabled by `--enable-wayland-ime --wayland-text-input-version=3` [verify flags against Chromium 158].
  - Compose key through XKB.
- *Edge cases:* Fcitx5 on GNOME Wayland goes through the IBus emulation. Candidate-window placement.
- *Acceptance:*
  - F19.a: Type Arabic/Hebrew (RTL), Chinese (Pinyin via IBus and Fcitx5), Japanese (Mozc) and Hindi (m17n) in the composer on X11, GNOME-W and KDE-W.
  - F19.b: Compose sequences (é, €) work.

### 10.4 Display and appearance

**F20. Wayland-native, X11, fractional HiDPI. MUST [P2]**
- *Approach:*
  - Ozone platform auto-selection. We pass `--ozone-platform-hint=auto` and use Wayland if `WAYLAND_DISPLAY` is set. Override with `WHATSAPP_OZONE=x11`.
  - fractional-scale-v1 on Wayland.
  - X11 uses `Xft.dpi` and the GTK scale.
- *Edge cases:* NVIDIA on Wayland; mixed-DPI monitors; XWayland fallback is blurry and documented.
- *Acceptance:* F20.a: Text is crisp at 100%, 125%, 150% and 200% on GNOME-W and KDE-W; and at 100% and 200% on X11.

**F21. Dark mode. SHOULD [P4]**
- *Approach:* read `org.freedesktop.appearance color-scheme` (Settings portal) and watch it. Set the engine colour scheme (Chromium follows GTK/portal; CEF has an API for this [verify]). WhatsApp Web follows `prefers-color-scheme` when its own theme is "System default".
- Manual override: System / Light / Dark.
- *Acceptance:* F21.a: Changing the system scheme flips WhatsApp within 2 s, with no reload.

**F22. Custom CSS themes. COULD [P4]**
- *Behavior:* off by default. Settings → Appearance → "Custom CSS (advanced)" lists `.css` files in `<config>/themes/`. One bundled "compact" theme.
- A warning says that WhatsApp UI changes can break themes, and that themes cannot read or send data.
- *Approach:* I1 (§9.5). Content-size limit 256 KB. The CSS is never fetched from the network.
- *Acceptance:* F22.a: Enable, see the change, disable, back to normal, all without reload. F22.b: Off means zero injected code (verified by test).

**F23. Hardware acceleration toggle and software fallback. SHOULD [P4]**
- *Behavior:* Settings toggle (restart required). With it off, we pass `--disable-gpu --disable-gpu-compositing`.
- Automatic: if the GPU process crashes 3 times in 5 minutes, Chromium's own fallback kicks in. If renderer crashes persist, the crash-loop page offers "Disable GPU and restart".
- *Acceptance:* F23.a: The toggle works and persists. F23.b: The forced-crash test shows the offer.

### 10.5 Accounts and data

**F24. Multiple accounts. MUST (architecture P2, UI P4)**
- *Behavior:*
  - Settings → Accounts: add, rename, reorder, disable, remove.
  - Each enabled profile has its **own window**, its own optional tray icon (or one merged tray with a profile submenu, the default), a per-profile badge, and a name shown in the window title ("WhatsApp: Work").
- *Approach:* a separate `CefRequestContext` and storage dir per profile (§9.3, §11).
- *Edge cases:* the same WhatsApp account linked in two profiles is allowed. WhatsApp itself handles the "open in another window" case.
- *Acceptance:*
  - F24.a: Two accounts logged in at once with independent sessions, notifications and badges.
  - F24.b: Removing one leaves the other intact.

**F25. Log out and wipe. MUST [P2]**
- *Behavior:* "Remove this account from this computer" asks for confirmation, then:
  1. Closes the browser for that profile.
  2. Flushes it.
  3. Deletes `<data>/profiles/<id>/` recursively, and the profile's config and state entries.
- The dialog tells you to also remove the linked device on your phone (WhatsApp → Linked devices). We cannot log out server-side without scripting. The nearest alternative is to use WhatsApp's own "Log out" menu first; the dialog suggests that.
- *Acceptance:* F25.a: After a wipe, no files remain under the profile dir. The next open of that profile shows a fresh QR.

**F26. XDG storage. MUST [P2].** See §11. *Acceptance:* F26.a: No files are written outside the documented locations (checked with `inotifywait`/`strace -f -e trace=%file` in a test).

**F27. App lock. COULD [P4]**
- *Behavior:* off by default.
  - When on, the window shows a lock screen on launch and after N minutes hidden or idle. You unlock with a password.
  - Optional: unlock with your login password through polkit. This is **native packages only**; a Flatpak cannot install a polkit action, so in Flatpak it is password-only.
- *Approach:*
  - The Argon2id hash is stored in the Secret Service through `oo7`, using the Secret portal in Flatpak. It is never in plain config.
  - While locked, the browser view is **hidden and its audio muted**. It keeps running, so calls ring and notifications still work (with previews hidden while locked).
- *Honest limitation:* this is a **privacy screen, not encryption**. A process running as you, or anyone with disk access, can read the profile files. Chromium encrypts cookies with a Secret Service key, but **IndexedDB, where WhatsApp keeps its session, is not encrypted at rest**. We recommend full-disk encryption, and the UI says this.
- *Acceptance:* F27.a: The lock works. The wrong password is rate-limited. The hash is not on disk in plain config.

### 10.6 Reliability

**F28. Offline and reconnect. MUST [P2]**
- *Behavior:*
  - If the initial load fails with a network error, show `whatsapp://offline` ("You're offline. We'll reconnect automatically. [Retry]") with the time of the last attempt.
  - If the network drops **after** load, do nothing; WhatsApp's own reconnect banner handles it. Reloading would only lose state.
- *Approach:*
  - `OnLoadError` with `ERR_INTERNET_DISCONNECTED`, `ERR_NAME_NOT_RESOLVED` and similar goes to the offline page.
  - The NetworkMonitor portal (ashpd) triggers a retry when connectivity returns.
  - Backoff: 2, 5, 10, 30 and 60 seconds, capped.
- *Acceptance:* F28.a: Start with Wi-Fi off, get the offline page, turn Wi-Fi on, and the app is loaded within 10 s with no click.

**F29. Crash recovery. MUST [P2]**
- *Behavior:* if the renderer crashes or is OOM-killed, show the "Reloading…" overlay and reload automatically. The session persists because storage is on disk.
- *Loop guard:* more than 3 renderer crashes in 5 minutes means no more auto-reload. Show `whatsapp://crash-loop` with [Reload] [Disable GPU and restart] [Open in browser], plus the local log path.
- *Approach:* `OnRenderProcessTerminated`.
- *Acceptance:* F29.a: `kill -SEGV <renderer>` reloads with the session intact. F29.b: 4 crashes show the crash-loop page and no further reloads.

**F30. "Open in another window" and "update your browser" pages. SHOULD [P2]**
- *"WhatsApp is open in another window":* this is WhatsApp's own page, and its "Use here" button is your action.
  - We prevent causing it: single instance per profile (F02), and we never open web.whatsapp.com twice in one profile.
  - We do not detect or auto-click it, because that would need DOM reading or automation.
- *"Update your browser":*
  - Prevention: ship a current Chromium (F31) and never override the user agent by default.
  - Detection without reading the DOM is **not reliably possible**. If the title stays "WhatsApp" with no QR or chat list, we cannot tell.
  - Mitigation: Help → "WhatsApp says my browser is unsupported" opens a page explaining the user-agent override and the update path.
- *No loops:* the app never auto-reloads except for the crash case (guarded), the offline case (backoff) and an explicit user action.
- *Acceptance:* F30.a: Opening a second window of the same profile is impossible. F30.b: There is no code path that reloads on a timer while the app is online.

**F31. Engine security updates. MUST [P5]**
- *Policy:*
  - When Chrome ships a stable security release with a Critical or High fix, and the matching CEF build or `cef` crate is published, we release within **7 days**.
  - Routine CEF bumps happen monthly.
  - The CEF version is pinned exactly (`=158.1.1+158.0.7`).
- *Automation:* a scheduled CI job (daily) checks crates.io for a new `cef` version. It opens a PR with the bump, runs the full integration suite under Xvfb and weston, and builds the Flatpak.
- *Delivery:*
  - Flatpak updates through its repository (§15).
  - AppImage: zsync update information plus AppImageUpdate.
  - deb and rpm: our signed APT and DNF repositories.
  - AUR: version bump.
  - No in-app network update check. The offline "engine is old" notice (§9.2) covers people who never update.
- *Acceptance:* F31.a: The bump-PR job works end to end on a dry run.

### 10.7 Settings UI

**F32. Settings window. MUST [P2 minimal, P4 full]**
- A separate GTK4/libadwaita process (`whatsapp-settings`), opened from the tray, Ctrl+, or the window menu.
- Pages:
  1. **General:** tray icon, close to tray, minimize to tray, start minimized, autostart, global shortcut.
  2. **Notifications:** enable, previews (follow WhatsApp), mute schedule, sound policy (F10), DnD awareness.
  3. **Calls:** current devices (read-only), open sound settings, camera path (auto / V4L2 / portal; advanced).
  4. **Permissions:** per profile and kind, shows Allowed, Denied or Ask, with Revoke, plus "Reset portal permissions".
  5. **Appearance:** theme (system/light/dark), zoom default, custom CSS (advanced), high contrast (follows system).
  6. **Downloads:** folder, ask every time.
  7. **Spelling:** languages, download dictionaries (opt-in).
  8. **Accounts:** add, rename, remove, wipe.
  9. **Advanced:** hardware acceleration, user-agent override (with warning), subresource policy mode (log / enforce), open logs folder, clear cache.
  10. **About:** app version, CEF, Chromium and runtime versions, license, the "unofficial, not affiliated" notice, and a link to the source.
- Changes apply live through D-Bus `SetConfig`, except those marked "restart required".
- *Acceptance:* F32.a: Every option round-trips through `config.toml` and takes effect. F32.b: Fully keyboard-operable. F32.c: Orca reads every control.

---

## 11. Data and storage map

`<id>` = `io.github.MobsLInep.WhatsApp`.
- Native installs use the XDG base dirs.
- Flatpak maps them under `~/.var/app/<id>/{config,data,cache,.local/state}`.

| What | Where (native) | Contents | Sensitive? | Removed by |
|---|---|---|---|---|
| Config | `$XDG_CONFIG_HOME/whatsapp/config.toml` | Settings, profile list (id, name), permission decisions | Low | Uninstall leaves it. "Reset settings" removes it. |
| Themes | `$XDG_CONFIG_HOME/whatsapp/themes/*.css` | User CSS | Low | You |
| Window state | `$XDG_STATE_HOME/whatsapp/state.toml` | Geometry per monitor setup, zoom, last profile | Low | Reset |
| Logs | `$XDG_STATE_HOME/whatsapp/logs/whatsapp.log.N` | App events, errors, URLs of *blocked navigations* (no query strings). **No message content, titles beyond the unread count, or contact names.** 5 × 1 MB rotation. | Low–medium | Settings → Clear logs |
| Engine root | `$XDG_DATA_HOME/whatsapp/` (CEF `root_cache_path`) | Shared CEF state such as `Local State` | Medium | Wipe all |
| Profile session | `$XDG_DATA_HOME/whatsapp/profiles/<uuid>/engine/` | Cookies (encrypted by Chromium with the Secret Service key where available), **IndexedDB (WhatsApp session keys, message cache: unencrypted at rest)**, Local Storage, Service Worker, permissions DB | **High** | F25 wipe |
| Profile HTTP cache | `…/profiles/<uuid>/engine/{Cache,Code Cache,GPUCache}` | Cached static assets and media | Medium | "Clear cache" (session kept) |
| Spell dictionaries | `$XDG_DATA_HOME/whatsapp/dictionaries/` | `.bdic` files | None | Uninstall |
| Downloads | `$XDG_DOWNLOAD_DIR` or your choice | Files you save | Yours | You |
| Crash dumps | **None.** Crashpad is not configured; no dumps are written. | — | — | — |
| Secrets | Secret Service (keyring) item `whatsapp/app-lock` | Argon2id hash | Medium | Disabling app lock |

Chromium's HTTP cache lives inside the profile dir rather than `$XDG_CACHE_HOME`. Splitting it per profile is not supported cleanly by CEF [unverified]. That is a documented deviation from the XDG convention.

---

## 12. Non-functional requirements

### 12.1 Targets
These are provisional and get revised after the spike. Each is also stated relative to the baselines, because the engine dominates.

Reference machine: the dev laptop (Mint 22.3, 12 threads, 7.6 GB RAM, NVMe). Logged-in account with about 200 chats.

| Metric | Target (absolute) | Target (vs baselines) | Method |
|---|---|---|---|
| Shell overhead to first window | ≤ 400 ms | — | `WHATSAPP_TRACE=1` timestamps from `main()` to the first `OnAfterCreated` |
| Cold start to usable chat list (page cache dropped) | ≤ 5 s p50 over 10 runs | ≤ Chrome `--app` + 10% | Screen recording at 60 fps (`wf-recorder`/`ffmpeg x11grab`). Frame count from launch click to a rendered chat list. Repeated with `echo 3 > /proc/sys/vm/drop_caches` between runs. |
| Warm start (second launch after quit) | ≤ 2.5 s p50 | ≤ Chrome `--app` + 10% | Same |
| Idle RAM, window open, after 10 minutes | ≤ 550 MB PSS (all processes) | ≤ Chrome `--app` + 5%; ≤ Electron wrapper | `smem -t -P whatsapp` or the sum of `/proc/*/smaps_rollup` over the process tree; median of 5 samples, 1 minute apart |
| Idle RAM, hidden in tray, after 30 minutes | ≤ 500 MB PSS | — | Same. Chromium occlusion throttling applies. We do **not** discard the renderer, because notifications need it. |
| 1:1 video call, 5 minutes, 720p | RAM ≤ 900 MB PSS. CPU ≤ 150% of one core on average. | ≤ Chrome + 10% on both | `pidstat -r -u 5` over the tree. Camera at 720p30. |
| Download size | Flatpak ≤ 140 MB; AppImage ≤ 150 MB | Report against Electron (Flathub) | Measured on the release artifacts |
| Installed size | ≤ 400 MB | Report | `flatpak info --show-size`, `du -sh` |
| Battery, idle in tray, 60 minutes | ≤ Chrome `--app` + 10% (wakeups/s and W) | — | `powertop --csv` and RAPL energy (`perf stat -e power/energy-pkg/`) on battery, screen at fixed brightness |
| Shell main-process RSS | ≤ 40 MB (excluding libcef shared mappings) | Electron main process is typically 60–100 MB [unverified] | `smaps_rollup` of the main pid minus libcef private mappings |

### 12.2 Honest outlook
- **Shell overhead, start-up and the main process:** Rust should win against Electron.
- **Total RAM:** about a tie with Chrome `--app` and a small win against Electron.
- **Download size:** about a tie with Electron, a loss against WebKitGTK, and a loss against an already-installed browser.
- **Calls:** a tie with Chrome.

If the measurements show that WhatsApp loses on a metric, the release notes and README will say so.

### 12.3 Benchmark protocol
A script `bench/run.sh` drives all candidates in the same session with the same account:
1. WhatsApp.
2. `google-chrome --app=https://web.whatsapp.com --user-data-dir=…`.
3. The Electron wrapper `io.github.mimbrero.WhatsAppDesktop` from Flathub.
4. Firefox (for calls only).

It writes `bench/results/<date>.csv`. Each run alternates the order of candidates, and the machine is idle. Results are published in the repository.

---

## 13. Security

### 13.1 Engine posture
- **Sandbox on.** Chromium's renderer sandbox uses user namespaces and seccomp-bpf natively. In Flatpak it goes through zypak, which uses the Flatpak sandbox API (its strength is debated: weaker than Chromium's own per the community [reported]).
- We never pass `--no-sandbox`. Start-up refuses to run if the sandbox is unavailable, unless you set `WHATSAPP_I_ACCEPT_NO_SANDBOX=1`, which shows a persistent warning banner.
- **Site isolation** stays at Chromium's default (on).
- **No node-style APIs.** No JS bridge, no V8 extensions, no `CefMessageRouter` on web frames (§9.4).
- **Remote debugging off.** No `--remote-debugging-port` in release builds. The DevTools shortcut is disabled in release and enabled only with `--devtools` in debug builds.
- **Allowlisted navigation** (§9.7). The `whatsapp://` scheme cannot be fetched from web origins.
- **Permission broker** denies by default (§7).
- **Downloads** are never auto-opened or executed (F14).

### 13.2 Memory-safety posture
- Shell code is safe Rust with `#![forbid(unsafe_code)]` in every crate except `engine-cef`, where FFI requires `unsafe`. There it is wrapped in small, reviewed modules (`unsafe` blocks counted and listed in CI output).
- CEF and Chromium are C++. Their memory-safety exposure is Chromium's, and it is mitigated by sandboxing and timely updates (F31).

### 13.3 Supply chain
- `cargo deny`: licences, bans (including WhatsApp protocol crates such as `whatsapp-rust` and any `*baileys*`/`*whatsmeow*` bindings), sources (crates.io only), duplicate warnings.
- `cargo audit` runs on every PR and daily.
- `Cargo.lock` is committed. CEF binaries are verified by SHA-256 pinned in the build, not just the version.
- Releases: reproducible builds (§15.5), signatures (§15.5) and SBOMs (`cargo cyclonedx`).

### 13.4 Threat model

| Threat | Example | Mitigations | Residual risk |
|---|---|---|---|
| **Compromised page** (WhatsApp Web serves malicious JS, or an XSS in it) | Script tries to reach the shell, read local files, or exfiltrate data | No bridge to the shell. Chromium sandbox and site isolation. Permissions only for prompted kinds. Navigation lockdown. File access only through the portal and your choice. | Anything WhatsApp Web itself could do in a browser tab (read your chats), which no wrapper can prevent |
| **Malicious link in a chat** | `javascript:`, `file:`, `data:` URLs, or a homograph phishing link | External opening only for http/https/mailto/tel. Hover preview shows the real host, with IDN made visible. Tracking-strip option. No in-app navigation away from WhatsApp. | You still choose to open the link in your browser |
| **Malicious download** | `invoice.pdf.desktop`, a script, a polyglot file | Never auto-opened. No exec bit. Opening goes through the desktop's handler. The Flatpak has no access outside the download dir. | You run it yourself |
| **Malicious deep link** | A crafted `whatsapp://send?phone=…&text=<huge or CRLF>` from a web page in your browser | Strict validation and length caps. Text is only prefilled, never sent. Fuzz tests. | Social engineering through prefilled text |
| **Malicious local user (other uid)** | Reads `~/.local/share/whatsapp` | Standard Unix permissions: dirs `0700`, files `0600`, enforced at start-up | Root or physical access: use full-disk encryption |
| **Malicious process as the same uid** | Reads IndexedDB, calls our D-Bus API, injects through `LD_PRELOAD` | Out of scope by design: the same uid can do anything. The D-Bus wipe requires on-screen confirmation. Flatpak limits *our* reach, not theirs. | Full compromise of the session. App lock (F27) is not protection here. |
| **Engine 0-day** | A renderer RCE through crafted media | Sandbox, fast updates (F31), the "old engine" notice | Window between the Chrome fix and our release (≤ 7 days by policy) |
| **Supply-chain compromise** | A malicious crate or tampered CEF binary | §13.3 | Residual |

### 13.5 Privacy hardening (Chromium background services)
Disabled through CEF settings and switches. The exact list is verified against Chromium 158 in phase 6:
- Safe Browsing (network lookups)
- Spellcheck dictionary auto-download
- Translate
- Component updater
- Field trials / variations
- Metrics reporting (UMA)
- Crash upload
- Domain reliability
- Network prediction (prefetch)
- Optimization guide
- GCM / push messaging (WhatsApp Web does not need web push while open [verify])

Test T-PRIV (§17.3) captures every host contacted during a 30-minute session, and fails on any host outside the WhatsApp allowlist, apart from STUN/TURN. Those are WhatsApp's own, identified by protocol.

---

## 14. Accessibility

| Area | Requirement | Approach | Acceptance |
|---|---|---|---|
| Web content | Orca can read WhatsApp Web | Chromium's AT-SPI bridge. Accessibility is enabled when an AT is detected; we also pass `--force-renderer-accessibility` when `org.a11y.Status.ScreenReaderEnabled` is true [verify]. | A11Y-1: Orca reads the chat list and messages on GNOME-W and X11 |
| Shell UI | Prompts, banners and internal pages are accessible | CEF Views widgets have accessible names. Internal pages use semantic HTML and ARIA. The settings app is GTK4 (AT-SPI built in). | A11Y-2: Orca announces every prompt and button |
| Keyboard-only | Every shell action works without a mouse | Shortcuts (F04). Tray menu reachable through SNI keyboard navigation (desktop-dependent). Settings fully tabbable. | A11Y-3: complete the checklist with keyboard only |
| Focus on restore | Showing from the tray puts focus in the WhatsApp composer or chat list, not nowhere | After `Show`, call `CefBrowserHost::SetFocus(true)`. On Wayland, use an xdg-activation token where provided (KDE SNI, D-Bus `platform_data`). GNOME may show "WhatsApp is ready" instead of raising; documented. | A11Y-4: restore by keyboard, and typing goes to WhatsApp |
| High contrast | The shell follows system high contrast. WhatsApp content follows `prefers-contrast` / forced colours where WhatsApp supports it | libadwaita high contrast. Chromium maps GTK or portal contrast to `prefers-contrast` [verify]. | A11Y-5: shell UI legible in HC mode |
| Zoom | 50–300% | F04 | — |
| Reduced motion | Shell overlays honour `prefers-reduced-motion` (GTK enable-animations / portal) | — | — |

---

## 15. Packaging and distribution

### 15.1 Flatpak (first)

| Item | Value |
|---|---|
| Runtime | `org.freedesktop.Platform` **25.08** confirmed on Flathub. **26.08** is released upstream (2026-09) [reported]; we move to it if it is on Flathub at P5 start. |
| SDK extensions | `org.freedesktop.Sdk.Extension.rust-stable` |
| Engine | CEF minimal distribution (same SHA-256-pinned tarball as native builds) plus **zypak** built as a module, with `ZYPAK_CEF_LIBRARY_PATH` set |
| Fonts | Noto Color Emoji module |

`finish-args`, each with its reason:

```yaml
finish-args:
  - --share=network                 # WhatsApp
  - --share=ipc                     # X11 MIT-SHM
  - --socket=wayland
  - --socket=fallback-x11
  - --socket=pulseaudio             # audio in/out (pipewire-pulse); no PipeWire-native audio path in Chromium
  - --device=dri                    # GPU
  - --device=all                    # webcams via V4L2: REMOVED if the camera portal path passes T8 (D06)
  - --filesystem=xdg-download       # default download folder; everything else via FileChooser portal
  - --talk-name=org.kde.StatusNotifierWatcher      # tray
  - --talk-name=org.freedesktop.Notifications      # only if Chromium-native notifications (path B) are used; else portal
  - --talk-name=com.canonical.Unity                # launcher badge [verify needed]
  - --own-name=io.github.MobsLInep.WhatsApp             # implicit for app id; listed for clarity
  - --env=ZYPAK_CEF_LIBRARY_PATH=/app/lib/whatsapp/libcef.so
```

Not requested: `--filesystem=home` or `host`, `--talk-name=org.freedesktop.secrets` (the Secret portal is used instead), `--socket=session-bus`, `--device=input`.

**Flathub risk (R2).** Flathub's requirements say that **"simple web wrappers" will not be accepted** unless submitted by the upstream developer [verified: docs.flathub.org requirements]. Their quality guidelines also say a wrapper must not use the official name or icon [verified]. WhatsApp has substantial native integration, but acceptance is at reviewers' discretion. Plan:
1. Host our own Flatpak repository: an OSTree repo on GitHub Pages or a static host, with a `.flatpakrepo` and `.flatpakref`, GPG-signed. This is the guaranteed channel.
2. Also submit to Flathub with a cover note listing the native features. If rejected, (1) remains.

### 15.2 Other formats (v1.x)
- **AppImage:** built with `appimage-builder` or linuxdeploy. Bundles libcef and the Chromium resources. Relies on the host's GTK, Pulse and portals. zsync update info. Chromium's sandbox needs unprivileged user namespaces. On Ubuntu 24.04+, AppArmor restricts them, so we ship a documented AppArmor profile snippet or rely on the user-namespace sandbox [verify for Ubuntu 24.04/26.04].
- **.deb** (Debian 13, Ubuntu 24.04/26.04, Mint 22) and **.rpm** (Fedora 43/44): installs to `/opt/whatsapp`, wrapper at `/usr/bin/whatsapp`, and a signed APT/DNF repository. Ubuntu packages include an AppArmor profile allowing `userns` for `/opt/whatsapp/whatsapp`.
- **AUR:** a `whatsapp` PKGBUILD from source, plus `whatsapp-bin`.

### 15.3 Desktop integration files
- `io.github.MobsLInep.WhatsApp.desktop`:
  - `Name=WhatsApp`
  - `GenericName=Messaging client`
  - `Comment=Unofficial desktop client for WhatsApp Web`
  - `Categories=Network;InstantMessaging;Chat;`
  - `MimeType=x-scheme-handler/whatsapp;`
  - `DBusActivatable=true`
  - `StartupWMClass=whatsapp`
  - `Actions=new-window;quit;`
  - `X-GNOME-UsesNotifications=true`
- Icons: SVG (scalable) plus PNG at 16, 22, 24, 32, 48, 64, 128, 256 and 512, a symbolic SVG for the tray, and a high-contrast variant.
- AppStream `io.github.MobsLInep.WhatsApp.metainfo.xml`:
  - Description states "unofficial; not affiliated with WhatsApp or Meta".
  - `<content_rating type="oars-1.1">` with social-chat intense.
  - Screenshots without real personal data.
  - `<launchable>`, `<releases>`, `<url type="vcs-browser">`, and `<developer>`.
- Validated with `appstreamcli validate` and `desktop-file-validate`.

### 15.4 Name, icon, trademark
The app is called WhatsApp and uses the standard WhatsApp icon (D17). Both are trademarks of WhatsApp LLC. The notice "Unofficial. Not affiliated with, endorsed by, or supported by WhatsApp LLC or Meta Platforms, Inc." appears in the metainfo, the package description and the README.

### 15.5 CI, reproducibility, signing, update channel
- **GitHub Actions:**
  - `ci.yml` on each PR: fmt, clippy `-D warnings`, unit tests, deny/audit, the injected-code grep test, and integration tests under `weston --backend=headless` and Xvfb.
  - `flatpak.yml`: flatpak-builder and `flatpak-builder-lint`.
  - `release.yml` on a tag: builds every format, runs SBOM, sign, publish.
  - `cef-bump.yml`, daily (F31).
- **Reproducible builds:**
  - Pinned toolchain (`rust-toolchain.toml`), `--locked`, and `SOURCE_DATE_EPOCH`.
  - `-C remap-path-prefix`, `codegen-units=1`, `strip=symbols`, `lto="thin"`.
  - CEF tarball pinned by SHA-256.
  - Verified by building twice in different runners and comparing hashes with `diffoscope` (release gate from P6).
  - Flatpak builds are reproducible to the degree flatpak-builder allows; documented.
- **Signing:**
  - Release artifacts are signed with **minisign** or **Sigstore cosign** (keyless through GitHub OIDC) (D14).
  - APT and DNF repositories use a dedicated offline GPG key.
  - The Flatpak repository uses its own GPG key.
- **Update channels:** `stable` only in v1, with a `beta` Flatpak branch from P5 for engine-bump testing.

---

## 16. Repository layout and build guide

### 16.1 Layout
```
whatsapp/
├─ Cargo.toml                    # workspace; edition 2024; rust-version = "1.95"
├─ rust-toolchain.toml
├─ deny.toml
├─ crates/
│  ├─ core/                      # engine-agnostic logic: config, profiles, perm, nav, unread, deep links, update notice
│  ├─ engine-api/                # EngineHost trait, EngineEvent/EngineCommand
│  ├─ engine-cef/                # CEF host; the ONLY crate with unsafe; inject.rs (I1 only)
│  ├─ desktop/                   # D-Bus service, tray (ksni), notifications, portals (ashpd), badge, autostart, shortcuts
│  └─ settings-ui/               # whatsapp-settings binary (GTK4/libadwaita/relm4)
├─ app/                          # whatsapp binary: wires core + engine-cef + desktop; execute_process entry
├─ resources/
│  ├─ pages/                     # offline.html, crash-loop.html, call-unavailable.html, about.html (no JS)
│  ├─ themes/compact.css
│  └─ dictionaries/              # .bdic (fetched at build from a pinned source + SHA-256)
├─ data/                         # .desktop, metainfo.xml, icons/, dbus service file
├─ packaging/
│  ├─ flatpak/io.github.MobsLInep.WhatsApp.yml
│  ├─ appimage/  deb/  rpm/  aur/PKGBUILD  apparmor/
├─ spike/                        # cef/, qt/, webkit/, RESULTS.md (phase 1 only; kept for history)
├─ bench/                        # run.sh, results/
├─ tests/                        # integration tests + local fixture server (https, self-signed)
├─ docs/                         # user docs, ADRs (decisions log mirrored), privacy.md, security.md
└─ .github/workflows/
```

### 16.2 Build and run
Prerequisites on all distros: Rust ≥ 1.95 through rustup. The CEF binary distribution is downloaded automatically by `cef-dll-sys` at build time (about 300 MB [unverified]), or set `CEF_PATH` to a pre-extracted copy, as the cef-rs README describes [verified].

Package names are **[verify in P2]**. They cover CEF runtime libraries and the GTK4 settings UI.

```bash
# Debian 13 / Ubuntu 24.04+ / Mint 22
sudo apt install build-essential pkg-config cmake ninja-build \
  libgtk-4-dev libadwaita-1-dev libdbus-1-dev \
  libnss3 libatk-bridge2.0-0 libcups2 libxkbcommon0 libgbm1 libdrm2 \
  libasound2t64 libpulse0 libxcomposite1 libxdamage1 libxrandr2 \
  xdg-desktop-portal fonts-noto-color-emoji

# Fedora 43/44
sudo dnf install gcc pkgconf-pkg-config cmake ninja-build \
  gtk4-devel libadwaita-devel dbus-devel \
  nss atk at-spi2-atk cups-libs libxkbcommon mesa-libgbm libdrm \
  alsa-lib pulseaudio-libs libXcomposite libXdamage libXrandr \
  xdg-desktop-portal google-noto-color-emoji-fonts

# Arch
sudo pacman -S --needed base-devel pkgconf cmake ninja gtk4 libadwaita dbus \
  nss at-spi2-core libcups libxkbcommon mesa libdrm alsa-lib libpulse \
  libxcomposite libxdamage libxrandr xdg-desktop-portal noto-fonts-emoji

# all
git clone https://github.com/MobsLInep/whatsapp-linux-rust && cd whatsapp-linux-rust
cargo build --release --locked
cargo run --release -p whatsapp               # dev run; profile under ~/.local/share/whatsapp
cargo test --workspace                       # unit + integration (needs weston or Xvfb for integration)
flatpak-builder --user --install --force-clean build packaging/flatpak/io.github.MobsLInep.WhatsApp.yml
```

Building CEF from source, which is only needed if D05 decides H.264 is required, needs ≥ 16 GB RAM and about 120 GB disk [reported]. **The dev machine (7.6 GB RAM, 82 GB free) cannot do it.** It would need a large CI runner or a rented builder.

---

## 17. Test plan

### 17.1 Unit tests (`core`, `desktop`)
- Unread parser: `"(3) WhatsApp"` → 3, `"WhatsApp"` → 0, localized variants, garbage → no change.
- Navigation policy: allowlist matrix, scheme rules, IDN, `whatsapp://` verbs.
- Deep links: every form, plus property-based fuzzing (`proptest`) for no panics and no unsafe output.
- Tracking stripper.
- Config: schema, migrations v1→vN, atomic write, unknown-key rejection.
- Permission broker: policy table, deferral while hidden, revoke.
- Monitor-setup fingerprint and nearest-match.
- Crash-loop guard and offline backoff timers (tokio time paused).
- Badge renderer: golden images.

### 17.2 Integration tests (`tests/`)
Harness: the real `whatsapp` binary under `weston --backend=headless` and Xvfb. It has a test-only `--test-origin=https://localhost:8443` that is **compiled only with `--features test-harness`, so release builds cannot be pointed elsewhere**. It runs against a local fixture server that imitates *browser API usage*, not WhatsApp: it sets the title, calls `new Notification`, `getUserMedia`, `window.open`, downloads and file inputs.

| ID | Checks |
|---|---|
| NAV-1…6 | Main-frame block, popup goes external (OpenURI mock on a private bus), scheme refusal, `whatsapp://` not fetchable from https, subresource log and enforce |
| PERM-1…5 | Prompt shown, decision persisted, revoke, other origin denied silently, geolocation denied |
| NOTIF-1…3 | Notification reaches the mock `org.freedesktop.Notifications`, click is routed back, mute |
| DL-1…3 | Download path, completion notification, no exec bit |
| SI-1…2 | Second instance forwards `Open`, then exits |
| CRASH-1…2 | Renderer kill reloads; the loop guard trips |
| OFF-1 | Offline page, then recovery through a mock NetworkMonitor |
| INJ-1 | With themes off, zero `ExecuteJavaScript` calls (counted by an instrumented hook in test builds). Workspace grep test. |
| STORE-1 | `strace` file-write audit against §11 |

### 17.3 Privacy test T-PRIV (manual-assisted, each release)
1. Fresh profile, logged in.
2. 30 minutes idle, plus one call.
3. Capture with `tcpdump` or a `--log-net-log` net-export.
4. List contacted hosts.
5. **Fail** on any non-allowlisted hostname.

### 17.4 Manual checklist (each phase that touches it; full run before each release)
Sessions: **GNOME 49+/Wayland (Fedora)**, **KDE Plasma 6/Wayland (Arch or Fedora KDE)**, **X11 (Mint 22.3 XFCE)**. Best effort: Ubuntu GNOME (Wayland and X11), Sway and Hyprland.

```
[ ] QR pair; restart; reboot; still logged in                     (F01, T1)
[ ] text send/receive; emoji render; RTL + IME input              (T2, F17, F19)
[ ] attach via portal; drag-drop 3 files; paste screenshot        (F13, F14)
[ ] download → notification → Open folder                         (F14)
[ ] voice note record + playback                                  (T4)
[ ] 1:1 voice call out + in, 2 min, headset                       (C1)
[ ] 1:1 video call, camera toggle, 2 min                          (C2)
[ ] screen share: full screen + single window                     (C3)
[ ] group call 3 parties                                          (C4)
[ ] incoming call while hidden in tray → answer                   (C1.b)
[ ] close window during call → prompt                             (C1.c)
[ ] notification while hidden → click → right chat (or focus)     (F08)
[ ] tray: badge, left-click toggle, menu, mute                    (F05, F09)
[ ] launcher badge (KDE / Ubuntu Dock)                            (F07)
[ ] deep links: whatsapp://, wa.me, api.whatsapp.com              (F11)
[ ] external link → default browser; hover bubble                 (F12)
[ ] dark mode follow + override                                   (F21)
[ ] zoom keys; fullscreen; window state restore                   (F03, F04)
[ ] global shortcut                                               (F04)
[ ] offline start → auto-recover                                  (F28)
[ ] kill renderer → reload, session kept                          (F29)
[ ] second profile: independent login, notifications, badge       (F24)
[ ] wipe profile → fresh QR                                       (F25)
[ ] settings: every page, keyboard only, Orca                     (F32, A11Y)
[ ] fractional scaling 125%/150% crisp                            (F20)
```

### 17.5 Hardware matrix

| Config | Purpose |
|---|---|
| No webcam (laptop with the camera disabled in BIOS, or no USB camera) | C2.d, voice call still works |
| Built-in webcam (UVC) | C2 |
| USB webcam plus built-in (2 cameras) | Device switching |
| IPU6/libcamera webcam (some newer Intel laptops) | Camera portal path (T8) [likely needs the PipeWire camera path] |
| Bluetooth headset (HFP/HSP, mSBC or LC3) | C5.a, profile switching |
| Wired headset plus built-in speakers and mic | Echo, device switching |
| USB audio interface plus HDMI audio (many sinks) | Device enumeration |
| Intel iGPU | Baseline |
| AMD dGPU | Mesa |
| NVIDIA proprietary on Wayland | DMA-BUF, screen share |
| Hybrid Intel+NVIDIA laptop | Known Chromium/WebKit camera and DMA-BUF pitfalls |
| Mixed-DPI dual monitor | F03, F20 |

---

## 18. Roadmap

| Phase | Scope | Exit criteria | Estimate [unverified] |
|---|---|---|---|
| **1. Spike** | §5: S-A1, S-A2, S-B, S-C, baselines, measurements | `spike/RESULTS.md` complete. Engine verdict signed off by you. D04, D05 and D06 resolved. Subresource host list captured (S0). | 1 week |
| **2. MVP** | Workspace skeleton. Engine host. F01, F02, F03, F04 (app shortcuts), F05, F06, F08, F12 (external links, hover), F13, F14, F17 (fonts), F19, F20, F25, F26, F28, F29, F30, F32 (minimal: General, Notifications, About). Multi-profile *architecture* (one profile in the UI). CI basics. | Unit and integration suites green. Manual checklist rows for these features pass on the 3 sessions. Daily driving by you for 1 week with no data loss. | 3–4 weeks |
| **3. Calls and media polish** | C1–C6 polish: permission prompts and store (§7), hidden-window deferral, call-active tray state, close-during-call, camera path decision, X11 picker if Alloy, Bluetooth and device docs | C1–C6 acceptance criteria. Hardware matrix rows done (whatever hardware is available, with gaps listed). | 2 weeks |
| **4. Desktop polish** | F07, F09, F10, F11, F15, F16, F17 picker, F18, F21, F22, F23, F24 UI, F27, full F32, global shortcut | Acceptance criteria for these features. Full manual checklist on the 3 sessions. | 3 weeks |
| **5. Packaging and release** | Flatpak (own repo, plus Flathub submission), metainfo, icons, signing, `release.yml`, `cef-bump.yml`, then AppImage, deb, rpm and AUR | Flatpak installs from our repo on clean Fedora, Ubuntu and Arch VMs and passes the checklist. Lints pass. v1.0.0 tagged. Others in v1.1. | 2 weeks |
| **6. Hardening** | Security review against §13. Subresource enforce mode. T-PRIV. Privacy switch audit. Reproducibility gate. Accessibility pass (§14). Performance tuning against §12, with the benchmark published. | No High findings open. T-PRIV clean. A11Y-1..5 pass. NFR table published with honest numbers. | 2 weeks |

After approval, at the end of each phase I will report: what passed, what failed with output, which manual-checklist items I could not run myself (for example the QR scan, calls needing your second phone, hardware we don't have), and the next steps.

---

## 19. Open questions and risks

| ID | Risk or question | Likelihood / impact | Mitigation / next step |
|---|---|---|---|
| R1 | **CEF does not support the Web Notification API**, so notifications fall back to path C with no click-to-chat | Medium / Medium | Spike N1. Qt as alternative. D10 (shim) needs your approval. |
| R2 | **Flathub rejects the app as a "web wrapper"** | Medium-high / Medium | Own signed Flatpak repository as the primary channel (§15.1) |
| R3 | WhatsApp calls **require H.264**, which official CEF builds lack | Low-medium / High | Spike T7. If needed: a custom CEF build (licensing, a big builder) or Qt with codecs. D05. |
| R4 | Web calling still rolling out: **your account may not have it yet**, which confuses the spike | Medium / Medium | Check in Chrome or Firefox first. If it is not there, the spike is blocked on calls and other tests continue. |
| R5 | WhatsApp changes its browser gating (user agent, features) | Low / High | Current engine, monthly bumps, the user-agent override as an escape hatch |
| R6 | CEF on Wayland: Views-only. Bugs in frameless and CSD, focus or activation on GNOME. | Medium / Medium | Use standard decorated Views windows. Test early in P2. Report upstream. |
| R7 | zypak and Chromium sandbox interplay in Flatpak with a CEF version bump | Low-medium / Medium | `cef-bump.yml` Flatpak smoke test |
| R8 | Ubuntu 24.04+ AppArmor user-namespace restriction breaks the sandbox in AppImage or deb | Medium / Medium | Ship an AppArmor profile (deb). Document for AppImage. |
| R9 | `cef-rs` maturity: API churn between CEF majors | Medium / Low-medium | Pin exactly. Isolate in `engine-cef`. |
| R10 | Spike needs your phone for QR scans and a second account or person for calls | Certain / Blocking | Schedule a slot with you |
| R11 | The dev machine has 7.6 GB RAM (about 5 GB in use), which makes measurements noisy and rules out building CEF from source | Certain / Low | Close other apps for benchmarks. Use prebuilt CEF. |
| R12 | Subresource host list incomplete, so enforce mode breaks media | Medium / Medium | Log-only until P6 with 2 weeks of clean logs |
| R13 | GNOME has no tray by default | Certain / Low | Detect it, disable tray options, document the extension |
| R14 | WhatsApp's linked-device inactivity logout (about 14 days) | Certain / Low | Documented. Not preventable. |
| R15 | WhatsApp ToS stance on third-party *wrappers* of the official web client | Unknown / Medium | We run only the official client with no automation, but this is unverified. Make no claims; the README states the risk. |
| Q1 | Exact group-call participant limits, and whether screen share is restricted to video calls | — | Observed in the spike |
| Q2 | Whether `wa.me/message/…` and `chat.whatsapp.com/…` can open in WhatsApp Web | — | Tested in P4 |
| Q3 | Whether CEF exposes a hook to intercept notification permission or presentation in the Chrome runtime | — | Read CEF headers and test in the spike |
| Q4 | GitHub owner and app ID | — | **Resolved:** MobsLInep, app ID `io.github.MobsLInep.WhatsApp` |

---

## 20. Decisions log

| ID | Decision | Options | Recommendation | Status |
|---|---|---|---|---|
| D00 | §0.2 defaults | — | As written | **APPROVED (2026-12-18)** |
| D01 | Engine | CEF / QtWebEngine / WebKitGTK / system browser | **CEF**, with Qt as fallback by the §5.6 rule | Proposed |
| D02 | Rust CEF integration | Raw `cef` crate / Tauri v3 with `tauri-runtime-cef` (alpha) | **Raw `cef`**: stable, full handler access, no alpha dependency | Proposed |
| D03 | Window ownership on Wayland | CEF Views / GTK or tao with embedded CEF | **CEF Views**: the only working option on Wayland today | Proposed (forced) |
| D04 | CEF runtime style | Chrome style / Alloy style | **Chrome style** if N1 and T9 pass (pickers and notifications for free). Alloy only if Chrome style has blockers. | Spike decides |
| D05 | H.264 | Official CEF (no H.264) / custom build | **Official** unless T7 proves H.264 is required | Spike decides |
| D06 | Camera path | V4L2 (`--device=all`) / PipeWire camera portal | **Portal** if T8 passes (smaller Flatpak permissions). Else V4L2. | Spike decides |
| D07 | Settings UI tech | GTK4 separate process / CEF internal page / Qt | **GTK4 separate process**: native, accessible, no main-loop clash with CEF | Proposed |
| D08 | Tray library | ksni / tray-icon / libappindicator | **ksni** (pure D-Bus) | Proposed |
| D09 | User agent | Engine default / custom | **Engine default**, with an override in Advanced | Proposed |
| D10 | Notification polyfill shim (replaces `window.Notification`) | Build it / don't | Don't build. Prefer QtWebEngine over the shim. | **REJECTED (2026-12-18).** Do not build or test it. Revisit only if T11 fails on CEF, and ask first. |
| D11 | Subresource allowlist | Enforce from MVP / log-only first | **Log-only until P6** | Proposed |
| D12 | One window per profile / tabs | Windows / tabs in one window | **One window per profile**: simpler, matches CEF Views. Tabs could come later. | Proposed |
| D13 | Geolocation | Deny / ask | **Deny** (privacy). Optional "ask" in Advanced. | Proposed |
| D14 | Release signing | minisign / cosign keyless / GPG | **cosign keyless** for artifacts, plus GPG for repositories | Proposed |
| D15 | Shell license | GPL-3.0+ / MIT OR Apache-2.0 / MPL-2.0 | **GPL-3.0-or-later** | **APPROVED (2026-12-18)** |
| D16 | Flatpak distribution | Flathub only / own repo / both | **Both**, with our own repository guaranteed | Proposed |
| D17 | App name | WhatsApp | **WhatsApp**, with the standard icon. The unofficial notice stays. | **Decided 2026-12-22** |
| D18 | WebKitGTK re-evaluation | — | Re-run the spike suite on WebKitGTK 2.56 (spring 2027). Switch only if calls pass and RAM is ≥ 30% better. | Scheduled |

---

## 21. Sources (accessed 2026-12-18)

WhatsApp calling:
- WhatsApp blog, "Introducing web calling on WhatsApp plus more new updates" (2026-07-28): https://blog.whatsapp.com/introducing-web-calling-on-whatsapp-plus-more-new-updates
- WhatsApp Help Center, "About WhatsApp Web calling": https://faq.whatsapp.com/2092488194268012
- WABetaInfo, "WhatsApp is rolling out voice and video calls on the web" (2026-02-09): https://wabetainfo.com/whatsapp-is-rolling-out-voice-and-video-calls-on-the-web/
- 9to5Google (2026-02-09): https://9to5google.com/2026/02/09/whatsapp-testing-web-app-calls/
- Android Headlines (2026-07-28): https://www.androidheadlines.com/2026/07/whatsapp-web-voice-video-calling-launch.html
- WhatsApp Web version-gating reports: https://forum.manjaro.org/t/whatsapp-does-not-start-complaining-google-chrome-version-must-be-49-my-google-chrome-version-is-85/23358 , https://bugs.launchpad.net/bugs/1859942 , https://support.mozilla.org/questions/1547990

Engines:
- WebKitGTK 2.54 highlights (2026-09-16): https://webkitgtk.org/2026/09/16/webkitgtk-2.54-highlights.html
- WebKitGTK 2.52 highlights: https://webkitgtk.org/2026/03/18/webkitgtk-2.52-highlights.html
- WebKitGTK home and news: https://webkitgtk.org/
- FOSDEM 2026, WebRTC in WebKitGTK/WPE: https://archive.fosdem.org/2026/events/attachments/KMMLGM-webrtc_support_in_webkitgtk_and_wpewebkit_with_gstreamer_current_status_and_plan/slides/266710/webrtc_su_twrfhlu.pdf
- Lupyd, "Tauri WebRTC on Linux: Why We Ship Chromium" (2026-11-20): https://blogs.lupyd.com/blog/tauri-webrtc-video-calls-linux-cef/
- memry PR #6017 (WebKitGTK media stream in wry): https://github.com/memrynote/memry/pull/6017
- Qt WebEngine Chromium versions: https://wiki.qt.io/QtWebEngine/ChromiumVersions
- Qt WebEngine features: https://doc.qt.io/qt-6.10/qtwebengine-features.html
- cef-rs: https://github.com/tauri-apps/cef-rs ; crates: https://crates.io/crates/cef , https://crates.io/crates/tauri-runtime-cef
- CEF Wayland embedding issue and PR: https://github.com/chromiumembedded/cef/issues/2804 , https://github.com/chromiumembedded/cef/pull/4233
- CEF notifications (Alloy): https://github.com/chromiumembedded/cef/issues/3150 ; CEF forum: https://www.magpcss.org/ceforum/viewtopic.php?f=6&t=10849
- CefSharp Chrome-runtime discussion: https://github.com/cefsharp/CefSharp/discussions/4123
- CEF proprietary codecs: https://chromiumembedded.github.io/cef/branches_and_building , https://github.com/livekit/gstcefsrc
- Chrome 160 early stable (2026-12-09): https://www.ghacks.net/de/2026/12/10/google-chrome-160-rollout-neuerungen/
- Electron releases: https://releases.electronjs.org/
- Chromium PipeWire camera: https://bbs.archlinux.org/viewtopic.php?id=285408

Packaging and desktop:
- Flathub requirements (web wrappers): https://docs.flathub.org/docs/for-app-authors/requirements
- Flathub quality guidelines (naming and icons): https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines/quality-guidelines
- zypak: https://github.com/refi64/zypak
- Qt WebEngine BaseApp: https://github.com/flathub/io.qt.qtwebengine.BaseApp
- Freedesktop SDK 26.08: https://phoronix.com/news/FreeDesktop-SDK-26.08
- GlobalShortcuts portal: https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html ; GNOME support: https://thisweek.gnome.org/posts/2025/02/twig-189
- Existing wrappers: ZapZap https://github.com/rafatosta/zapzap ; Whatsie https://flathub.org/apps/com.ktechpit.whatsie ; Electron wrapper https://flathub.org/apps/io.github.mimbrero.WhatsAppDesktop

Crate versions: crates.io API, queried 2026-12-18 (§9.8).
