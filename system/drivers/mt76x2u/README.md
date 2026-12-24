# mt76x2u: chiavette MediaTek MT7612U, MT7632U e MT7662U (USB)

Il driver delle chiavette Wi-Fi 802.11ac/n MediaTek a due antenne, 2,4 e
5 GHz: molte chiavette USB 3 «AC1200» (Alfa AWUS036ACM, Netgear A6210,
Asus USB-AC55, l'adattatore senza fili Xbox) usano questo chip. **Non è
provato su hardware**: i calcoli hanno test sull'host, i registri veri non
li ha mai visti nessuno da qui. Ogni passo scrive nel registro cosa ha
fatto, così un avvio con la chiavetta vera dice dove si ferma.

| Chip | ID USB (tutti in `driver.manifest`) |
|---|---|
| MT7612U | `0e8d:7612`, `0b05:1833`, `0b05:17eb`, `0b05:180b`, `7392:b711`, `0846:9014`, `0846:9053`, `2357:0137`, `045e:02e6`, `045e:02fe`, … |
| MT7632U, MT7662U | `0e8d:7632`, `0471:2126`, `0471:7600`, `2c4e:0103`, … |

Il firmware sono due file, `mediatek/mt7662_rom_patch.bin` (la correzione
della ROM) e `mediatek/mt7662.bin`, in `rootfs/system/firmware`.

## Fasi

1. L'interfaccia con due endpoint bulk IN (pacchetti, risposte ai comandi)
   e sei bulk OUT (comandi, dati per priorità).
2. Il numero del chip, l'EEPROM (indirizzo MAC, bande, amplificatori,
   guadagni, potenze), l'accensione della radio.
3. I due file del firmware.
4. La correzione della ROM e il firmware caricati e avviati.
5. Il MAC, con le tabelle di stazioni e chiavi vuote, e le tabelle della
   radio, che carica il firmware secondo la scheda.
6. Il primo canale, con le prime calibrazioni.
7. Trasmettitore e ricevitore accesi.
8. Il thread che legge i pacchetti.
9. La radio registrata nel kernel (`wifi_register`).

Le calibrazioni lunghe (dispersione dell'oscillatore, I/Q, forma del
segnale) si fanno solo sul canale dove si resta: prima del pacchetto di
autenticazione, non a ogni passo della scansione. Da collegati, una volta
al secondo: la potenza corretta con la misura del chip (TSSI), il guadagno
in ricezione secondo segnale e disturbi, la velocità.

La velocità la sceglie il driver, dal segnale ricevuto e dal contatore dei
frame ripetuti (`TX_STA_1`). La disposizione di quel contatore (riusciti
sotto, ripetuti sopra) è dedotta: se è sbagliata, la velocità
scelta è solo peggiore.

## Cosa manca

- I canali a 40 e 80 MHz e le velocità 802.11ac: usa l'802.11n a 20 MHz,
  due flussi, 144 Mb/s nominali.
- La cifratura del chip: CCMP lo fa il kernel.
- I limiti di potenza dei singoli paesi, i canali radar (DFS), il
  risparmio energetico, il Bluetooth dei chip combinati.
- La versione PCIe (MT7612E, MT7662E), che ha un altro trasporto.

## File

- `src/lib.rs`: registri, tabelle, EEPROM, potenze, comandi, descrittori
  dei pacchetti, scelta della velocità, guadagno. Nessun accesso
  all'hardware, provato sull'host:
  `cd system && cargo test --target x86_64-unknown-linux-gnu -p mt76x2u --lib`
- `src/hw.rs`: registri via USB, firmware, MAC, canali, calibrazioni.
- `src/radio.rs`: la radio registrata nel kernel e il thread di ricezione.

## Fonti e licenza

Registri e sequenze vengono dal driver `mt76` di Linux (`mt76x2`,
`mt76x02`), Copyright (C) 2016 Felix Fietkau, Copyright (C) 2018 Lorenzo
Bianconi, licenza BSD-3-Clause-Clear, la stessa di questo driver. Il
codice è scritto da capo.
