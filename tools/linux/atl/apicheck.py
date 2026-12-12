#!/usr/bin/env python3
"""Which of Android's methods, fields and classes an app uses that ATL lacks.

Usage: apicheck.py <ATL tree> <app.apk>...

Reads the dex files of ATL's Java side (api-impl.jar and ART's boot jars,
under <tree>/usr/lib/java/dex) and of each app, and resolves every method
and field the app refers to through the class hierarchy, as ART would when
the code first runs. What does not resolve to a class of either is printed:
these are the NoSuchMethodError / NoClassDefFoundError an app may meet,
the list from which api-stubs.java grows. Only classes of the platform's
packages (android., java., javax., dalvik., org.json, org.xml, org.w3c,
org.apache.http) count as missing: an app's optional dependencies are not
ATL's business.
"""
import glob
import struct
import sys
import zipfile

PLATFORM = ("Landroid/", "Ljava/", "Ljavax/", "Ldalvik/", "Lorg/json/", "Lorg/xml/", "Lorg/w3c/", "Lorg/apache/http/")


def uleb(data, pos):
    value = shift = 0
    while True:
        b = data[pos]
        pos += 1
        value |= (b & 0x7F) << shift
        if b < 0x80:
            return value, pos
        shift += 7


class Dex:
    """The parts of a dex file this needs: its references and its classes."""

    def __init__(self, data):
        self.d = data
        u32 = lambda off: struct.unpack_from("<I", data, off)[0]
        (n_str, o_str, n_type, o_type, n_proto, o_proto, n_field, o_field, n_meth, o_meth, n_cls,
         o_cls) = struct.unpack_from("<12I", data, 0x38)
        self.strings = []
        for i in range(n_str):
            off = u32(o_str + 4 * i)
            _, off = uleb(data, off)
            end = data.index(0, off)
            self.strings.append(data[off:end].decode("utf-8", "replace"))
        self.types = [self.strings[u32(o_type + 4 * i)] for i in range(n_type)]
        self.protos = []
        for i in range(n_proto):
            _, ret, params = struct.unpack_from("<3I", data, o_proto + 12 * i)
            args = ""
            if params:
                size = u32(params)
                args = "".join(self.types[struct.unpack_from("<H", data, params + 4 + 2 * k)[0]] for k in range(size))
            self.protos.append(f"({args}){self.types[ret]}")
        self.fields = []
        for i in range(n_field):
            cls, typ, name = struct.unpack_from("<HHI", data, o_field + 8 * i)
            self.fields.append((self.types[cls], self.strings[name], self.types[typ]))
        self.methods = []
        for i in range(n_meth):
            cls, proto, name = struct.unpack_from("<HHI", data, o_meth + 8 * i)
            self.methods.append((self.types[cls], self.strings[name], self.protos[proto]))
        # class -> (superclass, interfaces, members {(name, descriptor)})
        self.classes = {}
        NO_INDEX = 0xFFFFFFFF
        for i in range(n_cls):
            cls, _, sup, ifaces, _, _, cdata, _ = struct.unpack_from("<8I", data, o_cls + 32 * i)
            interfaces = []
            if ifaces:
                size = u32(ifaces)
                interfaces = [self.types[struct.unpack_from("<H", data, ifaces + 4 + 2 * k)[0]] for k in range(size)]
            members = set()
            if cdata:
                pos = cdata
                counts = []
                for _ in range(4):
                    c, pos = uleb(data, pos)
                    counts.append(c)
                for kind, count in enumerate(counts):
                    idx = 0
                    for _ in range(count):
                        diff, pos = uleb(data, pos)
                        idx += diff
                        _, pos = uleb(data, pos)  # access flags
                        if kind < 2:
                            _, name, typ = self.fields[idx]
                            members.add((name, typ))
                        else:
                            _, pos = uleb(data, pos)  # code offset
                            _, name, proto = self.methods[idx]
                            members.add((name, proto))
            self.classes[self.types[cls]] = (self.types[sup] if sup != NO_INDEX else None, interfaces, members)


def dexes_of(path):
    with zipfile.ZipFile(path) as z:
        for name in z.namelist():
            if name.startswith("classes") and name.endswith(".dex"):
                yield Dex(z.read(name))


def resolves(classes, cls, member, seen=None):
    """Is `member` (name, descriptor) declared by `cls` or a class above it?
    None when the hierarchy reaches a class nobody defines."""
    seen = seen if seen is not None else set()
    if cls in seen:
        return False
    seen.add(cls)
    entry = classes.get(cls)
    if entry is None:
        return None
    sup, interfaces, members = entry
    if member in members:
        return True
    unknown = False
    for parent in ([sup] if sup else []) + interfaces:
        r = resolves(classes, parent, member, seen)
        if r:
            return True
        unknown |= r is None
    return None if unknown else False


def pretty(cls):
    return cls[1:-1].replace("/", ".") if cls.startswith("L") else cls


def main():
    tree, apks = sys.argv[1], sys.argv[2:]
    platform = {}
    for jar in sorted(glob.glob(f"{tree}/usr/lib/java/dex/**/*.jar", recursive=True)):
        for dex in dexes_of(jar):
            for cls, entry in dex.classes.items():
                platform.setdefault(cls, entry)
    for apk in apks:
        classes = dict(platform)
        refs = []
        for dex in dexes_of(apk):
            classes.update(dex.classes)
            refs += [("m",) + m for m in dex.methods] + [("f",) + f for f in dex.fields]
        missing_classes, missing = set(), set()
        for kind, cls, name, desc in refs:
            if cls.startswith("["):
                continue
            r = resolves(classes, cls, (name, desc))
            if r:
                continue
            # The first platform class at or above `cls` (an app's subclass
            # of Activity calling a method Activity lacks counts as Activity).
            owner, c = None, cls
            while c in classes:
                if c in platform:
                    owner = c
                    break
                c = classes[c][0]
            if owner is None:
                if c and c.startswith(PLATFORM) and c not in classes:
                    missing_classes.add(pretty(c))
                continue
            if r is False:
                missing.add(f"{pretty(owner)}.{name}{desc if kind == 'm' else ':' + desc}")
        print(f"== {apk}: {len(missing_classes)} classes, {len(missing)} members missing")
        for c in sorted(missing_classes):
            print(f"  class  {c}")
        for m in sorted(missing):
            print(f"  member {m}")


main()
