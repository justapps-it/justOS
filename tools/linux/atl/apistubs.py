#!/usr/bin/env python3
"""Adds the members of api-stubs.java to ATL's api-impl sources.

Usage: apistubs.py <api-stubs.java> <src/api-impl folder>

Each member goes before the closing brace of its file's top-level class,
unless the class already declares a method of the same name whose first
parameter has the same type (or that has no parameters, like the stub),
so the list keeps working as ATL catches up.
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


def signature(member):
    """Method name and the simple name of its first parameter type ('' for none)."""
    m = re.search(r"(\w+)\s*\(([^)]*)\)", member)
    params = m.group(2).strip()
    first = params.split(",")[0].split()[0].split(".")[-1] if params else ""
    return m.group(1), first


def declared(source, name, first):
    for m in re.finditer(r"\b" + name + r"\s*\(([^)]*)\)\s*(?:throws[^{;]*)?[{;]", source):
        params = m.group(1).strip()
        have = params.split(",")[0].split()[-2].split(".")[-1] if params else ""
        if have == first:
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
