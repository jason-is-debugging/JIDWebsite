#!/usr/bin/env python3
"""并发上传压测 v2 —— 用 curl 子进程做客户端，避开 Python 把整个文件读进内存
导致客户端内存与被测进程混淆的问题。

本脚本只观测**后端进程**的 VmHWM / VmRSS / CPU，不看客户端。
"""
import os, sys, threading, time, subprocess, glob

BASE = os.environ.get("BASE", "http://127.0.0.1:8787")
ORIGIN = os.environ.get("ORIGIN", BASE)
JAR = os.environ.get("JAR", "/tmp/jidtest/cookies.txt")
FILE = os.environ.get("FILE", "/tmp/jidtest/test5m.png")

PID = subprocess.check_output(["pgrep", "-f", "jid-backend-release"]).decode().split()[0]


def stat(k):
    for line in open(f"/proc/{PID}/status"):
        if line.startswith(k):
            return int(line.split()[1])
    return -1


def cpu_ticks():
    f = open(f"/proc/{PID}/stat").read().split()
    return int(f[13]) + int(f[14])


def one_upload():
    """用 curl 做客户端。curl 用 -F 传文件，走 multipart 流，客户端内存占用极低。"""
    r = subprocess.run(
        ["curl", "-s", "-b", JAR, "-X", "POST", BASE + "/api/admin/site-assets",
         "-H", f"Origin: {ORIGIN}", "-F", f"file=@{FILE};type=image/png",
         "-o", "/dev/null", "-w", "%{http_code}"],
        capture_output=True, text=True, timeout=120)
    return r.stdout.strip()


def run(conc, rounds=1):
    codes = []
    lock = threading.Lock()

    def worker():
        c = one_upload()
        with lock:
            codes.append(c)

    for rnd in range(rounds):
        hwm0, rss0 = stat("VmHWM:"), stat("VmRSS:")
        c0 = cpu_ticks()
        t0 = time.time()
        ts = [threading.Thread(target=worker) for i in range(conc)]
        for t in ts:
            t.start()
        for t in ts:
            t.join()
        dt = time.time() - t0
        c1 = cpu_ticks()
        hwm1, rss1 = stat("VmHWM:"), stat("VmRSS:")
        ok = sum(1 for x in codes if x == "200")
        print(f"  并发 {conc:>3} 轮{rnd+1}: 成功 {ok}/{len(codes)}  "
              f"{dt:.2f}s  CPU {((c1-c0)*10)/dt:.0f}%核  "
              f"VmHWM {hwm0}->{hwm1}kB (+{hwm1-hwm0})  RSS {rss0}->{rss1}kB")
        codes.clear()


if __name__ == "__main__":
    conc = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    print(f"文件大小 {os.path.getsize(FILE)} bytes")
    run(conc, rounds)
    print(f"最终 VmHWM = {stat('VmHWM:')} kB / RSS = {stat('VmRSS:')} kB")
