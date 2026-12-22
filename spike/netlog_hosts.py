#!/usr/bin/env python3
"""Reduce a Chromium net-log (captured with --net-log-capture-mode=Default) to a
sorted host list with request counts, then (with --delete) shred the raw file.
Only scheme+host is kept; paths, queries, headers, and cookies are discarded."""
import json, re, sys, os, collections

def main():
    path = sys.argv[1]; delete = "--delete" in sys.argv
    hosts = collections.Counter()
    url_rx = re.compile(r'^(https?|wss?)://([^/:?#]+)')
    with open(path, errors="replace") as f:
        try:
            data = json.load(f)
            events = data.get("events", [])
        except json.JSONDecodeError:  # truncated log (process killed): salvage line by line
            f.seek(0); events = []
            for line in f:
                line = line.strip().rstrip(",")
                if line.startswith("{"):
                    try: events.append(json.loads(line))
                    except json.JSONDecodeError: pass
    for e in events:
        p = e.get("params") or {}
        for k in ("url", "original_url", "host", "location"):
            v = p.get(k)
            if isinstance(v, str):
                m = url_rx.match(v)
                if m: hosts[f"{m.group(1)}://{m.group(2)}"] += 1
                elif k == "host" and re.match(r"^[a-z0-9.-]+(:\d+)?$", v): hosts[f"host:{v}"] += 1
    for h, n in sorted(hosts.items()):
        print(f"{n:6d}  {h}")
    if delete:
        os.remove(path); print(f"# raw net-log deleted: {os.path.basename(path)}", file=sys.stderr)

if __name__ == "__main__":
    main()
