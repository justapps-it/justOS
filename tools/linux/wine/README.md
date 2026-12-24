# justOS's changes to Wine

Wine runs the Windows programs on justOS. `tools/linux/winebuild.sh` builds it
from its own sources (the version and the sum are at the top of that script)
with the changes in this folder, for programs of 64 and of 32 bits.

Each `.patch` is one change. It begins with its name and with what it is for,
often the program that did not work without it; the difference follows. They
are applied in the order of their names (`LC_ALL=C`), so one that builds on
another comes after it: that is what the `zz` in some names is for.

To change one, or to add one:

    tools/linux/winepatches.py open /tmp/wine      # a commit for each patch
    cd /tmp/wine
    # change the sources, then either
    git commit -a --fixup <the patch's commit> && git rebase -i --autosquash base
    # or, for a new patch: its name on the first line, an empty line, its text
    git commit -a
    cd - && tools/linux/winepatches.py save /tmp/wine

`save` writes the patches back here, and stops if in the order of their names
they would not make the same sources.

Files that Wine generates and keeps in its sources have to be made again after
some changes: `tools/make_specfiles` after a change to the system calls
(`ntdll.spec`, `win32u.spec`), `autoreconf` after one to `configure.ac`.

To move to a newer Wine: change `VERSION` and `SUM` in `winebuild.sh`, open the
old tree, and `git rebase --onto` the new sources. What the new Wine already
does by itself drops out.

The patches are under Wine's own licence, the LGPL 2.1 or later.
