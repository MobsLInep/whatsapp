#!/usr/bin/env python3
"""Sum PSS (MB) and CPU (% of one core) over a set of processes.

Select processes by --pid (that pid and all descendants) or --match (regex on
the full command line). Samples every --interval seconds, --samples times.
Prints one CSV row per sample: t,n_procs,pss_mb,cpu_pct.  Read-only /proc access.
"""
import argparse, os, re, time

def all_pids():
    return [int(p) for p in os.listdir("/proc") if p.isdigit()]

def ppid(pid):
    try:
        with open(f"/proc/{pid}/stat") as f:
            return int(f.read().rsplit(")", 1)[1].split()[1])
    except OSError:
        return -1

def tree(root):
    kids = {}
    for p in all_pids():
        kids.setdefault(ppid(p), []).append(p)
    out, stack = [], [root]
    while stack:
        p = stack.pop(); out.append(p); stack += kids.get(p, [])
    return out

def matching(rx):
    me = os.getpid(); r = re.compile(rx); out = []
    for p in all_pids():
        if p == me: continue
        try:
            with open(f"/proc/{p}/cmdline", "rb") as f:
                cmd = f.read().replace(b"\0", b" ").decode(errors="replace")
        except OSError:
            continue
        if r.search(cmd): out.append(p)
    return out

def pss_kb(pid):
    try:
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                if line.startswith("Pss:"): return int(line.split()[1])
    except OSError:
        pass
    return 0

def cpu_ticks(pid):
    try:
        with open(f"/proc/{pid}/stat") as f:
            v = f.read().rsplit(")", 1)[1].split()
            return int(v[11]) + int(v[12])
    except OSError:
        return 0

def main():
    ap = argparse.ArgumentParser()
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument("--pid", type=int); g.add_argument("--match")
    ap.add_argument("--interval", type=float, default=5); ap.add_argument("--samples", type=int, default=5)
    a = ap.parse_args()
    hz = os.sysconf("SC_CLK_TCK"); sel = (lambda: tree(a.pid)) if a.pid else (lambda: matching(a.match))
    print("t,n_procs,pss_mb,cpu_pct")
    prev = {p: cpu_ticks(p) for p in sel()}; t_prev = time.monotonic(); t0 = t_prev
    for _ in range(a.samples):
        time.sleep(a.interval)
        pids = sel(); now = time.monotonic()
        cur = {p: cpu_ticks(p) for p in pids}
        d = sum(max(0, cur[p] - prev.get(p, cur[p])) for p in pids)
        cpu = 100.0 * d / hz / (now - t_prev)
        pss = sum(pss_kb(p) for p in pids) / 1024
        print(f"{now - t0:.0f},{len(pids)},{pss:.0f},{cpu:.1f}", flush=True)
        prev, t_prev = cur, now

if __name__ == "__main__":
    main()
