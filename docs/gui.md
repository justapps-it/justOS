# L'interfaccia grafica

Quando il loader trova uno schermo grafico di almeno 800x600, justOS si avvia
in modalità grafica. Sullo schermo non compare mai testo tecnico: il kernel
scrive i suoi messaggi solo sulla porta seriale e nel giornale di sistema, e
le righe di comando si vedono soltanto aprendo il Terminale. Anche un errore
fatale mostra una schermata semplice («justOS si è dovuto fermare»), con i
dettagli solo sulla porta seriale.

## Avvio

1. **Splash**: logo, nome e una barra che avanza mentre il kernel avvia le sue
   parti (memoria, dischi, driver, rete) e carica icone e sfondi.
2. **Primo avvio**: una configurazione guidata in nove passi, con una barra
   di puntini che mostra a che punto sei e uno scorrimento di 200 ms tra un
   passo e l'altro:
   1. *Benvenuto* (pulsante **INIZIA**; la lingua per ora è solo l'italiano);
   2. *Tastiera*: Italiano o English (US), con un campo per provarla;
   3. *Rete*: per ogni scheda trovata mostra "Connesso" con l'indirizzo DHCP,
      "Cerco la rete…" oppure "Nessuna risposta" con il pulsante **Riprova**
      (rifà il DHCP); una riga dice se *Internet funziona* o c'è la *Rete
      locale soltanto* (risolve `raw.githubusercontent.com`, da cui arriva
      l'indice degli aggiornamenti, e si connette alla porta 443). Senza
      schede: "Nessuna scheda di rete". Il Wi-Fi non c'è ancora e la pagina lo
      dice solo se non c'è un cavo collegato. Si può sempre continuare senza
      rete. L'indirizzo fisso non è supportato dallo stack di rete e non è
      offerto;
   4. *Il tuo account*: nome e password facoltativa con conferma (la stessa
      password del blocco schermo, salvata con salt e hash);
   5. *Nome del dispositivo*: proposto dal nome ("Anna-PC"), validato come
      nome host (lettere senza accenti, cifre, trattini, 1-63 caratteri); è il
      nome che vede la rete (opzione 12 del DHCP), i programmi Linux
      (`uname -n`, `/etc/hostname`, `/proc/sys/kernel/hostname`), *Informazioni
      su justOS* e la shell (`hostname`, `sysinfo`);
   6. *Data e ora*: l'ora del computer con frecce per correggerla (scrive
      l'orologio CMOS). justOS non ha ancora i fusi orari: l'orologio è l'ora
      locale;
   7. *Privacy e aggiornamenti*: aggiornamenti automatici delle app, suono
      all'avvio, widget sulla scrivania;
   8. *Sfondo*;
   9. *Tutto pronto*: riepilogo e **Inizia**.

   Si usa con il mouse o con la tastiera (Invio per andare avanti, Esc per
   tornare indietro, Tab o frecce tra i campi). Con le impostazioni di
   partenza basta Invio a ogni passo, scrivendo il nome al passo *Il tuo
   account*. Niente viene salvato prima dell'ultimo passo: se si spegne prima,
   la configurazione riparte da capo. Alla fine crea le cartelle della home
   (Documenti, Scaricati, Immagini, Musica, Video, Scrivania, Progetti).
   Per l'automazione, nella shell `setup skip` la segna come fatta (`setup`
   mostra lo stato).
3. **Avvii successivi**: dopo lo splash compare direttamente la scrivania.

Le scelte sono in `sys:/system/settings` (il nome del dispositivo come
`device-name=`, modificabile in *Impostazioni → Generale → Nome del
dispositivo*); *Impostazioni → Generale → Configurazione iniziale* la ripropone al prossimo avvio. Il CD live non
conserva nulla, quindi mostra la configurazione ogni volta.

## La scrivania

Presa a modello da macOS:

- **Niente barra in alto**: l'ora e la data fluttuano al centro, con le
  cifre in pixel morbidi (bianche o nere secondo lo sfondo, con una
  piccola ombra). Un clic apre il **centro notifiche** con il calendario
  del mese e le notifiche ricevute.
- **La barra dinamica**: un'unica superficie di vetro scuro in basso al
  centro dello schermo principale, che prende il posto del dock, dell'isola,
  del centro di controllo, di Applicazioni, della schermata di blocco e dei
  banner delle notifiche (vedi [La barra dinamica](#la-barra-dinamica)). A
  riposo è il dock: a sinistra il logo di justOS (le quattro forme) su un bottone
  scuro e tondo (un clic apre il launchpad, il tasto destro il menu di sistema:
  *Info su justOS*, *Impostazioni di sistema*, *Negozio*, *Monitor
  attività*, *Desktop e finestre*, *Schermata*, *Blocca schermo*,
  *Sospendi* quando il computer può, *Riavvia*, *Spegni*), poi le app tenute
  nella barra (File, Editor di testo, Note, Calendario, Foto, Musica,
  Calcolatrice, Negozio, Impostazioni), quelle aperte che non ci sono già e
  il Cestino; con una canzone in corso, la sua copertina e un equalizzatore;
  a destra lo stato (rete, volume e, sui portatili, un anello intorno con la
  carica della batteria). Un puntino sotto un'icona segna le app aperte;
  quella di un'app che parte **rimbalza**. Il tasto destro su un'icona apre
  il suo menu (*Apri* o *Mostra*, *Nuova finestra*, le sue finestre,
  *Rimuovi dal dock* / *Mantieni nel dock*, *Chiudi*; per il Cestino *Apri*
  e *Svuota cestino*). Le app tenute stanno nelle impostazioni (`dock`).
- **Centro di controllo** (clic sullo stato): sopra la barra una pillola con
  il nome dell'account e un pulsante con l'ingranaggio delle Impostazioni;
  nella barra i riquadri *Wi-Fi* e *Bluetooth* (viola quando sono collegati;
  la freccia apre la loro pagina con le reti o i dispositivi, l'interruttore
  e *Impostazioni Wi-Fi…*), *Non disturbare*, due cursori verticali per
  volume e luminosità (si trascinano o si gira la rotella), la canzone di
  Musica con riproduci e avanti, *Blocca*, *Riavvia*, *Spegni* e la batteria
  (o *Corrente* senza batteria). Esc o un clic fuori tornano indietro di un
  passo.
- **Widget** (tasto destro → *Mostra i widget*): saluto, calendario del
  mese, stato del sistema.
- **Launchpad** (il logo o Ctrl+Spazio): la barra diventa un campo di
  ricerca e sopra compare la griglia di tutte le app, comprese quelle
  installate dal Negozio, a pagine (pallini, frecce, rotella); si scrive e
  Invio apre la prima, Esc chiude. La ricerca è anche quella di **Spotlight**: sopra le app
  compaiono i **calcoli** (`12*3+4` → `= 40`, Invio lo copia), le
  **impostazioni** per parola («sfondo», «volume», «password», «processore»...)
  e i **file e le cartelle** della home per nome, che si aprono con l'app
  giusta. La home viene letta una volta sola all'apertura della ricerca.
  Da tre lettere in su si cerca anche **nel contenuto** dei file di testo
  (`txt`, `md`, `rs`, `c`, `h`, `py`, `json`, `csv`, `html`, `xml`,
  `conf`, `sh`, `log`...): i risultati arrivano sotto quelli per nome, nella
  sezione *Contenuto*, con la riga trovata e le parole cercate più chiare.
  La ricerca va avanti qualche millisecondo per fotogramma, così scrivere
  non aspetta mai: al più 200 file per ricerca, fino a 256 KiB l'uno, i più
  vicini alla home per primi, 3 risultati; i testi letti restano in memoria
  (fino a 4 MiB) finché la ricerca è aperta, così la lettera seguente non
  rilegge il disco. Maiuscole e minuscole, anche accentate, sono uguali.
- **Notifiche**: un'app installata, un timer scaduto, un file salvato, un
  programma che si è chiuso per un errore. Una mini pillola (l'icona
  dell'app e il titolo) esce da dietro la barra e si posa sopra di lei per
  4,6 secondi, poi ci rientra: la barra resta il dock e si può usare. Un
  clic sulla pillola la fa espandere: la barra prende il suo posto e
  diventa la notifica intera (icona, app, titolo, testo e una linea che si
  consuma), poi torna il dock; un altro clic la chiude subito. Se la barra
  apre altro (lanciatore, centro di controllo) la pillola rientra. Con *Non disturbare*
  acceso la barra mostra solo *Notifica silenziata*. Restano nel centro
  notifiche (clic sull'orologio).
- **Musica**: mentre c'è un brano la barra si sdoppia: dal suo lato destro
  scivola fuori una capsula di vetro con la copertina, l'equalizzatore e
  play/pausa, e la coppia resta al centro. Un clic sulla capsula apre il
  lettore, il pulsante mette in pausa o riprende.
- **Tasto destro** sulla scrivania: cambiare sfondo, mostrare o
  nascondere i widget, impostazioni dello schermo, informazioni.
- **Finestre**: una cornice di vetro scuro (lo sfondo sfocato sotto una
  tinta scura, una linea bianca sottile tutt'intorno e un riflesso lungo il
  bordo superiore) con il nome dell'app in alto a sinistra e, in alto a
  destra, in una pillola con un contorno sottile (come nella decorazione
  delle finestre di ArcBase), tre pulsanti tondi scuri con i simboli di
  Lucide: riduci, schermo intero e chiudi, sempre arancione (più scuro sotto
  il puntatore); il contenuto
  sta su un pannello arrotondato più scuro, con la barra laterale a parte
  nelle app che ne hanno una (gli angoli dove i due pannelli si toccano sono
  più stretti). La linea è una sola, quella della cornice: i pannelli non
  ne hanno. Le finestre dei programmi hanno gli stessi pannelli: un
  programma chiede la barra laterale con `WIN_SIDEBAR` (justScript lo fa
  per uno `split` di barra e contenuto). Si spostano trascinando la riga del titolo; il
  **doppio clic** la ingrandisce fino alla barra, che resta visibile (un
  altro doppio clic la riporta com'era). Si ridimensionano da tutti e
  quattro i lati e gli angoli (otto maniglie), fino a 460 × 320 al minimo.
  Ridotta, la finestra si piega a **genio** dentro la sua icona nella barra
  (450 ms) e ne riesce allo stesso modo. A **schermo intero** (il pulsante
  centrale o **F11**) la finestra prende tutto lo schermo e la barra si
  nasconde: torna portando il puntatore sul bordo in basso o premendo da
  solo il tasto logo; Esc o F11 escono. **Alt+Tab** passa alla finestra
  successiva, **Ctrl+Q** chiude quella in primo piano.
- **Dialoghi**, come in macOS e Windows: un dialogo che dice a quale
  finestra appartiene (un selettore di file o una domanda di un programma
  Linux, vedi [compat.md](compat.md)) si apre al centro di quella finestra
  e le resta sempre sopra. Portare davanti la finestra (clic, dock,
  Alt+Tab, vista d'insieme) porta davanti anche i suoi dialoghi, e il
  fuoco resta al dialogo; ridurla li riduce, riaprirla li riporta; spostarla
  su un altro desktop li porta con lei. Nella vista d'insieme un dialogo sta
  sopra il riquadro della sua finestra, e il menu del dock non lo elenca.
- **Snap**, come in Windows: una finestra trascinata sul bordo sinistro o
  destro occupa quella metà dello schermo, in un angolo un quarto, sul bordo
  in alto tutto lo schermo; mentre si trascina un riquadro chiaro mostra
  dove andrà.
  Da tastiera (finestre ridimensionabili) **Ctrl+Alt+←/→** per le metà,
  **Ctrl+Alt+U/I/J/K** per i quarti, **Ctrl+Alt+↑** ingrandisce e
  **Ctrl+Alt+↓** ripristina. Trascinata via, la finestra torna alla sua
  misura di prima.
- **Desktop virtuali e vista d'insieme**: **F3** (o **logo+Tab**, o
  *Desktop e finestre* nel menu del logo) mostra in alto i desktop e sotto
  le finestre di quello attuale affiancate; un clic su una finestra la porta
  davanti, trascinata su un desktop ci si sposta, trascinata sul **+** ne
  crea uno nuovo (fino a sei); la × su un desktop lo toglie e le sue
  finestre passano a quello prima. **Ctrl+Alt+PagSu/PagGiù** (o
  **logo+Ctrl+←/→**) passano al desktop accanto, **Ctrl+Alt+Maiusc+←/→**
  ci portano la finestra in primo piano (oltre l'ultimo ne crea uno). Con
  più desktop, dei pallini sotto l'ora dicono dove si è; il dock e Alt+Tab
  portano al desktop della finestra scelta.
- **Trascinare i file**: da File si trascinano uno o più file (Ctrl+clic e
  Maiusc+clic selezionano, Ctrl+A tutto) su una cartella, su una risorsa a
  sinistra, su una scheda o su un'altra finestra di File. Sullo stesso
  volume si spostano, tra volumi diversi si copiano; tenendo **Ctrl** (o
  Alt) si copia sempre e compare un **+** verde, con **Maiusc** si sposta
  sempre. Rilasciati sul Cestino del dock ci finiscono dentro; sull'icona di
  un'app (Editor, Foto, Musica, File) si aprono lì; sul
  Terminale ne scrivono il percorso; nell'Editor si aprono. Le app del
  Negozio che lo chiedono (Disegno) ricevono i file, solo in lettura.
- **Schermata**: il tasto **Stamp** (o *Schermata* nel menu del logo) salva
  lo schermo in `sys:/home/Immagini` come `Schermata <data> alle <ora>.qoi`,
  che Foto apre subito.
- **Blocco**: **Ctrl+Maiusc+L**, *Blocca schermo* nel menu del logo o *Blocca* nel
  centro di controllo nascondono le finestre: restano lo sfondo sfocato,
  l'ora grande con la data e la barra, che diventa il blocco con l'iniziale e
  il nome dell'account. Se la password è un **PIN** di 4-8 cifre compare un
  tastierino (anche con i tasti numerici; all'ultima cifra controlla da
  solo); altrimenti un campo per la password e Invio. Un errore scuote i
  pallini in rosso. Con una password (*Impostazioni → Blocco e password*)
  justOS si avvia bloccato, si blocca da solo dopo 2, 5 o 15 minuti senza
  usarlo e prima di ogni sospensione; senza password basta Invio. La
  password non è salvata in chiaro: nelle impostazioni c'è un sale casuale e
  20 000 passaggi di SHA-256 (`settings::check_password`).
- **Aggiornamenti**: con la rete, all'avvio e una volta al giorno justOS
  legge l'indice firmato degli aggiornamenti. Una versione nuova si
  scarica e si scrive nell'altro slot di sistema; con gli aggiornamenti
  automatici succede da sola, poi una notifica chiede di riavviare. In
  *Info sistema* il pulsante passa da *Cerca aggiornamenti* a *Installa*,
  *Scarico…*, *Installo…* e *Riavvia*. Accanto ci sono *Annulla* e *Torna a
  <versione precedente>*. Se la versione nuova non parte, justOS torna da
  solo alla precedente e lo dice. Una release su GitHub che l'indice non ha
  ancora è solo annunciata.

### Lo stile: just UI

L'aspetto di justOS è **just UI** (github.com/justapps-it/justUi): vetro
scuro, testo bianco, il bianco come colore di risalto (con il nero sopra),
pillole e il «gioco degli angoli». Il carattere è Google Sans Flex, i
simboli sono quelli di [Lucide](https://lucide.dev) (l'atlante
`sys:/system/gui/symbols.bin`, fatto da `tools/assets/gen_symbols.py`). I
componenti stanno nella libreria `justkit` (`system/libs/justkit`), la
stessa che disegna le finestre dei programmi justScript; il kernel la usa
con i suoi caratteri e i suoi simboli tramite `ui::kit()`, i programmi
tramite `justui::ui`.

- **Vetro** (`ui::glass`, la cornice delle finestre, la barra dinamica, i
  menu): lo sfondo sfocato sotto una tinta scura, una linea bianca sottile
  tutt'intorno e un riflesso lungo il bordo superiore, con un'ombra morbida.
  Il contenuto di una finestra sta su un pannello nero al 35 %.
- **Finestra divisa** (la SplitWindow di just UI): le finestre con una
  barra laterale (File, Impostazioni, Negozio, Note, i programmi justScript
  che la chiedono) sono due pannelli di vetro staccati da un piccolo
  spazio, la barra laterale con il titolo e il contenuto con i pulsanti.
  Angoli grandi verso l'esterno (26) e piccoli dove si guardano (10): con
  il gioco degli angoli sembrano ancora una finestra sola.
- **Righe e schede**: bianco al 3,5 % con una linea bianca all'8 %
  (`Kit::row_box`, `Kit::modular` per le schede che si sollevano sotto il
  puntatore). Le righe di un elenco si toccano quasi (4 unità) e si
  dividono gli angoli: 24 alle estremità, 6 dove due righe si incontrano
  (`justkit::corners`).
- **Il gioco degli angoli** (`justkit::group_corners`): nei gruppi di
  pulsanti (la barra laterale di File, Impostazioni e Negozio, i controlli
  segmentati) l'elemento scelto diventa una pillola bianca e gli angoli dei
  vicini si piegano verso di lui.
- **Controlli**: il pulsante principale è una pillola bianca con il testo
  nero, gli altri bianchi trasparenti con una linea sottile, quello
  pericoloso rosso tenue (`ui::button`, `button_danger`); l'interruttore ha
  la pista grigia con il pomello bianco quadrato e, acceso, la pista bianca
  con il pomello tondo scuro (`ui::toggle`); i cursori sono una barra
  bianca su una pista al 10 % (`ui::slider`); i campi sono neri trasparenti
  con il bordo che si schiarisce quando si scrive (`ui::text_field`,
  `search_field`). Poi i Tag, le StatusPill verdi, gli stati vuoti
  tratteggiati, gli avvisi.
- **Simboli a pixel morbidi**: le cifre dell'orologio e qualche disegno
  della scrivania sono ancora pixel morbidi (`ui::soft_pixels_at`,
  `Canvas::soft_grid`): ogni simbolo è poche righe di testo (`#` è una
  cella piena, `.` vuota), con gli angoli in fuori arrotondati di mezza
  cella e quelli in dentro raccordati.

### I colori

C'è una sola tavolozza (`ui::DARK`, la stessa in `justui::ui` per i
programmi): just UI non ha un tema chiaro. Le impostazioni scritte da
versioni vecchie con `theme=light` si leggono e basta. Ai programmi la
chiamata `THEME` risponde sempre «scuro» e ai programmi GTK il kernel dà il
tema `justOS` (vedi [compat.md](compat.md)).

I colori si leggono con le funzioni di `ui`: `ui::text()`, `text_dim()`,
`text_faint()`, `well()`, `pane()`, `line()`, `sheen()`, `sel()`,
`hover()`, `cell()`, `panel_top()`, `panel_bottom()`, `knob_grad()`,
`knob_glyph()`. Sono fissi `ui::ACCENT` (bianco) e `ui::INK` (il nero da
scriverci sopra), `RED`, `GREEN` e `WARNING` di stato e i colori dei
pulsanti pericolosi (`DANGER_FILL`, `DANGER_BORDER`, `DANGER_TEXT`). Su un
fondo bianco (il pulsante principale, la pillola scelta, un badge) il testo
va in `ui::INK`.

### Le Impostazioni

A sinistra una barra con la ricerca e dieci sezioni, un gruppo di pulsanti
just UI con il simbolo di Lucide di ognuna (la sezione aperta è la pillola
bianca): *Generale*, *Rete e Wi-Fi*, *Aspetto* (lo sfondo), *Schermo*,
*Suono*, *Bluetooth*, *Tastiera*, *Data e ora*, *Blocco e password*,
*Privacy*. A destra le **schede** (`Card`) della sezione, ognuna un elenco
di **righe** (`Row`) unite dagli angoli: un'etichetta, una riga di
spiegazione facoltativa e un controllo (`Ctl`) a destra, oppure sotto per
quelli larghi (sfondi, risoluzioni). Una riga che apre qualcosa (un
permesso, un risultato della ricerca) ha la freccia di just UI in fondo.
Le frecce su e giù cambiano sezione, Pag su e Pag giù scorrono.

La sezione *Privacy* ha una scheda con i permessi (fotocamera, microfono,
cartelle…): un clic apre l'elenco delle app che lo hanno chiesto, ognuna
con un interruttore. Sotto c'è una scheda per app, con un interruttore per
permesso e «Chiedi di nuovo», che dimentica le sue risposte. Le app del
Negozio installate compaiono con i permessi del manifest anche prima di
averli chiesti. La finestra della domanda è in `gui/apps/prompt.rs`.

La sezione *Bluetooth* ha l'adattatore con il suo interruttore, «Cerca»
(otto secondi, BR/EDR e LE insieme) e i dispositivi: quelli associati
con «Collega» o «Scollega» e «Dimentica», quelli trovati con «Associa».
Ogni azione va in un thread suo e la riga dice cosa sta facendo e come è
finita. Quando un'associazione ha bisogno dell'utente, da qualunque parte
sia partita (le Impostazioni, `bt pair`, un'app), si apre una finestra
come quella dei permessi (`gui/apps/btpair.rs`): il codice da confrontare
con «Associa» e «Annulla», il codice da scrivere sulla tastiera, o un
campo per quello che mostra il dispositivo.

La sezione *Data e ora* mostra l'ora, «Ora automatica» (l'ora dalla rete),
i fusi orari in una griglia di pulsanti e «Orologio del computer in UTC».
Il kernel tiene l'ora in UTC (`time::utc`) e la mostra nel fuso scelto
(`time::now`, `time::local`); i fusi sono regole POSIX con l'ora legale
(`tz.rs`, le stesse che legge glibc), senza file di zone nel kernel. L'ora
dalla rete viene da SNTP (`net/sntp.rs`: `pool.ntp.org`, poi Cloudflare e
Google) quando la rete si accende e poi ogni sei ore. L'orologio CMOS
tiene l'ora locale, come Windows: su un computer con tutti e due i sistemi
l'ora è la stessa; acceso l'interruttore, tiene l'UTC come Linux. I file
sono datati in UTC. Ai programmi Linux e Wine `/etc/localtime` dà il file
di tzdata del fuso (o uno fatto dalla regola, se manca), e il link porta
a `/usr/share/zoneinfo/<fuso>`, dove ICU legge il nome. Dalla shell:
`date`, `tz`, `tz list`, `tz set <fuso>`, `tz sync`, `tz test` (prove con
date vere di tzdata: ora legale di Roma, New York e Sydney, India, Cairo,
l'ora saltata).

La sezione *Rete e Wi-Fi* finisce con la scheda dell'**indirizzo IP**:
«Indirizzo automatico» acceso lo chiede al router (DHCP); spento, compaiono
tre campi, già riempiti con l'indirizzo in uso: indirizzo con il prefisso
(`192.168.1.50/24`), router e DNS (vuoto: il router). «Salva» controlla che
l'indirizzo sia di un computer e che il router stia nella stessa rete, poi
ogni scheda di rete, a filo o Wi-Fi, ricomincia con quell'indirizzo
(`net::set_manual`). Dalla shell: `net manual 192.168.1.50/24 192.168.1.1
[dns]`, `net auto`, `net test`.

La **ricerca** si apre scrivendo (Esc la chiude): ignora maiuscole e
accenti (`fold`), cerca nelle etichette delle righe e nei nomi delle
sezioni e mostra i risultati raggruppati per sezione. Le frecce scelgono un
risultato; Invio o un clic aprono la sezione e accendono per un momento la
riga trovata.

Per **aggiungere una riga** si modifica `Prefs::cards` in
`system/kernel/src/gui/apps/prefs.rs`: nella sezione giusta si aggiunge
`row("Etichetta", "Spiegazione", Ctl::…)` a una scheda (o una nuova
`card(vec![...])`). Va bene un controllo che già c'è (`Ctl::Info` per un
valore, `Ctl::Text` per una riga di testo, `Ctl::Themes`, `Ctl::Layout`…).
La ricerca la trova da sola, perché cerca nelle righe di `cards`. Un
controllo nuovo vuole una variante di `Ctl` e il suo disegno in
`draw_ctl`, la misura in `ctl_size`, le zone cliccabili in `parts` e
l'azione in `act`. Se cambia qualcosa dei colori, `act` restituisce
`Action::RedrawAll`. Una sezione nuova si aggiunge a `Section` e a
`SECTIONS` con nome, sfumatura e simbolo.

### La barra dinamica

La scrivania ha una sola superficie di sistema: la **barra dinamica**, in
basso al centro dello schermo principale, a 28 unità dal bordo. Non ci sono
altri pannelli: quando succede qualcosa la barra **cambia forma** (larghezza,
altezza e raggio degli angoli, 520 ms con un leggero rimbalzo) e il suo
contenuto si scambia (quello che esce sbiadisce in 200 ms e si rimpicciolisce
del 3%, quello che entra aspetta 80 ms e cresce fino alla misura piena).
Disegno e misure vengono da `docs/design/dynamic-bar/` (il documento e la
demo `reference/dynamic-bar-demo.html`, che vale dove i due non sono
d'accordo), con una scelta nostra: al posto del logo della demo ci sono il
marchio e la scritta di justOS.

| Stato | Forma (unità a 1440 × 1024) | Cosa mostra |
|---|---|---|
| a riposo | larga quanto serve × 68 | il dock (vedi [La scrivania](#la-scrivania)) |
| launchpad | 540 × 60 | la ricerca; sopra, la griglia delle app su un velo sfocato |
| blocco | 340 × 540, centrata sotto l'ora | iniziale, nome, PIN o password |
| centro di controllo | 712 × 316, con la pillola dell'account sopra | i riquadri; Wi-Fi e Bluetooth hanno una pagina loro (440 × 384) |
| volume, luminosità | 400 × 68, 1,6 s | il simbolo, la barra e il valore |
| notifica | 490 × 92, 4,6 s | l'icona e il nome dell'app, titolo, testo |
| non disturbare | 300 × 56, 1,6 s | *Notifica silenziata* |
| musica | 620 × 196 (clic sulla canzone nella barra) | copertina, titolo, artista, avanzamento trascinabile, casuale, indietro, riproduci, avanti, ripeti |
| spegnimento | 420 × 180, poi 72 × 72 e un punto di 14 | *Spegnere il computer?* con *Annulla* e *Spegni*; poi una rotellina, la barra che diventa scura e lo schermo nero |
| carica | 330 × 68, 2,6 s | *In carica* e la percentuale quando si attacca l'alimentatore |

Come si comporta:

- Gli stati e le forme sono in `system/libs/justshell/src/bar.rs` (`Bar`,
  `BarState`), con le prove sul computer di sviluppo (`make check`): le
  forme, le durate degli stati che tornano da soli al dock, i passaggi
  vietati (dal blocco si esce solo sbloccando), la barra nascosta a schermo
  intero. Il disegno e i clic sono in
  `system/kernel/src/gui/desktop/shell.rs`.
- Sotto il centro di controllo, la musica e lo spegnimento la scrivania si
  scurisce; il launchpad, il blocco e lo spegnimento nascondono le finestre.
- Il vetro: dove sotto c'è solo lo sfondo, la barra mostra lo sfondo sfocato
  con una tinta scura; dove passa sopra una finestra, che non ha una copia
  sfocata, diventa scura opaca (il colore rgba(18, 18, 22, 0,85) reso opaco). Non c'è
  un vero `backdrop-filter`.
- I dati sono veri: Wi-Fi (`net::wifi`: stato, reti, connessione a una rete
  aperta o già salvata), Bluetooth (`bt`: acceso o spento, dispositivi),
  batteria (`acpi::power`), volume e luminosità (gli stessi di tastiera e
  Impostazioni), la canzone dell'app Musica (titolo, artista, durata,
  comandi, attraverso `App::media`).
- Si ridisegna solo quando qualcosa si muove: a riposo nessun fotogramma.
  Quando un movimento finisce si disegna ancora un fotogramma completo, così
  anche un fotogramma lento (QEMU senza accelerazione) non lascia la barra a
  metà strada.
- Dalla shell `notify <titolo> <testo> [icona]` manda una notifica per
  provarla.
- Rispetto al dock di prima mancano le capsule dei programmi che si avviano
  e del timer (il programma che parte ha la sua icona che rimbalza, la sua
  nota arriva come notifica), i separatori e le etichette delle icone, e le
  impostazioni *Dock compatto* e *Ingrandimento icone*.

### Le animazioni

Tutto ciò che si muove segue il tempo, non i fotogrammi: su un computer lento
si vedono meno fotogrammi ma l'animazione dura uguale.

| Cosa | Animazione |
|---|---|
| finestra che si apre | cresce dal 86% e compare in dissolvenza |
| finestra che si chiude | si rimpicciolisce e svanisce |
| riduci / riapri | la finestra si piega a genio nella sua icona della barra e ne esce (450 ms) |
| ingrandisci / ripristina | la finestra si allarga fino alla barra (o a tutto lo schermo) e torna |
| launchpad | lo sfondo si sfoca sotto un velo, la barra diventa la ricerca |
| dock | rimbalzo dell'icona all'avvio di un'app |
| barra dinamica | cambia forma in 520 ms con un leggero rimbalzo, il contenuto si scambia in dissolvenza; a schermo intero scende sotto il bordo e risale |
| menu | si aprono in un attimo, dalla barra verso l'alto |
| notifiche | la barra diventa la notifica e poi torna il dock |
| vista d'insieme | le finestre scivolano dal loro posto alla griglia, i desktop scendono dall'alto |
| cambio di desktop | il nome del desktop e i suoi pallini al centro, per un attimo |
| spegnimento | lo schermo sfuma nel nero con il logo |

Una finestra in movimento viene disegnata una volta in un'immagine a parte
(con la sua trasparenza) e poi solo spostata, scalata e sfumata: l'app non
si ridisegna a ogni fotogramma.

### Fluidità e fotogrammi

Il ciclo dell'interfaccia (`Looper::run` in `system/kernel/src/gui/ui.rs`,
con il passo in `system/kernel/src/gui/pace.rs`) disegna solo la parte dello
schermo che è cambiata, e **al massimo un fotogramma per periodo**: mentre
qualcosa si muove (un'animazione, il puntatore) disegna al ritmo scelto,
puntatore compreso; quando niente si muove non disegna niente. Il tick del
sistema resta a 1 kHz: il ciclo dorme fino al millisecondo giusto, ma le
scadenze sono tenute in nanosecondi (`time::uptime_ns`), così in media i
fotogrammi arrivano al ritmo scelto (a 240 Hz uno ogni 4 o 5 ms).

A riposo il ciclo dorme. Lo svegliano subito il mouse e la tastiera
(`input::wake_gui`) e la finestra di un programma che manda un'immagine
nuova (`window::present`). Entro un millisecondo lo svegliano anche le
finestre dei programmi Linux che hanno disegnato (il compositor Wayland), il
testo nuovo del Terminale (che lo mostra al fotogramma successivo, non al
`Tick`), le finestre nuove e le richieste di altri thread (risoluzione,
dimensione dell'interfaccia, Impostazioni, programmi Windows pronti): chi ha
qualcosa da mostrare chiama `input::wake_gui_soon`, che è un solo flag senza
lock, e il timer di sistema sveglia il ciclo al tick successivo. Ogni 100 ms il ciclo
manda alle app il loro `Tick` e intanto dà un'occhiata a tutto il resto, come
rete di sicurezza: a scrivania ferma si sveglia una decina di volte al
secondo, non più 125.

*Impostazioni → Schermo → Fluidità* sceglie il ritmo massimo: *Automatica*,
*60 Hz*, *120 Hz*, *144 Hz*, *240 Hz*. *Automatica* sarebbe la frequenza
dello schermo, ma oggi nessun driver la conosce (l'interfaccia video non la
porta e nessuno legge l'EDID), quindi vale 60 Hz. La scelta resta nelle
impostazioni (`fluidity`).

Dal Terminale (o dalla console seriale) `fps` dice come è andato l'ultimo
secondo; `fps 240` (o `60`, `120`, `144`, `auto`) cambia anche il ritmo:

```
cap 240 Hz (chosen)
last second: 239 frames, 0.0 ms each on average, 0.1 ms at most; longest gap 5.0 ms
loop: 253 wake-ups in the last whole second
```

*frames* sono i fotogrammi mostrati (anche quelli in cui si è mosso solo il
puntatore), *each* quanto ci è voluto a disegnarli, *longest gap* la pausa
più lunga tra due, *wake-ups* quante volte il ciclo si è svegliato. In QEMU
senza KVM il numero di fotogrammi è limitato dal processore emulato:
spostare una finestra costa decine di millisecondi a fotogramma, il solo
puntatore quasi niente.

## Le app di sistema

| App | Cosa fa |
|---|---|
| File | sfoglia i volumi: risorse a sinistra, cartelle e file a destra; doppio clic apre una cartella o il file con l'app giusta; **schede** (Ctrl+T o il **+**, Ctrl+W chiude, Ctrl+Tab passa alla successiva, *Apri in una nuova scheda* sulle cartelle); tasto destro per aprire, rinominare (anche F2), spostare nel Cestino (Canc), creare una cartella; nel Cestino eliminare o svuotare; **selezione multipla** (Ctrl+clic, Maiusc+clic, Ctrl+A) e **trascinamento** tra cartelle, schede e finestre; le immagini (QOI, PNG, JPEG, GIF) mostrano la loro **miniatura** al posto dell'icona, fatta da un thread a parte (`gui/thumbs.rs`) mentre si guarda: prima quelle in vista, l'icona finché non è pronta e per sempre per i file oltre 20 MiB, le foto oltre 16 megapixel e quelli che non si leggono; le miniature (fino a 8 MiB) si ricordano per percorso, dimensione e data di modifica |
| Editor di testo | file di testo con selezione, copia e incolla, scorrimento; Nuovo, Apri, Salva (Ctrl+N, Ctrl+O, Ctrl+S) con la scelta del file (salvando, il nome arriva con «Senza titolo» già selezionato: si scrive il nome e l'estensione resta); alla chiusura salva da solo |
| Note | note in `sys:/home/Note`, la prima riga è il titolo, ricerca, si salvano mentre si scrive |
| Promemoria | cose da fare, spuntate con un clic (`sys:/home/Promemoria.txt`) |
| Calendario | un mese alla volta con le feste italiane (anche Pasqua e Pasquetta) e i propri eventi («9:30 Riunione»), salvati in `sys:/home/Calendario.txt` |
| Orologio | l'ora qui e in altre città, cronometro con i giri, timer che suona e avvisa |
| Calcolatrice | come quella di macOS, anche da tastiera; calcoli in virgola fissa con dodici decimali |
| Foto | le immagini di `Immagini` e gli sfondi, in miniatura e a tutto schermo |
| Musica | i file WAV di `Musica` e i suoni di sistema: riproduzione, pausa, brano precedente e successivo, barra di avanzamento, volume; tre brani di esempio |
| Anteprima | un'immagine sola (QOI, PNG, JPEG, GIF), aperta da File |
| Negozio | le app di `sys:/store` per categoria, con la loro pagina; installa, apre, rimuove |
| Impostazioni | otto sezioni con ricerca: nome e configurazione iniziale, tema e sfondo, risoluzione e dimensione dello schermo, volume e suono all'avvio, Bluetooth, tastiera, password e blocco, permessi delle app (vedi [Le Impostazioni](#le-impostazioni)) |
| Monitor attività | i programmi in esecuzione, il processore e la memoria nell'ultimo minuto; un programma si può terminare |
| Info sistema | panoramica, dispositivi con i loro driver, dischi con lo spazio libero |
| Terminale | la shell di justOS: l'unico posto dove si vedono le righe di comando; `help` elenca i comandi e `help <comando>` ne spiega uno, in italiano; i nomi dei comandi e le loro parole chiave (`drv list`, `sysupdate check`) restano in inglese |

## Il Negozio e le app installabili

Il Negozio installa programmi veri, separati dal sistema: ognuno gira in
modalità utente nel suo spazio di indirizzi e apre una finestra sulla
scrivania con le chiamate di sistema `WIN_*` (vedi
[programmi](programmi.md#programmi-con-una-finestra)). Ce ne sono sei:

| App | Categoria | |
|---|---|---|
| 2048 | Giochi | le tessere da unire, con animazioni e record |
| Campo minato | Giochi | tre livelli, bandierine con il tasto destro |
| Serpente | Giochi | sempre più veloce, record salvato |
| Sudoku | Giochi | partite sempre nuove con una sola soluzione, matita, errori in rosso |
| Tris | Giochi | contro il computer (in *Difficile* non perde mai) |
| Disegno | Creatività | matita, pennello, gomma, forme, secchiello, colori; salva in `Immagini` |

e due programmi per il Terminale, BusyBox e Lua (Linux). Ogni pacchetto è una
cartella `sys:/store/<id>` con il programma (`app`), l'icona (`icon.qoi`) e
una scheda (`info`: nome, categoria, descrizione, versione, tipo). Installare
copia questi file in `sys:/apps`; da lì le app compaiono in Applicazioni. Dal
Terminale: `install`, `install <nome>`, `uninstall <nome>`.

## Schermo e suono

Con un driver video (`bochsvga`, `vmsvga`, `virtiogpu`: le schede delle
macchine virtuali) *Impostazioni → Schermo* elenca le risoluzioni comuni
che lo schermo offre; un clic la cambia subito, e justOS la riprende a ogni
avvio. Senza driver resta la risoluzione scelta dal firmware. Dal
Terminale: `display` elenca, `display 1920x1080` cambia.

Sugli schermi ad alta densità l'interfaccia raddoppia: tutto è misurato in
*unità*, e da 2560×1440 in su (se restano almeno 800×600 unità) ogni unità
è di 2×2 pixel. Il testo non viene ingrandito ma disegnato da un secondo
atlante di glifi fatto al doppio della misura (`fonts@2x.bin`), le icone e
gli sfondi sono ridotti dagli originali grandi, il puntatore è ridisegnato
alla nuova misura: stessa disposizione, il doppio dei dettagli. *Impostazioni
→ Schermo* (quando lo schermo è abbastanza grande) sceglie tra *Auto*,
*100%* e *200%*; dal Terminale `display scale auto|1|2`. La scelta resta
nelle impostazioni.

### Più monitor

Con più monitor (oggi `virtiogpu`, in QEMU `-device
virtio-gpu-pci,max_outputs=2`) lo schermo è uno solo, diviso fra i monitor
messi uno accanto all'altro, tutti alla stessa risoluzione e alla stessa
scala (la risoluzione scelta è quella di ogni monitor). Uno è il
*principale*: lì stanno l'orologio e la barra dinamica, e lì si aprono il
launchpad, la vista d'insieme, le notifiche, i menu della barra e il centro
di controllo. Lo sfondo copre ogni monitor, scalato alla sua
misura; il blocco schermo li copre tutti (l'ora e l'account sul
principale).

Una finestra appartiene al monitor che ha il suo centro: lì si massimizza
(e a tutto schermo riempie quel monitor soltanto; la barra si nasconde solo
se il monitor è il principale), lì si aggancia a metà o a un quarto, e il
bordo fra due monitor non aggancia: il puntatore lo attraversa e la
finestra trascinata passa all'altro. Una finestra nuova si apre sul
monitor del puntatore, un dialogo su quello della sua finestra.

*Impostazioni → Schermo → Monitor* (solo con più monitor collegati) li
disegna come stanno, con lo sfondo e un numero, l'orologio e il dock sul
principale: un clic su un monitor lo rende principale, *Scambia* inverte
destra e sinistra, *Duplica* fa mostrare a tutti la stessa scrivania. Le
scelte restano nelle impostazioni (`monitors=`, `primary=`, `mirror=`).
Dal Terminale: `display` elenca i monitor, `display primary N`,
`display order N,N` e `display mirror on|off` (N è il numero
dell'uscita). Un monitor collegato o staccato mentre justOS gira fa
ridisporre lo schermo da sé: le finestre restano sul loro monitor, o vanno
sul più vicino se il loro se n'è andato.

Fino alla scrivania (avvio e configurazione iniziale) i monitor mostrano
tutti la stessa immagine. Wayland annuncia un `wl_output` per monitor, il
principale per primo.

Con una scheda audio (`hda`, `ac97`) la scrivania suona una breve melodia
quando compare (si può spegnere), il volume si regola dal centro di
controllo e dalle Impostazioni, e Musica e Orologio suonano. Dal Terminale:
`play file.wav`, `tone 440 500`, `volume 60`. Senza scheda audio il volume
nel centro di controllo è spento e grigio e non si sposta, l'altoparlante
nella barra è sbiadito e *Impostazioni → Suono* dice che manca la scheda.

## Com'è fatta

L'interfaccia è nel kernel, in `system/kernel/src/gui`; il disegno è una
libreria condivisa con i programmi, `system/libs/justgfx`. Niente librerie
esterne.

| File | Contenuto |
|---|---|
| `justgfx` (`gfx.rs`, `font.rs`, `qoi.rs`) | superfici e disegno: rettangoli arrotondati antialiasati, il riflesso sul bordo (`sheen_round`), i pixel morbidi (`soft_grid`), trasparenze (anche su livelli trasparenti), sfumature, ombre, sfocatura, linee, archi, ridimensionamento; il testo dall'atlante dei glifi; le immagini QOI (lettura e scrittura). Solo aritmetica intera |
| `text.rs`, `res.rs` | i caratteri e le icone di sistema, gli sfondi |
| `thumbs.rs` | le miniature delle immagini per File: un thread che legge a pezzi, decodifica e rimpicciolisce, una cache limitata in byte e in voci |
| `splash.rs`, `setup.rs`, `desktop.rs` | avvio, configurazione guidata, scrivania, finestre e animazioni; `desktop/shell.rs`: la barra dinamica |
| `wm.rs` | le finestre e l'interfaccia `App` delle app |
| `window.rs` | le finestre dei programmi in modalità utente |
| `ui.rs` | i colori di just UI, il vetro e le superfici, pixel morbidi, i componenti comuni (pulsanti, cursori, interruttori, campi, controlli segmentati) fatti con `justkit` (`ui::kit()`), i simboli di Lucide (`ui::symbol`), animazioni (`Anim`, curve di accelerazione), appunti, il ciclo degli eventi |
| `textarea.rs` | il testo su più righe di Editor, Note |
| `apps/` | le app di sistema |

Il disegno avviene in un buffer in memoria; sullo schermo si copia solo la
parte che cambia. Un'app può dire quale parte del suo contenuto è cambiata
(`App::changed`): il cursore che lampeggia nel Terminale o nell'Editor
ridisegna una cella, non la finestra, e l'output del Terminale solo le
righe nuove. Il puntatore è disegnato direttamente sullo schermo, così
muoverlo non ridisegna nulla. Una copia sfocata dello sfondo, calcolata una
volta sola, serve dietro Applicazioni, la vista d'insieme e il blocco. I clic del mouse vengono
messi in coda dal driver, così un clic rapido non si perde anche se la
scrivania sta disegnando un'animazione.

La console di testo continua a esistere: con la grafica attiva è una griglia di
80x25 caratteri che la finestra Terminale disegna, e la tastiera passa alla
shell solo quando il Terminale è in primo piano.

## Le risorse

Caratteri, icone, sfondi e suoni sono generati in fase di sviluppo da script
Python (`tools/assets/`) e salvati nel repository; per ricostruire justOS non
servono.

- `gen_fonts.py` → `system/kernel/assets/fonts.bin`: Inter e DejaVu Sans
  Mono (licenze in `system/kernel/assets/LICENSES.md`); una copia va in
  `sys:/system/fonts.bin` per i programmi. Con `--sharp` gli stessi
  caratteri al doppio della misura (`fonts@2x.bin.gz`, per gli schermi ad
  alta densità; i programmi lo trovano in `sys:/system/fonts@2x.bin`).
- `gen_pixicons.py` → `rootfs/system/gui/icons.qoi`: le icone di justOS,
  quasi cento. Quelle delle app, delle cartelle e dei file sono del tema
  **Ticly Sequoia** (il tema icone di ArcBase desktop), in
  `tools/assets/src/ticly-sequoia`: immagini di 256 pixel, quelle che il
  tema ha solo in SVG disegnate a 256 pixel con Chromium; lo script le
  ingrandisce un poco perché il corpo (l'80 % dell'immagine) riempia la
  cella come le altre. Il resto (Promemoria, i glifi di sistema, alcuni
  giochi del Negozio) è a pixel, su una griglia: app in un riquadro di
  20×20 celle con la sfumatura, glifi in 12×12, angoli esterni arrotondati
  di mezza cella e raccordi di 0,38 negli angoli interni (`pixgrid.py`),
  dagli SVG di `tools/assets/src/icone-justos` (letti cella per cella) o
  disegnati nello script come testo, un carattere per cella. Con `--store`
  le icone dei giochi del Negozio. Basta Pillow.
- `gen_symbols.py` → `rootfs/system/gui/symbols.bin`: i simboli di Lucide
  (i simboli di just UI) in un atlante come quello dei caratteri, a 20 e a 40
  pixel; i nomi sono quelli della tabella di justScript
  (`system/libs/arcc-core/src/ui/icons.rs`). Basta Pillow.
- `gen_pixel.py` → `rootfs/system/gui/wallpapers/pixel.qoi`: lo sfondo
  predefinito, le Dolomiti al tramonto in grandi pixel con il retino
  ordinato (Bayer) nei colori caldi di justOS; basta Pillow.
- `gen_wallpapers.py` → `rootfs/system/gui/wallpapers/`: due sfondi
  (Tramonto, Notte) dipinti con rumore e sfumature.
- `gen_sounds.py` → `rootfs/system/sounds/avvio.wav`, il suono d'avvio, e i
  tre brani di `rootfs/home/Musica`, composti e sintetizzati dallo script.

`make assets` li rigenera (servono Python 3, Pillow e numpy).

## Provarla

`make run` apre justOS in una finestra di QEMU. `make shots` avvia justOS senza
schermo, lo guida con mouse e tastiera (`scripts/gui-shots.py`, attraverso
QMP) lungo `scripts/gui/tour.txt` (i dieci passi della configurazione iniziale, ogni app, il Negozio che
installa e avvia un gioco) e salva le schermate in `build/shots/`; con
`SCREEN=1920x1080` le coordinate del giro si riferiscono a uno schermo di
quella misura. Con `HEADS=2` (e `-vga none -device
virtio-gpu-pci,max_outputs=2,id=gpu`) ogni schermata salva anche ogni
monitor a parte, e i passi `plug`/`unplug` collegano e staccano il secondo
monitor; `SCREEN` è allora tutto lo schermo (due 1280×800: `2560x800`).
