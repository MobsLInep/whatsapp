#!/usr/bin/env python3
"""Spike notification observer (engine-agnostic, outside the page).

Pipes `dbus-monitor` on the session bus and prints one redacted line per
org.freedesktop.Notifications event:
  NOTIFY app=<app_name> summary_len=N body_len=M actions=[...] has_image=bool
  CLOSED id=.. reason=..   ACTION id=.. key=..   ACTIVATION_TOKEN id=..
Summary and body TEXT are never printed or stored (spike/README.md).

Usage: python3 -I spike/notif-observer.py | tee spike/logs/<run>-notif.log
"""
import re
import subprocess
import sys
import time

RULES = [
    "type='method_call',interface='org.freedesktop.Notifications',member='Notify'",
    "type='method_return'",  # to catch the returned notification id
    "type='signal',interface='org.freedesktop.Notifications'",
]

T0 = time.monotonic()


def out(msg: str) -> None:
    print(f"[{(time.monotonic() - T0) * 1000:>9.0f}ms] {msg}", flush=True)


def main() -> None:
    p = subprocess.Popen(["dbus-monitor", "--session", *RULES], stdout=subprocess.PIPE, text=True, errors="replace")
    block: list[str] = []
    for line in p.stdout:  # type: ignore[union-attr]
        if re.match(r"^(method call|method return|signal|error) ", line):
            handle(block)
            block = [line]
        else:
            block.append(line)
    handle(block)


def strings_in(block: list[str]) -> list[str]:
    """Return top-level 'string "..."' args (may span lines)."""
    text = "".join(block[1:])
    return re.findall(r'^\s*string "(.*?)"\s*$', text, flags=re.S | re.M)


def handle(block: list[str]) -> None:
    if not block:
        return
    head = block[0]
    if "member=Notify" in head:
        text = "".join(block[1:])
        # first 4 strings: app_name, icon, summary, body  (uint32 replaces_id sits between app and icon)
        parts = re.findall(r'string "((?:[^"\\]|\\.)*)"', text, flags=re.S)
        app, icon, summary, body = (parts + ["", "", "", ""])[:4]
        actions = re.search(r"array \[(.*?)\]", text, flags=re.S)
        action_keys = []
        if actions:
            vals = re.findall(r'string "((?:[^"\\]|\\.)*)"', actions.group(1))
            action_keys = vals[0::2]  # keys only, labels dropped
        has_image = "image-data" in text or "image_data" in text or bool(icon)
        out(f"NOTIFY app={app!r} summary_len={len(summary)} body_len={len(body)} actions={action_keys} has_image={has_image}")
    elif "member=NotificationClosed" in head:
        nums = re.findall(r"uint32 (\d+)", "".join(block))
        out(f"CLOSED id={nums[0] if nums else '?'} reason={nums[1] if len(nums) > 1 else '?'}")
    elif "member=ActionInvoked" in head:
        nums = re.findall(r"uint32 (\d+)", "".join(block))
        keys = strings_in(block)
        out(f"ACTION id={nums[0] if nums else '?'} key={keys[0] if keys else '?'}")
    elif "member=ActivationToken" in head:
        nums = re.findall(r"uint32 (\d+)", "".join(block))
        out(f"ACTIVATION_TOKEN id={nums[0] if nums else '?'}")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(0)
