# Just Chords per justOS, in justScript.
#
# Cerca gli accordi di una canzone (con l'API di chords.justapps.it, la
# stessa dell'app web), li mostra sopra il testo, li traspone (tono e capo)
# e li scrive in C D E o in Do Re Mi. Le canzoni salvate e quelle incollate
# restano nella libreria, su questo computer.

import http
import json
import fs
import teoria

let API = "https://chords.justapps.it/api"
let CARTELLA = "sys:/home/.just"
let FILE_LIBRERIA = "sys:/home/.just/chords.json"
let ACCORDO = "#FF9A4D"
let SEZIONE = "#9AA6B2"

let pagina = "cerca"
let domanda = ""
let risultati = []
let errore = ""
let avviso = ""

# La canzone aperta: titolo, artista, fonte, testo (accordi sopra le parole).
let canzone = nil
let tono = 0
let capo = 0
let italiano = false
let grande = false
let righe = []

let libreria = []

let nuovo_titolo = ""
let nuovo_artista = ""
let nuovo_testo = ""

# ------------------------------------------------------------ libreria

fn carica()
    match fs.read(FILE_LIBRERIA)
        Ok(testo) =>
            match json.parse(testo)
                Ok(v) => libreria = v
                Err(e) => libreria = []
        Err(e) => libreria = []

fn salva_libreria()
    fs.mkdir(CARTELLA)
    match fs.write(FILE_LIBRERIA, json.stringify(libreria, 1))
        Ok(v) => avviso = ""
        Err(e) => avviso = "Non riesco a salvare la libreria: {e}"

fn indice_in_libreria(c)
    for i in 0..len(libreria)
        if libreria[i]["titolo"] == c["titolo"] and libreria[i]["artista"] == c["artista"]
            return i
    return -1

fn salvata()
    if canzone == nil
        return false
    return indice_in_libreria(canzone) >= 0

fn salva()
    if canzone == nil
        return
    let c = {"titolo": canzone["titolo"], "artista": canzone["artista"], "fonte": canzone["fonte"], "testo": canzone["testo"], "tono": tono, "capo": capo}
    let i = indice_in_libreria(canzone)
    if i >= 0
        libreria[i] = c
    else
        libreria.push(c)
    salva_libreria()
    avviso = "Salvata nella libreria"

fn togli()
    let i = indice_in_libreria(canzone)
    if i >= 0
        libreria = libreria.filter(|c| not (c["titolo"] == canzone["titolo"] and c["artista"] == canzone["artista"]))
        salva_libreria()
        avviso = "Tolta dalla libreria"

# ------------------------------------------------------------ rete

fn codifica(testo)
    let esadecimale = "0123456789ABCDEF"
    let fuori = ""
    for c in testo.chars()
        let n = ord(c)
        if (n >= 48 and n <= 57) or (n >= 65 and n <= 90) or (n >= 97 and n <= 122) or c == "-" or c == "_" or c == "." or c == "~"
            fuori += c
        else
            for b in utf8(n)
                fuori += "%" + esadecimale.slice(b / 16, b / 16 + 1) + esadecimale.slice(b % 16, b % 16 + 1)
    return fuori

fn utf8(n)
    if n < 128
        return [n]
    if n < 2048
        return [192 + n / 64, 128 + n % 64]
    if n < 65536
        return [224 + n / 4096, 128 + (n / 64) % 64, 128 + n % 64]
    return [240 + n / 262144, 128 + (n / 4096) % 64, 128 + (n / 64) % 64, 128 + n % 64]

fn chiedi(percorso)
    match http.get(API + percorso, {"Accept": "application/json"})
        Ok(r) =>
            if r["status"] != 200
                return Err("il server ha risposto {r["status"]}")
            return json.parse(r["body"])
        Err(e) =>
            if contains(e, "not allowed")
                return Err("l'app non ha il permesso di usare la rete")
            return Err("chords.justapps.it non risponde, controlla la connessione")

fn cerca()
    let q = domanda.trim()
    errore = ""
    avviso = ""
    pagina = "cerca"
    if q == ""
        risultati = []
        return
    match chiedi("/search?q=" + codifica(q))
        Ok(v) =>
            risultati = v["results"]
            if len(risultati) == 0
                errore = "Nessun risultato per «{q}»."
        Err(e) =>
            risultati = []
            errore = "Non riesco a cercare: {e}"

fn apri_risultato(r)
    errore = ""
    avviso = ""
    match chiedi("/song?url=" + codifica(r["url"]))
        Ok(v) =>
            let s = v["song"]
            mostra({"titolo": s["title"], "artista": s["artist"], "fonte": r["url"], "testo": s["text"]}, 0, capo_di(s))
        Err(e) => errore = "Non riesco ad aprire la canzone: {e}"

fn capo_di(s)
    match s.get("capo")
        Some(c) =>
            if c == nil
                return 0
            return c
        None => return 0

fn apri_salvata(c)
    errore = ""
    avviso = ""
    mostra(c, c["tono"], c["capo"])

fn mostra(c, t, k)
    canzone = c
    tono = t
    capo = k
    pagina = "canzone"
    ricalcola()

fn indietro()
    pagina = "cerca"
    avviso = ""

# ------------------------------------------------------------ foglio

fn ricalcola()
    if canzone == nil
        righe = []
        return
    righe = teoria.foglio(canzone["testo"], tono - capo, italiano)

fn su()
    tono = (tono + 1) % 12
    ricalcola()

fn giu()
    tono = (tono + 11) % 12
    ricalcola()

fn capo_su()
    if capo < 9
        capo += 1
        ricalcola()

fn capo_giu()
    if capo > 0
        capo -= 1
        ricalcola()

fn azzera_tono()
    tono = 0
    ricalcola()

fn azzera_capo()
    capo = 0
    ricalcola()

fn notazione()
    italiano = not italiano
    ricalcola()

fn ingrandisci()
    grande = not grande

fn nome_tono()
    if tono == 0
        return "Originale"
    if tono <= 6
        return "+{tono}"
    return "{tono - 12}"

fn colore(r)
    if r[0] == "accordi"
        return ACCORDO
    if r[0] == "sezione"
        return SEZIONE
    return "#FFFFFF"

fn peso(r)
    if r[0] == "testo"
        return "regular"
    return "bold"

fn misura()
    if grande
        return 18
    return 14

# ------------------------------------------------------------ incolla

fn vai(p)
    pagina = p
    errore = ""
    avviso = ""

fn importa()
    if nuovo_testo.trim() == ""
        errore = "Incolla il testo con gli accordi."
        return
    let titolo = nuovo_titolo.trim()
    if titolo == ""
        titolo = "Senza titolo"
    let c = {"titolo": titolo, "artista": nuovo_artista.trim(), "fonte": "", "testo": nuovo_testo, "tono": 0, "capo": 0}
    libreria.push(c)
    salva_libreria()
    nuovo_titolo = ""
    nuovo_artista = ""
    nuovo_testo = ""
    mostra(c, 0, 0)

fn fonte(r)
    let s = r["source"]
    if s == "ug"
        return "Ultimate Guitar"
    if s == "aes"
        return "Accordi e Spartiti"
    return s

fn voto(r)
    match r.get("rating")
        Some(v) =>
            if v == nil
                return ""
            return "★ {v}"
        None => return ""

carica()

view
    window "Just Chords" width: 980, height: 660, accent: "#FF9A4D"
        split
            column width: 240, gap: 10
                search domanda placeholder: "Titolo o artista"
                button "Cerca" icon: "search", style: "primary", stretch: true -> cerca()
                group
                    button "Risultati" icon: "list-music", selected: pagina == "cerca" -> vai("cerca")
                    button "Incolla" icon: "clipboard-paste", selected: pagina == "incolla" -> vai("incolla")
                section "Libreria" trailing: "{len(libreria)}"
                if len(libreria) == 0
                    label "Le canzoni che salvi restano qui." color: "#888888", size: 12
                scroll height: 400
                    group
                        for c in libreria
                            item c["titolo"] icon: "music", description: c["artista"] -> apri_salvata(c)
            column gap: 14
                if pagina == "cerca"
                    header "Cerca accordi" description: "Ultimate Guitar e Accordi e Spartiti"
                    if errore != ""
                        alert errore tone: "warning"
                    if len(risultati) == 0 and errore == ""
                        empty "Cerca una canzone" icon: "guitar", description: "Scrivi il titolo o l'artista a sinistra e premi Cerca"
                    scroll height: 520
                        list
                            for r in risultati
                                item r["title"] icon: "music-2", description: "{r["artist"]} · {fonte(r)}", trailing: voto(r) -> apri_risultato(r)
                if pagina == "incolla"
                    header "Incolla una canzone" description: "Accordi sopra le parole, come nei siti di accordi"
                    if errore != ""
                        alert errore tone: "warning"
                    input nuovo_titolo text: "Titolo", placeholder: "Wonderwall"
                    input nuovo_artista text: "Artista", placeholder: "Oasis"
                    input nuovo_testo text: "Testo e accordi", lines: 12, placeholder: "Gli accordi su una riga, le parole sotto"
                    row
                        spacer
                        button "Salva nella libreria" icon: "save", style: "primary" -> importa()
                if pagina == "canzone" and canzone != nil
                    header canzone["titolo"] description: canzone["artista"] -> indietro()
                        if salvata()
                            button "Salvata" icon: "bookmark-check" -> togli()
                        else
                            button "Salva" icon: "bookmark" -> salva()
                    row gap: 10
                        group direction: "row"
                            button "" icon: "minus" -> giu()
                            button "Tono {nome_tono()}" tooltip: "Torna al tono originale" -> azzera_tono()
                            button "" icon: "plus" -> su()
                        group direction: "row"
                            button "" icon: "minus" -> capo_giu()
                            button "Capo {capo}" tooltip: "Senza capo" -> azzera_capo()
                            button "" icon: "plus" -> capo_su()
                        spacer
                        button "Do Re Mi" selected: italiano -> notazione()
                        button "" icon: "a-large-small", selected: grande -> ingrandisci()
                    if avviso != ""
                        alert avviso tone: "success"
                    scroll height: 470
                        column gap: 2
                            for r in righe
                                if r[0] == "vuota"
                                    spacer 10
                                else
                                    label r[1] mono: true, wrap: false, color: colore(r), weight: peso(r), size: misura()
