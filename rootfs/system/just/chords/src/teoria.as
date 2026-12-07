# teoria.as — gli accordi di Just Chords: riconoscerli (C D E o Do Re Mi),
# trasporli e scriverli, e il foglio di una canzone riga per riga.

let DIESIS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
let BEMOLLE = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"]
let IT_DIESIS = ["Do", "Do#", "Re", "Re#", "Mi", "Fa", "Fa#", "Sol", "Sol#", "La", "La#", "Si"]
let IT_BEMOLLE = ["Do", "Reb", "Re", "Mib", "Mi", "Fa", "Solb", "Sol", "Lab", "La", "Sib", "Si"]
# Senza alterazioni nell'originale: i nomi più comuni dei tasti neri.
let MISTO = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
let IT_MISTO = ["Do", "Do#", "Re", "Mib", "Mi", "Fa", "Fa#", "Sol", "Lab", "La", "Sib", "Si"]
let LETTERE = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11, "H": 11}
let SOLFEGGIO = [["Sol", 7], ["SOL", 7], ["Do", 0], ["DO", 0], ["Re", 2], ["RE", 2], ["Mi", 4], ["MI", 4], ["Fa", 5], ["FA", 5], ["La", 9], ["LA", 9], ["Si", 11], ["SI", 11]]
# Quello che può seguire la radice: qualità, numeri, alterazioni.
let PEZZI = ["maj", "Maj", "MAJ", "min", "dim", "aug", "sus", "add", "alt", "mi", "no", "m", "M", "°", "ø", "Δ", "+", "-", "#", "b", "(", ")", ",", "*", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]
let IGNORA = ["x2", "x3", "x4", "2x", "3x", "4x", "%", "-", "--", "/", "N.C.", "NC", "n.c.", "...", "→", ">"]

fn modulo(n)
    return ((n % 12) + 12) % 12

# La radice all'inizio di `s`: [classe di altezza, il resto], o nil.
fn radice(s)
    let pc = -1
    let resto = ""
    for v in SOLFEGGIO
        if pc < 0 and s.starts_with(v[0])
            pc = v[1]
            resto = s.slice(len(v[0]))
    if pc < 0
        if s == ""
            return nil
        let l = s.slice(0, 1)
        match LETTERE.get(l)
            Some(p) =>
                pc = p
                resto = s.slice(1)
            None => return nil
    if resto.starts_with("#") or resto.starts_with("♯")
        pc += 1
        resto = resto.slice(1)
    else
        if resto.starts_with("b") or resto.starts_with("♭")
            pc -= 1
            resto = resto.slice(1)
    return [modulo(pc), resto]

fn suffisso_valido(s)
    let resto = s
    let giri = 0
    while resto != "" and giri < 20
        giri += 1
        let preso = false
        for p in PEZZI
            if not preso and resto.starts_with(p)
                resto = resto.slice(len(p))
                preso = true
        if not preso
            return false
    return resto == ""

fn pulisci(t)
    let s = t
    while s.starts_with("(") or s.starts_with("[")
        s = s.slice(1)
    while s.ends_with(")") or s.ends_with("]") or s.ends_with(",") or s.ends_with(".")
        s = s.slice(0, len(s) - 1)
    return s

# Un accordo: {"radice", "suffisso", "basso" (o -1), "alterazione"}, o nil.
fn accordo(simbolo)
    let s = simbolo.trim()
    if s == "" or len(s) > 16
        return nil
    let r = radice(s)
    if r == nil
        return nil
    let resto = r[1]
    let basso = -1
    match index_of(resto, "/")
        Some(i) =>
            let b = radice(resto.slice(i + 1))
            if b != nil and b[1] == ""
                basso = b[0]
                resto = resto.slice(0, i)
        None => basso = -1
    if not suffisso_valido(resto)
        return nil
    # Do Re Mi: "LAm", "RE-" e "SOL7" hanno la qualità italiana.
    let suffisso = resto
    if suffisso.starts_with("-")
        suffisso = "m" + suffisso.slice(1)
    let alterazione = "nessuna"
    if contains(s.slice(1, 4), "#")
        alterazione = "diesis"
    if contains(s.slice(1, 3), "b")
        alterazione = "bemolle"
    return {"radice": r[0], "suffisso": suffisso, "basso": basso, "alterazione": alterazione}

fn e_accordo(s)
    return accordo(pulisci(s)) != nil

fn nota(pc, italiano, alterazione)
    let tabella = MISTO
    if italiano
        tabella = IT_MISTO
    if alterazione == "bemolle"
        tabella = BEMOLLE
        if italiano
            tabella = IT_BEMOLLE
    if alterazione == "diesis"
        tabella = DIESIS
        if italiano
            tabella = IT_DIESIS
    return tabella[modulo(pc)]

fn scrivi(c, salto, italiano)
    let fuori = nota(c["radice"] + salto, italiano, c["alterazione"]) + c["suffisso"]
    if c["basso"] >= 0
        fuori += "/" + nota(c["basso"] + salto, italiano, c["alterazione"])
    return fuori

# Le parole di una riga, con la colonna dove comincia ciascuna.
fn parole(riga)
    let fuori = []
    let parola = ""
    let inizio = 0
    let i = 0
    for c in riga.chars()
        if c == " " or c == "|"
            if parola != ""
                fuori.push([inizio, parola])
                parola = ""
        else
            if parola == ""
                inizio = i
            parola += c
        i += 1
    if parola != ""
        fuori.push([inizio, parola])
    return fuori

fn minuscola_italiana(t)
    for n in ["do", "re", "mi", "fa", "sol", "la", "si"]
        if t.starts_with(n)
            return true
    return false

# Una riga di soli accordi (e segni di battuta o di ripetizione)?
fn riga_di_accordi(riga)
    let n = 0
    for p in parole(riga)
        let t = p[1]
        if not contains(IGNORA, t)
            if minuscola_italiana(t) or not e_accordo(t)
                return false
            n += 1
    return n > 0

# La riga di accordi trasposta di `salto` semitoni: ogni accordo resta
# sopra la sua sillaba (o subito dopo il precedente, se è più lungo).
fn trasponi_riga(riga, salto, italiano)
    let fuori = ""
    for p in parole(riga)
        let t = p[1]
        let nuovo = t
        let pulito = pulisci(t)
        let c = accordo(pulito)
        if c != nil
            let prima = t.slice(0, index_of(t, pulito).unwrap_or(0))
            let dopo = t.slice(len(prima) + len(pulito))
            nuovo = prima + scrivi(c, salto, italiano) + dopo
        let colonna = p[0]
        if len(fuori) > 0 and colonna < len(fuori) + 1
            colonna = len(fuori) + 1
        fuori = fuori.pad_end(colonna) + nuovo
    return fuori

fn sezione(t)
    if t.starts_with("[") and t.ends_with("]")
        let dentro = t.slice(1, len(t) - 1)
        if not e_accordo(dentro)
            return dentro
    return ""

# Il foglio: una lista di [tipo, testo], dove il tipo è "accordi",
# "testo", "sezione" o "vuota".
fn foglio(testo, salto, italiano)
    let t = testo.replace("\r", "").replace("\t", "    ")
    for marca in ["[ch]", "[/ch]", "[tab]", "[/tab]"]
        t = t.replace(marca, "")
    let fuori = []
    for riga in t.lines()
        let r = riga.trim_end()
        let pulita = r.trim()
        if pulita == ""
            if len(fuori) > 0 and fuori[len(fuori) - 1][0] != "vuota"
                fuori.push(["vuota", ""])
        else
            let s = sezione(pulita)
            if s != ""
                fuori.push(["sezione", s])
            else
                if riga_di_accordi(r)
                    fuori.push(["accordi", trasponi_riga(r, salto, italiano)])
                else
                    fuori.push(["testo", r])
    return fuori
