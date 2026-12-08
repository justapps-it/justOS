# Ticly Sequoia

Le icone di app, cartelle e file di justOS: il tema icone **Ticly Sequoia**,
lo stesso di ArcBase desktop (`arc-ui/icons/ticly-sequoia`), dallo stesso
autore di justOS.

Ogni file ha il nome che ha nel tema. Quelle che il tema ha in PNG sono le
sue immagini di 256 pixel; quelle che ha solo in SVG (`internet-group-chat`,
`arc-launchpad`, `system-run`, `preferences-desktop-user`,
`preferences-desktop-keyboard` e i tipi di file) sono disegnate a 256 pixel
con Chromium, su fondo trasparente.

`tools/assets/gen_pixicons.py` le mette nell'atlante delle icone
(`rootfs/system/gui/icons.qoi`) con i nomi di justOS; la tabella è `ICONS`
in quello script.

Sei icone non vengono dal tema ma sono di justOS, disegnate con le stesse
regole (tessera di 824 su 1024 con angoli da 225, sfumatura e bordi chiari e
scuri): `justos-photos.png` (Foto, sei petali colorati), `justos-files.png` (File, una cartella), `justos-music.png` (Musica, un equalizzatore), `justos-calculator.png`
(Calcolatrice, i simboli con l'uguale arancione), `justos-link.png` (Link, con il
simbolo dell'app del telefono) e `just-chords.png` (Just Chords, la
chitarra delle Just Apps su fondo scuro). I sorgenti SVG sono in
`tools/assets/src/icone-justos/app` (`foto-petali.svg`, `gestore-file.svg`, `musica-equalizzatore.svg`, `calcolatrice-simboli.svg`, `link.svg` e `just-chords.svg`).
