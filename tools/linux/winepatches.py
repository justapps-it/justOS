#!/usr/bin/env python3
"""justOS's changes to Wine as a git repository, and back again.

Each file of tools/linux/wine/ is one change to Wine's sources: a text that
says what it is for, then the difference. winebuild.sh applies them in the
order of their names. To work on them:

  winepatches.py open <folder> [cache]   (cache: default build/winebuild)
      Wine's sources in a new folder, with a commit for each patch: its
      first line is the patch's name, the rest its text. "base" is Wine.
  winepatches.py save <folder>
      writes the commits back as patches, and stops if they do not make the
      same sources in the order of their names. To change a patch, make a
      commit with `git commit --fixup <its commit>`, then
      `git rebase -i --autosquash base`; a new commit is a new patch.
"""
import hashlib
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PATCHES = os.path.join(HERE, "wine")


def git(folder, *args, **more):
    r = subprocess.run(["git", "-C", folder, *args], capture_output=True, **more)
    if r.returncode:
        sys.exit(f"winepatches: git {' '.join(args[:3])}: {r.stderr.decode(errors='replace').strip()}")
    return r.stdout


def names():
    return sorted(n for n in os.listdir(PATCHES) if n.endswith(".patch"))


def text(patch):
    """What a patch says before its first difference."""
    return patch.split(b"\ndiff --git ", 1)[0].strip() + b"\n"


def source(cache):
    """Wine's archive, the one winebuild.sh builds."""
    script = open(os.path.join(HERE, "winebuild.sh"), encoding="utf-8").read()
    version, digest = (re.search(rf"^{k}=(\S+)$", script, re.M)[1] for k in ("VERSION", "SUM"))
    path = os.path.join(cache, f"wine-{version}.tar.xz")
    if not os.path.exists(path):
        major, minor = version.split(".", 1)
        folder = version if minor == "0" else f"{major}.x"
        os.makedirs(cache, exist_ok=True)
        subprocess.run(["curl", "-sSfL", "-o", path + ".part", f"https://dl.winehq.org/wine/source/{folder}/{os.path.basename(path)}"], check=True)
        os.rename(path + ".part", path)
    with open(path, "rb") as f:
        if hashlib.sha256(f.read()).hexdigest() != digest:
            sys.exit(f"winepatches: {path}: wrong SHA-256")
    return path, version


def unpack(folder, cache):
    path, version = source(cache)
    os.mkdir(folder)
    subprocess.run(["tar", "-xJf", path, "-C", folder, "--strip-components=1"], check=True)
    git(folder, "init", "-q")
    git(folder, "add", "-A", "-f")
    git(folder, "commit", "-q", "-m", f"wine {version}")
    git(folder, "tag", "base")
    for n in names():
        with open(os.path.join(PATCHES, n), "rb") as f:
            patch = f.read()
        git(folder, "apply", "--index", "--whitespace=nowarn", "-", input=patch)
        git(folder, "commit", "-q", "-F", "-", input=text(patch))
    print(f"winepatches: Wine {version} with {len(names())} patches in {folder}")


def save(folder):
    made = {}
    for commit in git(folder, "rev-list", "--reverse", "base..HEAD").decode().split():
        message = git(folder, "show", "-s", "--format=%B", commit).strip()
        name = message.split(b"\n", 1)[0].decode()
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", name) or b"\n\n" not in message:
            sys.exit(f"winepatches: {commit[:8]}: the first line must be the patch's name, and what it is for must follow")
        if name + ".patch" in made:
            sys.exit(f"winepatches: two commits are {name}: put them together first")
        made[name + ".patch"] = message + b"\n\n" + git(folder, "show", "--format=", "--binary", "--no-color", commit)
    # The same sources in the order of the names, in an index of its own.
    gitdir = git(folder, "rev-parse", "--absolute-git-dir").decode().strip()
    env = dict(os.environ, GIT_INDEX_FILE=os.path.join(gitdir, "winepatches.index"))
    git(folder, "read-tree", "base", env=env)
    for n in sorted(made):
        git(folder, "apply", "--cached", "--whitespace=nowarn", "-", input=made[n], env=env)
    if git(folder, "write-tree", env=env) != git(folder, "rev-parse", "HEAD^{tree}"):
        sys.exit("winepatches: in the order of their names the patches make other sources than the commits do")
    os.remove(env["GIT_INDEX_FILE"])
    for n in names():
        if n not in made:
            os.remove(os.path.join(PATCHES, n))
            print(f"winepatches: {n} is gone")
    for n, patch in made.items():
        with open(os.path.join(PATCHES, n), "wb") as f:
            f.write(patch)
    print(f"winepatches: {len(made)} patches in {PATCHES}")


if __name__ == "__main__":
    if len(sys.argv) in (3, 4) and sys.argv[1] == "open":
        unpack(sys.argv[2], sys.argv[3] if len(sys.argv) == 4 else "build/winebuild")
    elif len(sys.argv) == 3 and sys.argv[1] == "save":
        save(sys.argv[2])
    else:
        sys.exit(__doc__)
