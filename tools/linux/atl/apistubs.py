#!/usr/bin/env python3
"""Adds the members of api-stubs.java to ATL's api-impl sources.

Usage: apistubs.py <api-stubs.java> <src/api-impl folder>

Each member goes before the closing brace of its file's top-level class,
unless the class already declares a method of the same name with the
same parameter types (by simple name, generics left out), so the list
keeps working as ATL catches up.
"""
import re
import sys


def blocks(path):
    current, members = None, []
    for line in open(path, encoding="utf-8"):
        if line.startswith("@@ "):
            if current:
                yield current, members
            current, members = line[3:].strip(), []
        elif current and line.strip() and not line.strip().startswith("//"):
            members.append(line.rstrip("\n"))
    if current:
        yield current, members


def types(params):
    """The simple names of a parameter list's types: generics, annotations,
    'final' and the names dropped, varargs as arrays."""
    params = re.sub(r"<[^<>]*>", "", re.sub(r"<[^<>]*>", "", params))
    out = []
    for p in params.split(","):
        words = [w for w in p.replace("...", "[] ").split() if not w.startswith("@") and w != "final"]
        if not words:
            continue
        if len(words) < 2:
            return None  # a call's arguments, not a declaration
        t = words[-2]
        dims = t.count("[]") + words[-1].count("[]")
        out.append(t.replace("[]", "").split(".")[-1] + "[]" * dims)
    return tuple(out)


def signature(member):
    """Method name and parameter types; a field's name and None."""
    m = re.search(r"(\w+)\s*\(([^)]*)\)", member.split("=")[0])
    if not m:
        return re.search(r"(\w+)\s*(?:=|;)", member).group(1), None
    return m.group(1), types(m.group(2))


def declared(source, name, params):
    if params is None:
        return re.search(r"\b\w+(?:<[^;=]*>)?(?:\[\])*\s+" + name + r"\s*[=;]", source) is not None
    for m in re.finditer(r"\b" + name + r"\s*\(([^)]*)\)\s*(?:throws[^{;]*)?[{;]", source):
        if types(m.group(1)) == params:
            return True
    return False


def main():
    stubs, root = sys.argv[1], sys.argv[2]
    for rel, members in blocks(stubs):
        path = f"{root}/{rel}"
        source = open(path, encoding="utf-8").read()
        added = [m for m in members if not declared(source, *signature(m))]
        if added:
            end = source.rstrip().rfind("}")
            source = source[:end] + "\n".join(added) + "\n" + source[end:]
            open(path, "w", encoding="utf-8").write(source)
        print(f"{rel}: {len(added)} of {len(members)} added")


main()
