<div align="center">

<img src="docs/brand/justos-dolomites.jpg" alt="justOS Dolomites" width="100%">

<h3>Windows programs on justOS: the <code>winapps</code> branch.</h3>

[![Release](https://img.shields.io/github/v/release/justapps-it/justOS?style=flat-square&color=2f6fed)](https://github.com/justapps-it/justOS/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/justapps-it/justOS/build.yml?branch=winapps&label=build&style=flat-square)](https://github.com/justapps-it/justOS/actions/workflows/build.yml?query=branch%3Awinapps)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-171615?style=flat-square)](LICENSE)
[![Website](https://img.shields.io/badge/web-justos.dev-171615?style=flat-square)](https://justos.dev)

</div>

> [!IMPORTANT]
> **justOS is made by two 16-year-old students from Italy.**
>
> - **We built it with the help of AI.** We say it openly. The AI wrote much of
>   the code; we decided how the system works, guided it, checked its work and
>   chased every bug. To do that we had to learn how a computer works from the
>   ground up.
> - **The design is ours, made by hand.** Every screen, component and icon was
>   drawn by us in Figma. No AI-generated graphics. The same components are
>   free for anyone in [just UI](https://github.com/justapps-it/justUi).

> [!WARNING]
> **This is a work in progress, not a release.** Its last full build passed on
> 25 December 2026; what was added since is tested piece by piece. To use
> justOS, take the
> [latest release](https://github.com/justapps-it/justOS/releases/latest);
> the system itself is described in the
> [README of `main`](https://github.com/justapps-it/justOS/blob/main/README.md).

<div align="center">
<img src="docs/screenshots/winapps/brave.jpg" alt="Brave for Windows in a justOS window, with its icon in the dock" width="100%">
</div>

## What this branch is

justOS has its own kernel, drivers and desktop: there is no Windows underneath,
and no Linux either. Windows programs run through
[Wine](https://www.winehq.org). This branch moves justOS from Debian's Wine 10
to **Wine 11.23, built whole from its sources with 199 patches of ours**, and
teaches the kernel and the desktop what those programs expect.

You double-click an `.exe`, an `.msi` or an `.msix`, and the program opens in a
justOS window, with its own icon in the dock.

## Programs

The original Windows programs, each installed with its own installer or
package and photographed on justOS:

<table>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/powertoys.jpg" alt="PowerToys, from Microsoft: its settings, made with WinUI 3, running on justOS" width="100%"><br><sub>PowerToys, from Microsoft: its settings, made with WinUI 3</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/vscode.jpg" alt="Visual Studio Code, running on justOS" width="100%"><br><sub>Visual Studio Code</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/joplin.jpg" alt="Joplin, running on justOS" width="100%"><br><sub>Joplin</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/handbrake.jpg" alt="HandBrake, running on justOS" width="100%"><br><sub>HandBrake</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/chrome.jpg" alt="Google Chrome, running on justOS" width="100%"><br><sub>Google Chrome</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/vscodium.jpg" alt="VSCodium, running on justOS" width="100%"><br><sub>VSCodium</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/gimp.jpg" alt="GIMP, running on justOS" width="100%"><br><sub>GIMP</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/paintnet.jpg" alt="Paint.NET, running on justOS" width="100%"><br><sub>Paint.NET</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/audacity.jpg" alt="Audacity 4, running on justOS" width="100%"><br><sub>Audacity 4</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/krita.jpg" alt="Krita, running on justOS" width="100%"><br><sub>Krita</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/telegram.jpg" alt="Telegram Desktop, running on justOS" width="100%"><br><sub>Telegram Desktop</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/zoom.jpg" alt="Zoom Workplace, running on justOS" width="100%"><br><sub>Zoom Workplace</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/thunderbird.jpg" alt="Thunderbird, running on justOS" width="100%"><br><sub>Thunderbird</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/sharex.jpg" alt="ShareX, running on justOS" width="100%"><br><sub>ShareX</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/notepad-plus-plus.jpg" alt="Notepad++, running on justOS" width="100%"><br><sub>Notepad++</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/keepassxc.jpg" alt="KeePassXC, running on justOS" width="100%"><br><sub>KeePassXC</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/word.jpg" alt="Microsoft Word, asking for a Microsoft account, running on justOS" width="100%"><br><sub>Microsoft Word, from Microsoft 365, asking for the account</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/spotify.jpg" alt="Spotify, at its login page, running on justOS" width="100%"><br><sub>Spotify, at its login page</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/epic.jpg" alt="Epic Games Launcher, at its login page, running on justOS" width="100%"><br><sub>Epic Games Launcher, at its login page</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/winscp.jpg" alt="WinSCP, running on justOS" width="100%"><br><sub>WinSCP</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/double-commander.jpg" alt="Double Commander, running on justOS" width="100%"><br><sub>Double Commander</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/fusion.jpg" alt="Autodesk Fusion, at its sign-in page, running on justOS" width="100%"><br><sub>Autodesk Fusion, at its sign-in page</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/windirstat.jpg" alt="WinDirStat, running on justOS" width="100%"><br><sub>WinDirStat</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/capcut.jpg" alt="CapCut, its main window asking to accept its terms, running on justOS" width="100%"><br><sub>CapCut, at its terms of service</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/creative-cloud.jpg" alt="Adobe Creative Cloud's installer asking to sign in, running on justOS" width="100%"><br><sub>Adobe Creative Cloud's installer, at its sign-in</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/stellarium.jpg" alt="Stellarium showing the night sky, running on justOS" width="100%"><br><sub>Stellarium</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/treesize.jpg" alt="TreeSize Free showing the size of the folders in C:\windows, running on justOS" width="100%"><br><sub>TreeSize Free, given a folder to scan</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/fl-studio.jpg" alt="FL Studio's welcome window in trial mode, running on justOS" width="100%"><br><sub>FL Studio, in trial mode</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/itunes.jpg" alt="iTunes running on justOS" width="100%"><br><sub>iTunes</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/emclient.jpg" alt="eM Client's welcome wizard on justOS" width="100%"><br><sub>eM Client</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/tableau.jpg" alt="Tableau Desktop's trial registration on justOS" width="100%"><br><sub>Tableau Desktop, at its trial registration</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/proficad.jpg" alt="ProfiCAD running on justOS" width="100%"><br><sub>ProfiCAD</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/kicad.jpg" alt="KiCad's first-run setup on justOS" width="100%"><br><sub>KiCad (the Windows version; it also has a Linux one)</sub></td>
</tr>
<tr>
<td colspan="2"><img src="docs/screenshots/winapps/affinity.jpg" alt="Affinity, by Canva, at its sign-in page, running on justOS" width="100%"><br><sub>Affinity, by Canva, at its sign-in page</sub></td>
</tr>
</table>

Also opened in our tests: Word (it asks you to sign in with your Microsoft
account), Slack, Notion, Obsidian, Firefox, qBittorrent, WinMerge, UniGetUI,
Rufus, 7-Zip, WinRAR, PuTTY, VLC, Git Bash, Everything, Chromium, PowerShell
7, Node.js, Java, FreeCAD, Inkscape, MuseScore, IrfanView, foobar2000, MPC-HC,
SumatraPDF, ONLYOFFICE, GitHub Desktop, Prism Launcher, PeaZip, MediaInfo,
VirtualDub, CrystalDiskInfo, CrystalDiskMark, KeePass, Ditto, KDiff3, Process
Hacker, NAPS2, Pidgin, gnuplot, DOSBox, LibreCAD, SMPlayer, Dia, HomeBank,
Money Manager EX, Qalculate!, Signal, Todoist, Bitwarden, Bruno, Insomnia,
Calibre, DBeaver, Element, Plex, HWiNFO, CPU-Z, Cursor, Blender, RetroArch,
PPSSPP, Tabby, Scribus, Kdenlive, Flow Launcher, ScreenToGif, Logseq,
Mattermost, MKVToolNix, Sublime Text, Evernote, Foxit PDF Reader,
WinSCP, Excel, PowerPoint, Access, Publisher, Outlook (up to their Microsoft
sign-in), Canva, FastStone Image Viewer, PDF-XChange Editor, Arduino IDE,
Cura, Kodi, Stremio, LMMS, REAPER, Wireshark, Total Commander, WPS Office,
LTspice, GeoGebra, PotPlayer, Mp3tag, RawTherapee, Clip Studio Paint and Zotero (which crashes at its first start and opens at the second). IntelliJ IDEA
opens at its licence and Figma at its login. Discord, Steam and OBS Studio
start too: our pictures of them on this branch stop at the updater or at the
first notice.

"Opens" means that it installs and shows its window. We have not tried every
function of every program.

## What is new here

<table>
<tr>
<td width="50%"><img src="docs/screenshots/winapps/winui3.jpg" alt="A test program made with WinUI 3: buttons, text box, switch, drop-down and list, running on justOS" width="100%"><br><sub>A test program made with WinUI 3: buttons, text box, switch, drop-down and list</sub></td>
<td width="50%"><img src="docs/screenshots/winapps/notification.jpg" alt="A Windows notification, shown by justOS, running on justOS" width="100%"><br><sub>A Windows notification, shown by justOS</sub></td>
</tr>
</table>

- **WinUI 3 programs**, made with Windows' newest toolkit, open, draw
  themselves and take the mouse, the keyboard and the wheel.
- **Notifications** of Windows programs are justOS's own.
- **Drag and drop:** files dragged from Files land in Windows programs.
- **Clipboard:** pictures, formatted text and files are copied between
  Windows and Linux programs, those made with WinUI included.
- **Open and Save** windows of programs made with WinUI, and accented letters
  (è, ç, £) in every Windows program.
- **The Linux version when there is one:** opening the Windows installer of a
  program the Store has for Linux installs that one instead, which needs no
  Wine. Opening the installer again gets the Windows one. Websites are told
  the system is Linux.
- **The pointer** takes the shape the program asks for, or its own picture.
- **App packages** (`.msix`, `.appx`) install with a double click.
- **Films and music** play in programs that use Windows' own player.
- **Sharp screens:** programs draw at the pixels of the screen.
- **Faster waiting:** `/dev/ntsync`, written in our kernel, lets programs wait
  for each other without going through Wine's server.

## What does not work yet

| Program | Where it stops |
| --- | --- |
| Microsoft Word (Microsoft 365) | installs, opens and asks for a Microsoft account; we have not signed in, so writing in it is not tested. Without an account it closes |
| Windows Terminal | does not open |
| AutoCAD 2027 | installs; in one try it opens a drawing and then shows a .NET error dialog whose buttons are off the screen, in another its window stays empty: not usable yet |
| TreeSize Free | opens and scans a folder it is given, but the bar at its top is missing (Wine does not draw the Windows Ribbon), so there is no menu to choose a folder |
| FL Studio | opens in trial mode, but in some tries it freezes while loading |
| ABB RobotStudio | does not install: its installer checks requirements with a Windows PowerShell script, a Microsoft component Wine does not have |
| SketchUp 2025 | does not install: its installer stops with "Invalid handle" while preparing its packages (cause not found yet) |
| Camtasia | installs, but its own startup check says "Unable to start" (cause not found yet) |
| Acrobat Reader | 64-bit: installs and opens the PDF, then crashes. 32-bit: starts, but the page stays blank |
| Microsoft Visio | installs, opens its window and closes |
| Power BI Desktop | opens an empty window with "Something went wrong": its internal database engine quits (cause not found yet) |
| Adobe Creative Cloud | its installer opens and asks for an Adobe account; we have not signed in, so Photoshop and the other programs are not tested |
| MetaTrader 5 | its installer stops with "A debugger has been found running in your system" (the program's own check; people report the same with Wine on Linux and macOS), also with Wine set to Windows 11 |
| SQL Server Management Studio | its installer does not finish |
| GOG Galaxy, TeamViewer | close after their licence is accepted |
| Games with anti-cheat (Valorant, Fortnite) | do not work with Wine |
| Autodesk Fusion | installs and opens at its sign-in page; we have not signed in |
| Apple Music | its package installs and its licence window opens; after "Agree" it still closes |
| Epic Games Launcher | opens at its login page and updates itself; we have not logged in, so its shop and games are not tested |
| Programs from the Microsoft Store (UWP) | not supported |

Everything is drawn by the CPU, so large games and heavy 3D programs are slow
or do not work. The full list, in Italian, is in
[docs/compat.md](docs/compat.md).

## Where things are

- `tools/linux/wine/`: our patches to Wine, applied in alphabetical order.
- `tools/linux/winepatches.py`: opens, saves and checks them.
- `system/linux/justwl/`: the bridge between programs' windows and the desktop.
- `scripts/gui/`: the tests that install and open real programs in QEMU and
  photograph them.

## Try it

You need Rust (`rustup`), `nasm` and `qemu-system-x86_64`. Building the whole
system with Wine takes over an hour; `.github/workflows/build.yml` has every
step.

```sh
git clone -b winapps https://github.com/justapps-it/justOS.git
cd justOS
make check  # runs the tests of the libraries
```

If a Windows program does not work, tell us which one in an
[issue](https://github.com/justapps-it/justOS/issues).

## License

Copyright (C) 2026 Matthias Peterlini <https://matthiaspeterlini.tech>\
Copyright (C) 2026 Andrea Di Giorgi <https://andreadigiorgi.tech>

justOS is free software under the GNU GPL, version 3 or later
([LICENSE](LICENSE)). Fonts, symbols, wallpaper photos and Store icons come
from third parties under their own licenses: see
`system/kernel/assets/LICENSES.md`, `rootfs/system/gui/wallpapers/CREDITS.txt`
and `rootfs/system/store-icons/README.md`.
