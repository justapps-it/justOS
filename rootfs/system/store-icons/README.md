# Icons of the catalog's apps

The Store shows these pictures for the apps of `store-catalog.json` that
justOS installs from Linux packages (`<id>.qoi`, 128 × 128, RGBA). They are
the apps' own icons, taken from their Ubuntu 24.04 packages
(`/usr/share/icons/hicolor`, the largest size; SVGs drawn at 256 pixels with
Chromium) and converted to QOI with `tools/assets/qoi.py`:

| File | Package | Icon |
|---|---|---|
| libreoffice.qoi | libreoffice-common | libreoffice-writer (512) |
| gimp.qoi | gimp-data | gimp (256) |
| inkscape.qoi | inkscape | org.inkscape.Inkscape (256) |
| blender.qoi | blender-data | blender.svg |
| evince.qoi | evince | org.gnome.Evince.svg |
| gnumeric.qoi | gnumeric-common | org.gnumeric.gnumeric (256) |
| xournalpp.qoi | xournalpp | com.github.xournalpp.xournalpp.svg |
| mousepad.qoi | mousepad | org.xfce.mousepad.svg |
| geany.qoi | geany-common | geany.svg |
| filezilla.qoi | filezilla-common | filezilla.svg |
| remmina.qoi | remmina-common | org.remmina.Remmina (512) |
| ristretto.qoi | ristretto | org.xfce.ristretto.svg |
| aisleriot.qoi | aisleriot | gnome-aisleriot (256) |
| libreoffice-calc.qoi | libreoffice-common | libreoffice-calc (256) |
| obs-studio.qoi | obs-studio | com.obsproject.Studio (256) |
| shotcut.qoi | shotcut | org.shotcut.Shotcut (128) |
| handbrake.qoi | handbrake | fr.handbrake.ghb.svg |
| darktable.qoi | darktable | darktable (256) |
| stellarium.qoi | stellarium | stellarium (256) |
| openscad.qoi | openscad | openscad (256) |
| lmms.qoi | lmms-common | lmms.svg |
| mumble.qoi | mumble | mumble (256) |
| nextcloud.qoi | nextcloud-desktop-common | Nextcloud (256) |
| sqlitebrowser.qoi | sqlitebrowser | sqlitebrowser (256) |
| strawberry.qoi | strawberry | strawberry (128) |
| freecad.qoi | org.freecad.FreeCAD | freecad-common (svg) |
| gnucash.qoi | gnucash-icon | gnucash-common (256) |
| digikam.qoi | digikam | digikam-data (256) |
| bleachbit.qoi | bleachbit | bleachbit |
| kate.qoi | kate | kate-data (256) |
| okular.qoi | okular | kf6-breeze-icon-theme (svg) |
| rawtherapee.qoi | rawtherapee | rawtherapee (256) |
| pdfarranger.qoi | com.github.jeromerobert.pdfarranger | pdfarranger (256) |
| meld.qoi | org.gnome.Meld | meld (svg) |
| scummvm.qoi | scummvm-data | org.scummvm.scummvm (svg) |
| smplayer.qoi | smplayer | smplayer (256) |
| kid3.qoi | kid3-qt | kid3-qt (svg) |
| codeblocks.qoi | codeblocks-common | codeblocks (64) |
| texstudio.qoi | texstudio | texstudio (svg) |
| ghostwriter.qoi | ghostwriter | ghostwriter (256) |
| sigil.qoi | sigil-data | sigil (512) |
| homebank.qoi | homebank | homebank (256) |
| gramps.qoi | gramps | org.gramps_project.Gramps (256) |
| qalculate.qoi | qalculate-gtk | qalculate (256) |
| avogadro.qoi | avogadro | org.openchemistry.Avogadro2 (256) |
| supertuxkart.qoi | supertuxkart | supertuxkart (256) |
| wesnoth.qoi | wesnoth-1.18-data | wesnoth-1.18-icon (256) |
| calibre.qoi | calibre | calibre-gui (256) |
| qbittorrent.qoi | qbittorrent | qbittorrent (128) |
| transmission.qoi | transmission-common | transmission.svg |
| putty.qoi | putty | putty (128) |
| keepassxc.qoi | keepassxc-full | keepassxc (256) |
| wireshark.qoi | wireshark-common | org.wireshark.Wireshark (256) |
| thunderbird.qoi | papirus-icon-theme (GPL-3.0) | Papirus/64x64/apps/thunderbird.svg |

From `libreoffice-calc.qoi` to `wireshark.qoi` the packages are Debian 13's, those
the Store installs. Thunderbird's Ubuntu package is a snap stub without an icon, hence Papirus.
Each icon keeps the license of the package it comes from (its
`/usr/share/doc/<package>/copyright`); the logos are trademarks of their
projects and are shown only to name the app that gets installed.

The Just Apps (`justchords.qoi`, `justclip.qoi`, `justconvert.qoi`,
`justcode.qoi`) are our own: drawn by us, taken from each app's repository
(`public/icons/icon-512.png`, for JustCode `desktop/build/icon.png`) and
shrunk to 128 x 128. Their `justos/assets/icon.png` is the same picture,
which the Store prefers when it installs the app.
