# Piano: da Wine 10.0 a Wine 11

Oggi l'immagine ha **Wine 10.0**. I pacchetti sono quelli di Debian trixie
(`WINE_PKGS` nel `Makefile`). Alcune DLL sono ricostruite dai sorgenti con
le 44 patch di justOS (`tools/linux/winentdll.sh`, `tools/linux/wine/*.patch`).

## Perché passare a Wine 11

- **ntsync.** justOS ha ora `/dev/ntsync` (`system/kernel/src/linux/ntsync.rs`),
  lo stesso driver di Linux 6.14. Lo prova la suite `make test-linux`
  (`scripts/linux/ntsync-test.c`). Wine 10.0 non lo usa. Wine 11 sì, se
  `/dev/ntsync` esiste: mutex, eventi e semafori di Windows passano dal
  kernel invece che dal wineserver. Per i programmi con molti thread
  (giochi, Office, Chromium/Electron) è il guadagno più grande sul
  wineserver.
- **WoW64 nuovo.** In Wine 11 i programmi a 32 bit girano nel processo a
  64 bit senza librerie Linux i386. Si può togliere `wine32()` di
  `debroot.py`.
- Molte correzioni che oggi teniamo come patch sono entrate in Wine (vedi
  sotto).

## Le patch su Wine 11.0

Ho applicato le patch, in ordine, ai sorgenti del tag `wine-11.0`
(`wine-mirror/wine`) con `patch -p1 --dry-run`:

| Esito | Patch |
|---|---|
| ✅ si applicano così come sono (32) | appxdeploymentclient-packagemanager6, combase-activation-filter, cryptnet-cache-only-fetch, debian-temporary-directory, dxgi-sequential-keep-contents, dxgi-swapchain-frame-latency-waitable, gdi32-d3dkmt-scheduling-priority, ieframe-intshcut-save, kernel32-set-file-short-name, kernelbase-process-group-affinity, kernelbase-threadpool-ex, msi-create-missing-folder, mspatcha-pa19-pe32, msxml3-schema-unicode-escapes, msxml3-xml-namespaces, ntdll-chromium-nogpu, ntdll-new-security-object, ntdll-trailing-dots, ntdll-volume-hardlinks, riched20-readable-text, rpcrt4-ncalrpc-noauth, server-services-session0, services-desktop-display, shell32-shelllink-propertystore, sppc-licenses, sppc-licensing-status, taskkill-all-instances, windows-storage-datawriter, winemenubuilder-wait-for-icon, winewayland-client-stacking, wintrust-msix-timestamp, zz-msi-keep-unpatched |
| 🗑️ già in Wine 11: da togliere | debian-binutils2.44, debian-opengl-generate |
| 🟡 in parte già in Wine 11: da ridurre | shell32-user-program-files, winewayland-clipboard |
| 🔧 da riscrivere sul codice nuovo | d3d11-shared-resources (4 pezzi su 11), debian-protocol-version, dwrite-fonts-folder (tutta: il codice dei font è cambiato), kernelbase-regf-hives (1 su 4), kernelbase-symlinks (2 su 3), msvcp140-tzdb (2 su 3), ntdll-privatepath (1 su 2), stubs-electron (2 su 3) |

Le funzioni che `stubs-electron` aggiungeva vanno ricontrollate una per
una: Wine 11 ne implementa alcune, e allora la patch non serve più.

## Passi

1. **Pacchetti.** Debian trixie ha Wine 10.0. Ci sono due strade:
   - prendere solo `wine wine64 libwine fonts-wine` da Debian forky (testing),
     che ha Wine 11. `debroot.py` dovrebbe accettare una seconda
     distribuzione per quei pacchetti;
   - costruire tutto Wine dai sorgenti in `winentdll.sh`, che oggi
     ricostruisce solo alcune DLL. È più lento (circa un'ora), ma non
     dipende da Debian.
2. In `winentdll.sh`: `VERSION=11.0`, il nuovo `SUM` (SHA-256 del tar di
   dl.winehq.org), le patch aggiornate come nella tabella.
3. In `winprep.rs` non cambia nulla: un nuovo `wine.inf` fa aggiornare il
   prefisso (la barra dinamica lo mostra).
4. Verifiche:
   - `make test-linux` (ntsync);
   - `make test-compat` e le prove di `docs/programmi-windows.md`: AutoCAD,
     Office, Discord, VSCodium, Node.js, 7-Zip, Notepad++;
   - `make test-wine-audio` e `make test-win3d`.
5. Wine 11 apre `/dev/ntsync` da solo (`server/inproc_sync.c`) e, se non
   c'è, torna alla sincronizzazione nel server: non serve nessuna opzione.
   Che il driver funzioni lo dice `make test-linux` (le righe `nt:`).

## Cosa resta da fare nel kernel per ntsync

Niente, per Wine 11.0: il driver ha tutte le ioctl di Linux 6.14
(semafori, mutex, eventi, `WAIT_ANY`, `WAIT_ALL` e l'alert). Se una versione
futura di Wine ne usasse di nuove, il driver risponde `ENOTTY`, come Linux.
