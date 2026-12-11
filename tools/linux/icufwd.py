#!/usr/bin/env python3
"""ICU for Wine as Windows 10 and later have it: icuuc.dll, icuin.dll, icu.dll.

Windows has ICU (the Unicode library) in system32 since Windows 10 1703,
with names without a version (u_strlen); Qt 6 (KeePassXC, Audacity 4 and
most programs built on it) imports it from there, and Wine 10.0 has none:
those programs stop before their first window ("icuuc.dll ... not found").
ICU's own build for Windows names its functions with its version
(icuuc77.dll: u_strlen_77), so the DLLs made here only forward each name
to that one: Windows's names, ICU's code.

Wine takes a DLL from its own folder only when it carries its mark ("Wine
builtin DLL" after the DOS header); so do ICU's DLLs here (in their DOS
stub, which Windows does not run), and Wine copies them into each C: drive
with its own.

Usage:
  icufwd.py mark <dll>...                        give each DLL Wine's mark
  icufwd.py forward <out.dll> <dll> <version>...  a DLL whose exports are
      the C functions of each <dll> (ICU's, as icuuc77.dll), named without
      their _<version> suffix, forwarded to them
"""
import os
import struct
import sys

SIGNATURE = b"Wine builtin DLL\0"


def mark(path):
    with open(path, "r+b") as f:
        d = f.read(0x40)
        lfanew = struct.unpack_from("<I", d, 0x3C)[0]
        if d[:2] != b"MZ" or lfanew < 0x40 + 32:
            sys.exit(f"icufwd: {path}: no room for Wine's mark")
        f.seek(0x40)
        f.write(SIGNATURE)


def exports(path):
    """The names a PE file exports."""
    d = open(path, "rb").read()
    o = struct.unpack_from("<I", d, 0x3C)[0]
    nsec, optsz = struct.unpack_from("<H", d, o + 6)[0], struct.unpack_from("<H", d, o + 20)[0]
    opt = o + 24
    dd = opt + (112 if struct.unpack_from("<H", d, opt)[0] == 0x20B else 96)
    secs = []
    for i in range(nsec):
        s = opt + optsz + 40 * i
        vsize, va, rawsize, raw = struct.unpack_from("<IIII", d, s + 8)
        secs.append((va, max(vsize, rawsize), raw))

    def off(rva):
        for va, size, raw in secs:
            if va <= rva < va + size:
                return rva - va + raw
        sys.exit(f"icufwd: {path}: RVA {rva:#x} outside the sections")

    rva = struct.unpack_from("<I", d, dd)[0]
    if not rva:
        return []
    e = off(rva)
    nnames, naddr = struct.unpack_from("<I", d, e + 24)[0], struct.unpack_from("<I", d, e + 32)[0]
    names = []
    for i in range(nnames):
        p = off(struct.unpack_from("<I", d, off(naddr) + 4 * i)[0])
        names.append(d[p : d.index(b"\0", p)].decode())
    return names


def forward(out, targets):
    """Writes <out>, a DLL of forwarders only: name -> (dll, name in dll)."""
    fwd = {}
    for dll, version in targets:
        module = os.path.splitext(os.path.basename(dll))[0]
        suffix = "_" + version
        for name in exports(dll):
            # C functions only: C++ names are mangled ("?...") and Windows's
            # ICU has none of them.
            if name.startswith("?") or not name.endswith(suffix):
                continue
            fwd.setdefault(name[: -len(suffix)], (module, name))
    names = sorted(fwd, key=lambda n: n.encode())
    dllname = os.path.basename(out).encode() + b"\0"

    # The export section: directory, tables, strings.
    SECT = 0x1000
    n = len(names)
    edir = 40
    funcs = edir
    nameptrs = funcs + 4 * n
    ords = nameptrs + 4 * n
    strings = ords + 2 * n
    blob = bytearray()
    name_rva, fwd_rva = [], []
    pos = strings
    nm = dllname
    blob += nm
    dll_rva = SECT + pos
    pos += len(nm)
    for name in names:
        b = name.encode() + b"\0"
        name_rva.append(SECT + pos)
        blob += b
        pos += len(b)
    for name in names:
        module, target = fwd[name]
        b = f"{module}.{target}".encode() + b"\0"
        fwd_rva.append(SECT + pos)
        blob += b
        pos += len(b)
    sect = bytearray(strings)
    struct.pack_into("<IIHHIIIIIII", sect, 0, 0, 0, 0, 0, dll_rva, 1, n, n, SECT + funcs, SECT + nameptrs, SECT + ords)
    for i in range(n):
        struct.pack_into("<I", sect, funcs + 4 * i, fwd_rva[i])
        struct.pack_into("<I", sect, nameptrs + 4 * i, name_rva[i])
        struct.pack_into("<H", sect, ords + 2 * i, i)
    sect += blob
    size = len(sect)
    raw_size = (size + 0x1FF) & ~0x1FF
    sect += bytes(raw_size - size)

    # Headers: DOS (with Wine's mark), PE, PE32+ optional header, one section.
    lfanew = 0x40 + 32
    hdr = bytearray(0x200)
    hdr[0:2] = b"MZ"
    struct.pack_into("<I", hdr, 0x3C, lfanew)
    hdr[0x40 : 0x40 + len(SIGNATURE)] = SIGNATURE
    p = lfanew
    hdr[p : p + 4] = b"PE\0\0"
    # x86-64, one section, a DLL (executable image, large addresses).
    struct.pack_into("<HHIIIHH", hdr, p + 4, 0x8664, 1, 0, 0, 0, 240, 0x2022)
    o = p + 24
    image_size = SECT + ((size + 0xFFF) & ~0xFFF)
    struct.pack_into("<HBBIIIIIQIIHHHHHHIIIIHHQQQQII", hdr, o,
                     0x20B, 14, 0, 0, raw_size, 0, 0, 0,  # magic, linker, sizes, entry (none), base of code
                     0x180000000, SECT, 0x200,  # image base, alignments
                     6, 0, 0, 0, 6, 0, 0,  # OS, image and subsystem versions, Win32 version
                     image_size, 0x200, 0,  # image size, headers' size, checksum
                     3, 0x0160,  # console; dynamic base, high entropy VA, NX
                     0x100000, 0x1000, 0x100000, 0x1000, 0, 16)
    struct.pack_into("<II", hdr, o + 112, SECT, size)  # export directory
    s = o + 240
    struct.pack_into("<8sIIIIIIHHI", hdr, s, b".edata", size, SECT, raw_size, 0x200, 0, 0, 0, 0, 0x40000040)
    with open(out, "wb") as f:
        f.write(hdr + sect)
    return n


def main():
    if len(sys.argv) >= 3 and sys.argv[1] == "mark":
        for path in sys.argv[2:]:
            mark(path)
    elif len(sys.argv) >= 5 and sys.argv[1] == "forward" and len(sys.argv) % 2 == 1:
        args = sys.argv[3:]
        n = forward(sys.argv[2], list(zip(args[0::2], args[1::2])))
        print(f"icufwd: {os.path.basename(sys.argv[2])}: {n} functions")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
