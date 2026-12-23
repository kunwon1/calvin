"""A sampling profiler for a program with symbols, on Windows, without administrator rights.

    python sample.py REPEATS OUT.txt PROGRAM [ARGUMENTS...] [-- LINES FOR ITS INPUT...]

About a thousand times a second it stops the program, notes where its busiest
thread is, and lets it go on. Functions that the compiler merged into others are
told apart with the program's debug information. Build it with
CARGO_PROFILE_RELEASE_DEBUG=true.

Code of the system's own libraries goes under the nearest name they publish:
`_intrinsic_setjmpex` is really the copying of memory.
"""
import collections, ctypes as C, ctypes.wintypes as W, os, subprocess, sys, threading, time

k = C.WinDLL("kernel32", use_last_error=True)
d = C.WinDLL("dbghelp", use_last_error=True)
P, Q = C.c_void_p, C.c_uint64
for f, r, a in [(k.OpenThread, P, [W.DWORD, W.BOOL, W.DWORD]), (k.SuspendThread, W.DWORD, [P]), (k.ResumeThread, W.DWORD, [P]),
                (k.GetThreadContext, W.BOOL, [P, P]), (k.CreateToolhelp32Snapshot, P, [W.DWORD, W.DWORD]),
                (k.Thread32First, W.BOOL, [P, P]), (k.Thread32Next, W.BOOL, [P, P]), (k.CloseHandle, W.BOOL, [P]),
                (k.GetThreadTimes, W.BOOL, [P, P, P, P, P]),
                (d.SymInitialize, W.BOOL, [P, C.c_char_p, W.BOOL]), (d.SymCleanup, W.BOOL, [P]), (d.SymSetOptions, W.DWORD, [W.DWORD]),
                (d.SymFromAddr, W.BOOL, [P, Q, P, P]), (d.SymAddrIncludeInlineTrace, W.DWORD, [P, Q]),
                (d.SymQueryInlineTrace, W.BOOL, [P, Q, W.DWORD, Q, Q, P, P]),
                (d.SymFromInlineContext, W.BOOL, [P, Q, W.ULONG, P, P]),
                (d.SymGetLineFromInlineContext, W.BOOL, [P, Q, W.ULONG, Q, P, P])]:
    f.restype, f.argtypes = r, a


class Thread(C.Structure):
    _fields_ = [(n, W.DWORD) for n in ("size", "usage", "id", "owner", "base", "delta", "flags")]


class Symbol(C.Structure):
    _fields_ = [("SizeOfStruct", W.ULONG), ("TypeIndex", W.ULONG), ("Reserved", Q * 2), ("Index", W.ULONG), ("Size", W.ULONG),
                ("ModBase", Q), ("Flags", W.ULONG), ("Value", Q), ("Address", Q), ("Register", W.ULONG), ("Scope", W.ULONG),
                ("Tag", W.ULONG), ("NameLen", W.ULONG), ("MaxNameLen", W.ULONG), ("Name", C.c_char * 2000)]


class Place(C.Structure):
    _fields_ = [("SizeOfStruct", W.DWORD), ("Key", P), ("LineNumber", W.DWORD), ("FileName", C.c_char_p), ("Address", Q)]


def threads(pid):
    snap = k.CreateToolhelp32Snapshot(4, 0)
    t = Thread(size=C.sizeof(Thread))
    more = k.Thread32First(snap, C.byref(t))
    while more:
        if t.owner == pid:
            yield k.OpenThread(0x0002 | 0x0008 | 0x0040, False, t.id)
        more = k.Thread32Next(snap, C.byref(t))
    k.CloseHandle(snap)


def used(h):
    t = [C.c_uint64() for _ in range(4)]
    k.GetThreadTimes(h, *map(C.byref, t))
    return t[2].value + t[3].value


raw = C.create_string_buffer(1232 + 16)
base = (C.addressof(raw) + 15) & ~15


def where(h):
    if k.SuspendThread(h) == 0xFFFFFFFF:
        return None
    C.c_uint32.from_address(base + 48).value = 0x100001
    ok = k.GetThreadContext(h, base)
    at = C.c_uint64.from_address(base + 248).value
    k.ResumeThread(h)
    return at if ok else None


def name_of(call, *a):
    s = Symbol(SizeOfStruct=88, MaxNameLen=2000)
    return s.Name.decode() if call(*a, C.byref(C.c_uint64()), C.byref(s)) else "?"


def chain(proc, at):
    """The merged functions at an address, innermost first, with their lines."""
    n = d.SymAddrIncludeInlineTrace(proc, at)
    ctx, idx = W.DWORD(), W.DWORD()
    if n and not d.SymQueryInlineTrace(proc, at, 0, at, at, C.byref(ctx), C.byref(idx)):
        n = 0
    out = []
    for i in range(n + 1):
        c = ctx.value + i if n else 0
        name = name_of(d.SymFromInlineContext, proc, at, c) if n else name_of(d.SymFromAddr, proc, at)
        l, off = Place(SizeOfStruct=C.sizeof(Place)), W.DWORD()
        found = d.SymGetLineFromInlineContext(proc, at, c, 0, C.byref(off), C.byref(l))
        file = l.FileName.decode(errors="replace").replace("\\", "/").split("/")[-1] if found else ""
        out.append((name, f"{file}:{l.LineNumber}" if found else ""))
    return tuple(out)


def main():
    repeats, result, *command = sys.argv[1:]
    # Windows does not find a program by a relative path with forward slashes.
    command[0] = os.path.abspath(command[0])
    given = None
    if "--" in command:
        cut = command.index("--")
        command, given = command[:cut], command[cut + 1:]
    C.WinDLL("winmm").timeBeginPeriod(1)
    counts = collections.Counter()
    d.SymSetOptions(0x2 | 0x10 | 0x4)
    for _ in range(int(repeats)):
        p = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        for line in given or []:
            p.stdin.write(line + "\n")
        p.stdin.flush()
        said = []
        def read():
            for line in p.stdout:
                said.append(line.strip())
                if given and line.startswith("bestmove"):
                    p.stdin.write("quit\n"); p.stdin.flush()
        reader = threading.Thread(target=read); reader.start()
        proc = int(p._handle)
        time.sleep(0.1)
        hs = list(threads(p.pid))
        before = [used(h) for h in hs]; time.sleep(0.05)
        busy = max(zip((used(h) - b for h, b in zip(hs, before)), hs))[1]
        d.SymInitialize(proc, None, True)
        seen = collections.Counter()
        end = None
        while p.poll() is None:
            at = where(busy)
            if at:
                seen[at] += 1
            time.sleep(0.0007)
        for at, n in seen.items():
            counts[chain(proc, at)] += n
        d.SymCleanup(proc)
        reader.join()
    total = sum(counts.values())
    own, within, lines = (collections.Counter() for _ in range(3))
    for c, n in counts.items():
        first = next((x for x in c if "calvin" in x[0] or "kira" in x[0]), c[-1])
        own[first[0]] += n
        lines[(first[0], first[1])] += n
        for name in {x[0] for x in c}:
            within[name] += n
    with open(result, "w", encoding="utf-8") as f:
        print("command:", " ".join([command[0].replace("\\", "/").split("/")[-1], *command[1:], *(given or [])]), file=f)
        print("last line:", said[-1] if not given else [s for s in said if s.startswith("info")][-1][:90], file=f)
        print(f"{total} samples in {repeats} runs", file=f)
        for title, table in [("Own time, by function (library code counts for the function of ours it is part of)", own),
                             ("Time in a function and all that was merged into it", within), ("Own time, by line", lines)]:
            print(f"\n{title}", file=f)
            for key, n in table.most_common(45):
                print(f"{100 * n / total:6.1f}%  {key if isinstance(key, str) else key[1] + '  ' + key[0]}"[:190], file=f)


main()
