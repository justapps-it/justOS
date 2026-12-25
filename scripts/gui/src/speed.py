# How long the things programs do all the time take in Wine on justOS
# (scripts/gui/python.steps).
import collections, os, re, socket, subprocess, sys, tempfile, threading, time


def trace(name):
    """Of a log with WINEDEBUG=+timestamp,+server: the server's calls, and the
    longest silences with what came before them."""
    calls, gaps, last = collections.Counter(), [], {}
    for line in open(name, encoding="latin-1"):
        m = re.match(r"\s*(\d+\.\d+):([0-9a-f]+)[: ](.*)", line)
        if not m:
            continue
        when, thread, what = float(m[1]), m[2], m[3].strip()
        call = re.match(r"([a-z_]+)\(", what)
        if call:
            calls[call[1]] += 1
        if thread in last:
            gaps.append((when - last[thread][0], last[thread][1], what))
        last[thread] = (when, what)
    print("speed: calls", ", ".join("%s %d" % c for c in calls.most_common(25)))
    for gap, before, after in sorted(gaps, reverse=True)[:40]:
        print("speed: %.3f s from %s TO %s" % (gap, before[:110], after[:70]))
    print("speed: read")


if len(sys.argv) > 1:
    trace(sys.argv[1])
    sys.exit()


def timed(name, count, f):
    t = time.perf_counter()
    for i in range(count):
        f(i)
    t = time.perf_counter() - t
    print("speed: %-28s %9.1f us each, %6.2f s in all" % (name, t / count * 1e6, t), flush=True)


lib = os.path.dirname(os.__file__)
there = os.path.join(lib, "os.py")
data = open(there, "rb").read()
d = tempfile.mkdtemp()


def read(i):
    with open(there, "rb") as f:
        f.read()


def write(i):
    with open(os.path.join(d, "f%d" % i), "wb") as f:
        f.write(data)


def tcp(i):
    c = socket.create_connection(("127.0.0.1", port))
    c.sendall(b"x" * 100)
    c.recv(100)
    c.close()


def serve():
    while True:
        s = server.accept()[0]
        s.sendall(s.recv(100))
        s.close()


timed("stat", 2000, lambda i: os.stat(there))
timed("stat of nothing", 2000, lambda i: os.path.exists(os.path.join(lib, "none%d" % i)))
timed("listdir of the library", 50, lambda i: os.listdir(lib))
timed("open, read, close", 1000, read)
timed("write a new file", 300, write)
timed("remove", 300, lambda i: os.unlink(os.path.join(d, "f%d" % i)))
timed("compile os.py", 3, lambda i: compile(data, "x", "exec"))
timed("arithmetic", 3, lambda i: sum(x * x for x in range(1000000)))
timed("an event of a thread", 300, lambda i: threading.Thread(target=int).start())
timed("sleep(0)", 2000, lambda i: time.sleep(0))
timed("sleep of 1 ms", 200, lambda i: time.sleep(0.001))
server = socket.socket()
server.bind(("127.0.0.1", 0))
server.listen()
port = server.getsockname()[1]
threading.Thread(target=serve, daemon=True).start()
timed("a connection to itself", 100, tcp)
timed("python -S -c pass", 3, lambda i: subprocess.run([sys.executable, "-S", "-c", "pass"]))
timed("python -c pass", 3, lambda i: subprocess.run([sys.executable, "-c", "pass"]))
timed("import idlelib.run", 3, lambda i: subprocess.run([sys.executable, "-c", "import idlelib.run"]))
print("speed: done")
