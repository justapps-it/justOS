<div align="center">

<img src="docs/brand/justos-banner.png" alt="justOS logo" width="100%">

### An operating system for x86-64 PCs, written from scratch in Rust.

<img src="docs/screenshots/demo.gif" alt="justOS booting in QEMU: the setup assistant, the desktop, a justScript program running in the Terminal, the control centre and Firefox" width="800">

[![Build](https://img.shields.io/github/actions/workflow/status/justapps-it/justOS/build.yml?branch=main&label=build&style=flat-square)](https://github.com/justapps-it/justOS/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/justapps-it/justOS?style=flat-square&color=2f6fed)](https://github.com/justapps-it/justOS/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/justapps-it/justOS/total?style=flat-square&color=2f6fed)](https://github.com/justapps-it/justOS/releases)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-171615?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/written%20in-Rust-171615?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![Website](https://img.shields.io/badge/web-justos.dev-171615?style=flat-square)](https://justos.dev)

**Try it in one line** (needs [QEMU](https://www.qemu.org/download/); the 96 MB live CD runs in memory, while
[the full image](#try-it) also has Firefox and Wine):

```sh
curl -LO https://github.com/justapps-it/justOS/releases/latest/download/justos.iso && qemu-system-x86_64 -m 2G -cdrom justos.iso
```

Boot loader for BIOS and UEFI, kernel, file system, drivers and graphical
interface: all designed for it. And on top of it run Firefox, Linux programs
and Windows programs.

[Try it](#try-it) ·
[Features](#features) ·
[Project status](#project-status) ·
[Documentation](#documentation) ·
[Roadmap](docs/roadmap.md)

</div>

<br>

## What it is

justOS is an operating system for x86-64 PCs written in Rust, with no code
from Linux, Unix or Windows: the loaders, the kernel, the file system (JustFS),
the drivers, the core apps and the interface are all new. There are no
third-party crates in the system, only the Rust compiler with `core` and
`alloc`.

On top of this base there is a Linux compatibility layer, with a Wayland
compositor inside the kernel: it runs Firefox ESR, which comes preinstalled,
GTK 3 and other Linux programs, in Italian; with Wine it also runs many
Windows programs. The interface has a single dynamic bar at the bottom: at
rest it is the dock, and it changes shape to become the app search, the
control center, the PIN lock, the volume, notifications, music and the power
menu. Everything is drawn with [just UI](https://github.com/justapps-it/justUi):
dark glass, white text, pill buttons and Lucide's symbols, with app icons
from the Ticly Sequoia theme; there are multiple monitors and a guided setup
on first boot.

It is a work in progress: [further down](#project-status) you will find an
honest account of what works and what doesn't.

## Features

| | |
|---|---|
| **Boot** | JustBoot: loaders written from scratch for BIOS (MBR and second stage in assembly) and for UEFI (an EFI application in Rust). The same image boots from a USB stick, a hard disk or a live CD. |
| **Desktop** | A dynamic bar at the bottom center that acts as the dock, a launchpad with global search that also looks inside files (Ctrl+Space), a control center with Wi-Fi and Bluetooth pages, lock screen with the next event, music and notifications, volume and brightness, notifications as a small pill that expands into the bar, a music capsule beside the dock and the power menu; windows in dark glass, eight resize handles, genie minimize and full screen with the bar hidden; notification center, virtual desktops, snapping, the just UI look (GTK programs too), 2× HiDPI, multiple monitors. |
| **Apps** | Files (with image previews), Text Editor, Notes, Reminders, Calendar, Clock, Calculator, Photos, Music, Terminal, Activity Monitor, Settings, System Info, Trash and a Store with games and real programs: LibreOffice Writer, GIMP, Inkscape, Thunderbird, Gnumeric, Xournal++, FileZilla, Remmina and more from the Debian archive, and Blender from blender.org, installed and removed with one click. |
| **Linux programs** | Static and dynamic ELF executables with Debian's glibc, GTK 3, Wayland windows, in Italian. **Firefox ESR is the default browser**, with audio and the Italian dictionary, and it presents itself to websites as Firefox for Windows, so they offer Windows programs to download. Programs with a `.desktop` file appear in Applications. A `.deb` package installs with a double click together with any missing dependencies, downloaded from the Debian archive and checked against its signature; `deb get <name>` installs by name. |
| **justScript** | Programs in [justScript](https://github.com/justapps-it/justScript) (`.as`) start with a double click or from the Terminal, without compiling them: one with a view opens a window drawn with [just UI](https://github.com/justapps-it/justUi)'s components, and with a sidebar it gets the same panes as the system's apps. |
| **Windows programs** | Double-clicking an `.exe`, `.msi` or `.bat` starts it with Wine 10, 64-bit and 32-bit, with justOS windows and audio. OpenGL, Direct3D and Vulkan rendered by the CPU, .NET (Wine Mono) and HTML pages (Wine Gecko). |
| **Memory** | Built for computers with little RAM: the desktop right after boot uses about 60 MiB, the disk cache is given back when programs need it, Firefox is tuned to use less, and Wine sets itself up in 335 MiB. |
| **Hardware** | Packaged drivers (`.jdp`) that the kernel loads based on the hardware it finds: IDE, SATA, NVMe and virtio disks (with JustFS, FAT, exFAT and, read only, NTFS), USB, I²C touchpads of laptops with Windows-style gestures, Intel, Realtek, AMD and virtio network cards, HD Audio and AC'97 sound, SD card readers, ACPI with an AML interpreter for battery, temperatures and sleep (suspend to RAM, or s2idle on laptops without S3). |
| **Phone** | JustOS Connect: the Android app pairs the phone with a six-digit code and then sends and receives files, shows the computer's screen and controls it by touch, works as a trackpad and keyboard, and brings notifications, battery and clipboard to the desktop; from the computer you can make the phone ring. Everything encrypted, on the home network. |
| **Updates** | A/B like on a phone: the new version goes into the other system slot and boots on trial; if it doesn't work, it rolls back to the previous one. Store apps update from a signed index. |
| **Installation** | From the justOS USB stick or CD you can install to the computer's disk, with disk selection, confirmation and a progress bar: **alongside Windows**, in the free space of the disk without erasing anything (UEFI), or on the whole disk. From the logo menu, "Restart into Windows" goes back to Windows with one click. |
| **First boot** | A 9-step guided setup: keyboard, network, account, device name, date and time, privacy and wallpaper. |
| **Time and network** | Time zone with daylight saving time (in Settings → Date & Time, with cities), network time, and static IP address (address, gateway and DNS) as well as DHCP. |
| **Security** | Permissions like on a phone: no app gets any by default, and the first time an app wants one (a folder, the network, the camera, the microphone, notifications) a popup appears with *Allow*, *Only this time* and *Don't allow*; you can change your mind in Settings → Privacy. This also applies to Firefox and to Linux and Windows programs that use the microphone. Salted passwords (or a 4-8 digit PIN) and automatic screen lock. Boots with Secure Boot on (shim signed by Microsoft, the justOS key enrolled once with MokManager; kernel and boot drivers signed). |

## What it looks like

<table>
<tr>
<td width="33%"><img src="docs/screenshots/primo-avvio-tastiera.png" alt="First boot: choosing the keyboard" width="100%"><br><sub>First boot: the keyboard.</sub></td>
<td width="33%"><img src="docs/screenshots/primo-avvio-rete.png" alt="First boot: the wired network is connected" width="100%"><br><sub>First boot: the network.</sub></td>
<td width="33%"><img src="docs/screenshots/primo-avvio-sfondo.png" alt="First boot: choosing the wallpaper" width="100%"><br><sub>First boot: the wallpaper.</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/gimp.png" alt="GIMP installed from the Store" width="100%"><br><sub>GIMP, installed from the Store.</sub></td>
<td><img src="docs/screenshots/note.png" alt="The Notes app with a notification" width="100%"><br><sub>Notes, with a notification.</sub></td>
<td><img src="docs/screenshots/firefox.png" alt="Firefox ESR in a justOS window" width="100%"><br><sub>Firefox ESR.</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/lanciatore.png" alt="The launchpad: all apps, with the bar turned into a search field" width="100%"><br><sub>The launchpad (Ctrl+Space).</sub></td>
<td><img src="docs/screenshots/impostazioni.png" alt="Settings: the sections with Lucide symbols and just UI rows" width="100%"><br><sub>Settings, in just UI.</sub></td>
<td><img src="docs/screenshots/centro-controllo.png" alt="The bar turned into the control center: Wi-Fi, Bluetooth, Do Not Disturb, volume, brightness, music, Lock, Restart, Shut Down" width="100%"><br><sub>The bar becomes the control center.</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/permessi.png" alt="Popup asking whether to allow Firefox to use the microphone" width="100%"><br><sub>A permission, asked like on a phone.</sub></td>
<td><img src="docs/screenshots/pacchetti.png" alt="Installing cowsay with 9 packages from the Debian archive" width="100%"><br><sub>A .deb with its dependencies from Debian.</sub></td>
<td><img src="docs/screenshots/blender.png" alt="Blender 5.2 installed from the Store, in Material Preview" width="100%"><br><sub>Blender 5.2, from the Store.</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/blocco.png" alt="The lock screen: the large clock and the bar with the next event, music and notifications" width="100%"><br><sub>The lock screen.</sub></td>
<td><img src="docs/screenshots/notifica.png" alt="The bar turned into a Calendar notification" width="100%"><br><sub>A notification, in the bar.</sub></td>
<td><img src="docs/screenshots/wifi.png" alt="The Wi-Fi page of the control center" width="100%"><br><sub>The Wi-Fi page.</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/file.png" alt="A Files window in dark glass, with the places on the left and Ticly Sequoia folders" width="100%"><br><sub>Files, in dark glass.</sub></td>
<td><img src="docs/screenshots/schermo-intero.png" alt="A full-screen window with the bar rising from the bottom edge" width="100%"><br><sub>Full screen: the bar rises from the edge.</sub></td>
<td><img src="docs/screenshots/bluetooth.png" alt="The Bluetooth page of the control center" width="100%"><br><sub>The Bluetooth page.</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/programmi-windows.png" alt="The bar turned into the progress of setting up Windows programs" width="100%"><br><sub>The first Windows program: the bar sets up Wine.</sub></td>
<td><img src="docs/screenshots/negozio.png" alt="The Store: categories on the left, the featured app and the app cards" width="100%"><br><sub>The Store.</sub></td>
<td><img src="docs/screenshots/justscript.png" alt="A justScript program made like a system app: the sidebar and the content on the window's panes" width="100%"><br><sub>A justScript program, like a system app.</sub></td>
</tr>
</table>

## Try it

**Download it.** On the
[releases](https://github.com/justapps-it/justOS/releases/latest) page you will
find `justos-img.zip`, the disk image with Firefox and Wine (for a USB stick or
a virtual machine), and `justos.iso`, the live CD without Firefox and Wine.

**Or build it from source.**

**Requirements.** Stable Rust (`rustup` installs the right version and targets
by itself, thanks to `rust-toolchain.toml`), `nasm`, `qemu-system-x86_64` and,
for UEFI boot, OVMF. `make test-compat` also uses `musl-gcc` and the
MinGW-w64 gcc (`gcc-mingw-w64-x86-64`), if available. The first time, `make`
downloads about 380 MiB of packages from the Debian archive (they stay in
`build/debcache`).

```sh
git clone https://github.com/justapps-it/justOS.git
cd justOS

make            # the disk image build/justos.img (BIOS and UEFI), with Firefox and Wine
make run        # boots it in QEMU
```

Other variants:

```sh
make WINE=0          # the image without Wine, 1 GiB instead of 5 GiB
make iso             # the live CD build/justos.iso (without Firefox and Wine: runs in memory)
make run-uefi        # in QEMU with UEFI (also run-q35, run-nvme, run-iso)
make run MEMORY=2G   # more memory (1 GiB by default; Wine is tested with 2 GiB)
make SIZE=8G         # an image of a different size
```

The image is 5 GiB because it carries Firefox and Wine, and on first boot Wine
prepares its `C:` drive; it is a sparse file, so it takes about 1.8 GiB on
disk.

**On a USB stick.** Write `build/justos.img` to a USB stick of at least 8 GB
with balenaEtcher, Rufus in DD mode or `dd`. It boots with BIOS and with UEFI,
also with Secure Boot on: the first time, MokManager opens and you enroll
`JUSTOS/JUSTOS.CER` from the stick once ("Enroll key from disk", see
[docs/avvio-sicuro.md](docs/avvio-sicuro.md)). On a real PC keep in mind that many drivers are
written from chip documentation and tested in QEMU, not yet on much real
hardware, and that on real graphics cards the screen stays at the resolution
chosen by the firmware.

**On the PC's disk.** When booted from the USB stick or the CD, justOS offers
to install itself on one of the computer's disks: you choose the disk, confirm
that it will be erased, a bar shows the progress, then you remove the USB
stick and restart. The disk justOS is running from is never offered; for each
disk you can see what it contains ("contains Windows (NTFS)"), and "Erase and
install" only works after ticking "I understand, erase this disk". On the
whole disk, **everything on it is erased**.

**Alongside Windows.** If the disk has free space (at least 8 GB
unpartitioned: in Windows you create it with *Disk Management → Shrink
Volume*) and the PC boots in UEFI mode, the installer offers "Alongside what's
there": justOS goes into its own partition, Windows and its files are left
untouched, and the justOS loader is added to the firmware boot menu. On the
first restart justOS opens; after that the PC boots as usual and justOS is
chosen from the boot menu (F12, F11 or Esc at power-on). From justOS,
*logo → Restart into Windows* goes back to Windows once. From the shell:
`install-system <disk> --alongside <code>`.

From the CD you install the CD's system, without Firefox and Wine. Details are
in [docs/architettura.md](docs/architettura.md#installazione-su-un-disco-del-computer).

**Shortcuts.**

| Keys | What they do |
|---|---|
| **Ctrl+Space** | search apps, files and settings, and do calculations |
| **F3** | overview and virtual desktops |
| **F11** | full screen |
| **Alt+Tab** · **Ctrl+Q** | switch to the next window · close the one in front |
| **Ctrl+Alt+arrows** | snap the window to half the screen, maximize it, restore it |
| **Ctrl+Shift+L** · **Print Screen** | lock the screen · save a screenshot to Pictures |

The Terminal (in the dock) has a shell: `help` lists the commands; `dev` and
`drv` show devices and drivers, Ctrl+Z suspends a Linux program (`jobs`,
`fg`, `bg`), `install <name>` installs a program from the Store, `sysupdate`
manages the two system slots, and `install-system list` lists the disks
justOS can be installed on.

## Project status

| Area | Status | Notes |
|---|---|---|
| BIOS and UEFI boot, multiprocessor kernel, JustFS | Works | Tested in QEMU; up to 16 processors. |
| USB sticks, memory cards and Windows disks | Works | FAT12/16/32 and exFAT read and written, NTFS read only (including files Windows compressed). Tested with volumes made by Linux's tools, and `fsck` finds nothing wrong in what justOS writes. |
| Desktop and core apps | Works | Dock, search, virtual desktops, the just UI look, HiDPI. |
| Firefox ESR and Linux programs | Works | Debian glibc, GTK 3, Wayland, in Italian, with audio and microphone. No X11, no Widevine DRM. No 3D acceleration: WebGL is there, but rendered by the CPU (Mesa llvmpipe). |
| Windows programs | Partly | Wine 10, 64-bit and 32-bit, console and windowed, with audio, including the microphone. OpenGL, Direct3D 9-12 and Vulkan work but are rendered by the CPU (no acceleration: recent 3D games are slow). .NET with Wine Mono, HTML with Wine Gecko, fonts with the same metrics as Windows ones. Tested with 7-Zip, PuTTY and Notepad++, including their installers. AutoCAD 2027: the installer installs its packages and starts Autodesk's licensing service, but doesn't finish yet (it stops at registering the product). No guarantee that any given program works. |
| A/B system updates | Works | Tested in QEMU (`make test-update`), including rollback. |
| Real hardware | Partly | Many drivers are tested only in QEMU; details in [docs/driver.md](docs/driver.md#hardware-supportato). |
| Android apps | In progress | Dalvik interpreter for simple programs and a binder driver; real apps don't run. |
| Wi-Fi | In progress | WPA2 and WPA3, network scanning and automatic connection tested with a simulated access point (`make test-wifi`). Drivers for Intel AX200, AX201, AX210 and AX211 (`iwlwifi`, with the firmware from linux-firmware) and Realtek RTL8852BE, not yet tried on a real card. |
| Bluetooth | Partly | Keyboards and mice (BR/EDR and LE), with pairing; drivers for USB adapters and Realtek chips such as the RTL8852BE. Audio to Bluetooth headphones and speakers (A2DP, SBC). Tested on an emulated controller, not yet on a real one. |
| Phone (JustOS Connect) | Works | Tested in QEMU against a simulated phone (`scripts/test-connect.py`); the Android app hasn't been tested on a real phone yet. |
| Multiple monitors | Partly | With virtio-gpu (virtual machines), at the same resolution and side by side; on real graphics cards, a single monitor. |
| Graphics acceleration | Not yet | The desktop is rendered by the CPU. |
| Time zones, static IP address | Works | Time zone with daylight saving time, network time, static IP in Settings → Network. |
| macOS apps | No | `.pkg` files open, but Mach-O programs don't run. |
| Installation on the PC's internal disk | Works | Tested in QEMU (`make test-install`) with BIOS and UEFI, not yet on real hardware. On the whole disk, or alongside Windows in the free space (UEFI only). |

Linux and Windows programs run as system programs, outside the justOS app
sandbox. What's missing and in what order it will arrive is in the
[roadmap](docs/roadmap.md).

## Documentation

| Document | Contents |
|---|---|
| [docs/architettura.md](docs/architettura.md) | boot, memory, kernel, JustFS, A/B updates |
| [docs/gui.md](docs/gui.md) | desktop, windows, themes, shortcuts |
| [docs/compat.md](docs/compat.md) | Linux, Windows (Wine), Java and Android programs, double click |
| [docs/driver.md](docs/driver.md) | driver format and supported hardware |
| [docs/connect.md](docs/connect.md) | JustOS Connect: the Android phone, the protocol |
| [docs/programmi.md](docs/programmi.md) | writing programs for justOS |
| [docs/avvio-sicuro.md](docs/avvio-sicuro.md) | Secure Boot: shim, the key to enroll, signed kernels |
| [docs/roadmap.md](docs/roadmap.md) | what's there, what's missing, in what order |

The documents in `docs/` are in Italian.

## Architecture at a glance

```
  justOS apps        Firefox · Linux programs       Windows programs (Wine)
        │                      │                            │
        │            Linux layer: ELF, glibc, sockets,      │
        │            Wayland compositor, binder             │
        └──────────────────────┴────────────────────────────┘
                               │
  Kernel (Rust, 64-bit): memory, scheduler, ACPI/AML, network, desktop
        │                                   │
  Drivers (.jdp, loaded automatically) JustFS (volumes sys:, ram:, …)
        │
  JustBoot: BIOS (MBR + assembly) · UEFI (EFI application)
```

<details>
<summary><b>Building and testing in detail</b></summary>
<br>

All tests run in QEMU, headless:

```sh
make check          # tests for the libraries and the host tool
make test           # a scripted command session (also test-uefi, test-iso)
make test-drivers   # one boot for each disk, network card, USB controller and SD reader
make test-audio     # sounds on every emulated sound card
make test-display   # resolution change on every emulated graphics card
make test-acpi      # power button, battery, sleep and wake-up
make test-update    # update into the other slot, trial, confirmation, rollback
make test-install   # installation on fake disks (SATA, NVMe, virtio) from disk, USB stick and CD
make test-secureboot  # Secure Boot in OVMF: shim, MOK enrollment, signed and unsigned systems
make test-compat    # Linux, Windows, Java and Android programs
make test-linux     # the Linux layer: processes, signals, sockets, binder
make test-wayland   # the Wayland compositor
make test-gtk       # a GTK 3 program with the justOS theme
make shots          # uses the interface and saves screenshots
make shots-install  # screenshots of the installer
```

The tests boot an image without Wine (`build/justos-test.img`, which they
build themselves) or the one given with `IMAGE=`; the scripts in `scripts/`
accept any image. On GitHub the [Build](.github/workflows/build.yml) workflow
runs `make check` and builds the image and the CD on every push.

</details>

<details>
<summary><b>Repository layout</b></summary>
<br>

| Path | Contents |
|---|---|
| `boot/bios/`, `boot/uefi/` | JustBoot for BIOS and for UEFI |
| `system/kernel/` | the kernel, with the graphical interface (`src/gui`) and the Linux layer |
| `system/drivers/` | the drivers, one per folder, each with its own `driver.manifest` |
| `system/apps/` | the programs, including `winrun` (simple Windows programs), `dalvik` (Java and Android) and `justscript` (justScript programs) |
| `system/store/` | the Store apps, with icon and listing |
| `system/libs/` | the libraries: driver ABI, programs, windows, drawing, images, JustFS, USB, virtio, TLS, Dalvik |
| `tools/justtool/` | host tool: builds packages, images and CDs, reads and writes JustFS volumes |
| `tools/assets/` | the generators for fonts, icons, wallpapers, sounds and the banner |
| `rootfs/` | the files of the system volume |
| `scripts/` | the automated tests in QEMU |
| `docs/` | the documentation |

</details>

## Contributing

Bug reports and suggestions are welcome: open an issue or a pull request on
[justapps-it/justOS](https://github.com/justapps-it/justOS). Before sending a
change, run `make check` and, if you touch the kernel or the drivers, the
tests that cover it (`make test`, `make test-drivers`, `make test-compat`).
Read the [roadmap](docs/roadmap.md) to see what is needed most.

## License

Copyright (C) 2026 Matthias Peterlini <https://matthiaspeterlini.tech>\
Copyright (C) 2026 Andrea Di Giorgi <https://andreadigiorgi.tech>

justOS is free software: you can redistribute it and/or modify it under the
terms of the GNU General Public License, either version 3 or (at your option)
any later version (GPL-3.0-or-later). It is distributed in the hope that it
will be useful, but WITHOUT ANY WARRANTY. The full text is in
[LICENSE](LICENSE).

The Google Sans Flex and DejaVu Sans Mono fonts have their own free licenses
(SIL OFL), in `system/kernel/assets/LICENSES.md`; the wallpaper photos are
from Unsplash (Unsplash license), with the authors in
`rootfs/system/gui/wallpapers/CREDITS.txt`.
