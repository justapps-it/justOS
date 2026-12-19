# Programmi Windows provati su justOS

Questo elenco dice fin dove arriva ogni programma Windows provato con Wine
su justOS: si installa, si apre, si può usare. È provato in QEMU, senza
scheda grafica (il disegno 3D lo fa il processore, vedi
[compat.md](compat.md#wine)); su un computer vero può andare meglio o
peggio. Il dettaglio di ogni prova, con le patch che è servito fare a Wine, è
in [compat.md](compat.md#wine); la colonna «Prova» nomina lo script di
`scripts/gui/` che la ripete (`make test-gui STEPS=…`), quando c'è.

Hai provato un programma che non c'è, o uno di questi va diversamente da
come è scritto? Apri una segnalazione con il modulo
[«Programma Windows»](https://github.com/justapps-it/justOS/issues/new?template=windows-app.yml):
il pulsante **Segnala** della notifica che compare quando un programma
Windows si chiude per un errore la apre già compilata.

## Cosa vogliono dire gli stati

| Stato | Significato |
|---|---|
| ✅ Funziona | si installa, si apre e fa quello per cui serve, nelle prove fatte |
| 🟡 Si apre | si installa e apre la sua finestra principale, ma la parte importante (l'accesso con un account, una riunione, un gioco) non è stata provata o non va |
| ❌ Non va | si ferma prima della finestra principale |

## Programmi di Wine

| Programma | Stato | Note |
|---|---|---|
| Blocco note, WordPad, Editor del Registro, winecfg, Task Manager, WineMine, `cmd` | ✅ Funziona | a 64 e a 32 bit (WoW64) |

## Programmi scaricati

| Programma | Versione provata | Stato | Note | Prova |
|---|---|---|---|---|
| 7-Zip | 26.06 | ✅ Funziona | MSI a 64 bit, installatore a 32 bit, `7z.exe`, File Manager | |
| PuTTY | 0.85 | ✅ Funziona | l'`.exe` da solo e l'MSI a 64 bit | |
| Notepad++ | 8.9.9.1 | ✅ Funziona | installatore NSIS e programma; la voce compare nel launcher | |
| Visual Studio Code | | ✅ Funziona | installatore per utente (`/VERYSILENT`), apre l'editor | |
| Firefox, Thunderbird | | ✅ Funziona | MSI di Mozilla; benvenuto e configurazione dell'account | `winapps33` |
| Brave | | ✅ Funziona | senza opzioni; con `--system-level` l'installatore si ferma (0x80040c01) | `winapps35` |
| Chromium (ungoogled) | | ✅ Funziona | disegna nel processo del browser, senza GPU | |
| Krita, Everything, Node.js | | ✅ Funziona | | `winapps33` |
| Java (Temurin) | 21 | ✅ Funziona | MSI | `winapps37` |
| OBS Studio | | ✅ Funziona | avvisa che sotto Wine alcune funzioni sono limitate | `winapps38` |
| GIMP | 3.0.4 | ✅ Funziona | il primo avvio cerca i plug-in per alcuni minuti | `winapps39` |
| Audacity, KeePassXC, ShareX | | ✅ Funziona | | `winapps39` |
| Python | 3.13 | ✅ Funziona | `/quiet InstallAllUsers=1`; `ssl` e `sqlite3` | `winapps40` |
| Git | | ✅ Funziona | | `winapps40` |
| LibreOffice | 25.2 | ✅ Funziona | al primo avvio si riavvia da solo alcune volte | `winapps41` |
| VLC | 3.0.21 | ✅ Funziona | l'installatore va salvato con un nome diverso da `vlc.exe` | `winapps44` |
| ONLYOFFICE Desktop Editors | | ✅ Funziona | | `winapps45` |
| HandBrake | | ✅ Funziona | serve il runtime desktop di .NET 10 | |
| Joplin | | ✅ Funziona | | `winapps46`, `winapps47` |
| Steam | | 🟡 Si apre | finestra di accesso in italiano con codice QR; giochi non provati | `winapps25` |
| Epic Games Launcher | | 🟡 Si apre | si aggiorna e apre l'accesso a Epic Games | `d3d9` |
| Discord | | 🟡 Si apre | accesso con e-mail, password e codice QR | `winapps31` |
| Spotify, Slack, Notion | | 🟡 Si apre | la finestra di accesso | `winapps32` |
| Obsidian | | ✅ Funziona | apre la scelta del vault | `winapps32` |
| Telegram Desktop | | 🟡 Si apre | arriva alla schermata di benvenuto | |
| Zoom Workplace | | 🟡 Si apre | la finestra per entrare in una riunione; riunioni non provate | |
| Microsoft 365 (Word, PowerPoint) | | 🟡 Si apre | la licenza passa da un servizio di Windows che Wine non ha; con `SharedComputerLicensing=1` si apre e chiede l'accesso aziendale (non provato) | `office16`, `office18` |
| AutoCAD | 2027 | ❌ Non va | l'interfaccia dell'installatore si chiude pochi secondi dopo essersi aperta | |

## Cosa serve sapere prima di provare

- I programmi con **anti-cheat a livello di kernel** (molti giochi online) e
  i **driver** Windows non possono girare: Wine esegue programmi, non driver.
- Un programma che chiede il **runtime di .NET** o di **Visual C++** può
  averne bisogno installato a parte; justOS dice quale quando lo riconosce
  nell'errore.
- La grafica 3D è disegnata dal processore (llvmpipe): i programmi vanno, i
  giochi pesanti sono lenti.
