#!/usr/bin/env python3
"""Phase-1 spike S-B: QtWebEngine host for WhatsApp Web.

Rules (spike/README.md): no JavaScript is run in or injected into any page.
Logs only permission requests, title changes (reduced to unread count),
notification events (lengths only), load errors, renderer crashes,
navigation/popup hosts, downloads (extension/size only).

Usage: .venv/bin/python -I spike_qt.py --profile-dir=/abs/path [--ua=chrome] [--url=...]
"""
import argparse
import os
import sys
import time

from PyQt6.QtCore import QUrl, QStandardPaths, Qt, QVariant, pyqtSlot, QObject
from PyQt6.QtDBus import QDBusConnection, QDBusInterface, QDBusMessage, QDBusArgument
from PyQt6.QtWidgets import QApplication, QMainWindow, QInputDialog
from PyQt6.QtWebEngineCore import (
    QWebEngineProfile, QWebEnginePage, QWebEnginePermission, QWebEngineDownloadRequest,
    qWebEngineChromiumVersion, qWebEngineVersion, qWebEngineChromiumSecurityPatchVersion,
)
from PyQt6.QtWebEngineWidgets import QWebEngineView

T0 = time.monotonic()
WA = "https://web.whatsapp.com"


def log(ev: str, detail: str = "") -> None:
    print(f"[{(time.monotonic() - T0) * 1000:>8.0f}ms] {ev} {detail}", flush=True)


def host_only(url: QUrl | str) -> str:
    u = QUrl(url) if isinstance(url, str) else url
    if not u.scheme():
        return u.toString()[:16] + "…"
    return f"{u.scheme()}://{u.host()}"


def redact_title(t: str) -> str:
    t = t.strip()
    if t.startswith("CAPS:"):
        return t  # our own fixture page only
    if t == "WhatsApp":
        return "unread=0"
    if t.startswith("(") and ")" in t:
        n, tail = t[1:].split(")", 1)
        if tail.strip() == "WhatsApp" and n.isdigit():
            return f"unread={n}"
    return f"<other title, len={len(t)}>"


class Notifier(QObject):
    """Shows QWebEngineNotification via org.freedesktop.Notifications and routes
    the click back with QWebEngineNotification.click() (the page's own handler)."""

    def __init__(self, window: QMainWindow):
        super().__init__()
        self.window = window
        self.bus = QDBusConnection.sessionBus()
        self.iface = QDBusInterface("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                                    "org.freedesktop.Notifications", self.bus)
        self.live = {}  # dbus id -> QWebEngineNotification
        self.bus.connect("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                         "org.freedesktop.Notifications", "ActionInvoked", self.on_action)
        self.bus.connect("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                         "org.freedesktop.Notifications", "NotificationClosed", self.on_closed)

    def present(self, n) -> None:
        log("NOTIFICATION_FROM_PAGE", f"origin={host_only(n.origin())} title_len={len(n.title())} body_len={len(n.message())} tag_set={bool(n.tag())}")
        n.show()  # tells the page it was shown
        actions = ["default", "Open"]
        msg = self.iface.call("Notify", "spike-qt", _u32(0), "", n.title(), n.message(),
                              actions, {}, -1)
        if msg.type() == QDBusMessage.MessageType.ReplyMessage and msg.arguments():
            nid = int(msg.arguments()[0])
            self.live[nid] = n
            n.closed.connect(lambda nid=nid: self.live.pop(nid, None))
            log("NOTIFY_SENT", f"dbus_id={nid}")
        else:
            log("NOTIFY_FAILED", msg.errorName())

    @pyqtSlot(int, str)
    def on_action(self, nid: int, key: str) -> None:
        n = self.live.get(nid)
        log("NOTIFY_ACTION", f"dbus_id={nid} key={key} known={n is not None}")
        if n is not None:
            self.window.show()
            self.window.raise_()
            self.window.activateWindow()
            n.click()  # page's onclick -> WhatsApp opens the chat itself
            log("NOTIFY_CLICK_DELIVERED", f"dbus_id={nid}")

    @pyqtSlot(int, int)
    def on_closed(self, nid: int, reason: int) -> None:
        if nid in self.live:
            log("NOTIFY_CLOSED", f"dbus_id={nid} reason={reason}")


def _u32(v: int):
    from PyQt6.QtDBus import QDBusVariant  # noqa: F401
    from PyQt6.QtCore import QMetaType
    var = QVariant(v)
    var.convert(QMetaType(QMetaType.Type.UInt.value))
    return var


class PopupSink(QWebEnginePage):
    """Throwaway page for window.open: logs the target host and refuses it."""

    def acceptNavigationRequest(self, url, nav_type, is_main):
        log("POPUP_BLOCKED", f"url={host_only(url)} (would open in default browser)")
        self.deleteLater()
        return False


class Page(QWebEnginePage):
    def __init__(self, profile, parent):
        super().__init__(profile, parent)
        self.sinks = []

    def acceptNavigationRequest(self, url, nav_type, is_main):
        allowed = (not is_main) or host_only(url) == WA or url.scheme() in ("data", "blob", "about", "file")
        log("NAV", f"main={is_main} url={host_only(url)} type={nav_type.name} {'allow' if allowed else 'BLOCK'}")
        return allowed

    def createWindow(self, _type):
        s = PopupSink(self.profile(), self)
        self.sinks.append(s)
        return s


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--profile-dir", required=True)
    ap.add_argument("--url", default=WA + "/")
    ap.add_argument("--ua", choices=["default", "chrome"], default="default")
    args, rest = ap.parse_known_args()
    assert os.path.isabs(args.profile_dir)
    os.makedirs(args.profile_dir, exist_ok=True)

    app = QApplication([sys.argv[0], *rest])
    log("START", f"pid={os.getpid()} qtwebengine={qWebEngineVersion()} chromium={qWebEngineChromiumVersion()} security={qWebEngineChromiumSecurityPatchVersion()}")

    profile = QWebEngineProfile("spike", app)
    profile.setPersistentStoragePath(os.path.join(args.profile_dir, "storage"))
    profile.setCachePath(os.path.join(args.profile_dir, "cache"))
    profile.setPersistentCookiesPolicy(QWebEngineProfile.PersistentCookiesPolicy.ForcePersistentCookies)
    profile.setPersistentPermissionsPolicy(QWebEngineProfile.PersistentPermissionsPolicy.StoreOnDisk)
    ua_default = profile.httpUserAgent()
    if args.ua == "chrome":
        major = qWebEngineChromiumVersion().split(".")[0]
        profile.setHttpUserAgent(f"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36")
    log("USER_AGENT", f"mode={args.ua} ua={profile.httpUserAgent()!r} (default was {ua_default!r})")

    dl_dir = os.environ.get("SPIKE_DOWNLOAD_DIR", "/tmp/spike-qt-downloads")
    os.makedirs(dl_dir, exist_ok=True)

    win = QMainWindow()
    view = QWebEngineView(win)
    page = Page(profile, view)
    view.setPage(page)
    win.setCentralWidget(view)
    win.resize(1200, 800)
    win.setWindowTitle("spike-qt")

    notifier = Notifier(win)
    profile.setNotificationPresenter(notifier.present)

    def on_title(t):
        r = redact_title(t)
        log("TITLE", r)
        win.setWindowTitle(f"spike-qt ({r})")

    page.titleChanged.connect(on_title)

    def on_perm(p: QWebEnginePermission):
        ok = host_only(p.origin()) == WA
        log("PERM", f"origin={host_only(p.origin())} type={p.permissionType().name} decision={'grant' if ok else 'deny'}")
        p.grant() if ok else p.deny()

    page.permissionRequested.connect(on_perm)

    def on_desktop_media(req):
        screens, windows = req.screensModel(), req.windowsModel()
        items = [f"screen {i}" for i in range(screens.rowCount())] + \
                [f"window {i}: {windows.data(windows.index(i, 0))}" for i in range(windows.rowCount())]
        log("DESKTOP_MEDIA_REQUEST", f"screens={screens.rowCount()} windows={windows.rowCount()}")
        choice, ok = QInputDialog.getItem(win, "Share", "Choose what to share", items, 0, False)
        if not ok:
            log("DESKTOP_MEDIA", "cancelled")
            return  # request destroyed => cancel
        idx = items.index(choice)
        if idx < screens.rowCount():
            req.selectScreen(screens.index(idx, 0))
        else:
            req.selectWindow(windows.index(idx - screens.rowCount(), 0))
        log("DESKTOP_MEDIA", f"selected={'screen' if idx < screens.rowCount() else 'window'}")

    page.desktopMediaRequested.connect(on_desktop_media)

    def on_loading(info):
        st = info.status().name
        if st in ("LoadFailedStatus",):
            log("LOAD_ERROR", f"url={host_only(info.url())} code={info.errorCode()} domain={info.errorDomain().name}")
        elif st == "LoadSucceededStatus":
            log("LOAD_END", f"url={host_only(info.url())}")

    page.loadingChanged.connect(on_loading)

    def on_crash(status, code):
        log("RENDERER_GONE", f"status={status.name} code={code} -> reload")
        page.triggerAction(QWebEnginePage.WebAction.Reload)

    page.renderProcessTerminated.connect(on_crash)
    page.recentlyAudibleChanged.connect(lambda a: log("AUDIBLE", str(a)))

    def on_download(d: QWebEngineDownloadRequest):
        name = d.downloadFileName()
        ext = name.rsplit(".", 1)[-1] if "." in name else ""
        d.setDownloadDirectory(dl_dir)
        d.accept()
        log("DOWNLOAD_START", f"ext={ext}")
        d.isFinishedChanged.connect(lambda: log("DOWNLOAD_DONE", f"bytes={d.receivedBytes()} state={d.state().name}"))

    profile.downloadRequested.connect(on_download)

    view.load(QUrl(args.url))
    win.show()
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
