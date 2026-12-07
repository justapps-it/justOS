# ricette.as — un ricettario fatto come le app di sistema di justOS.
#
# Uno `split` di due parti: a sinistra la barra laterale (la ricerca, le
# categorie in un gruppo di pulsanti), a destra il contenuto. Su justOS le
# due parti stanno sui pannelli della finestra, come in File e Impostazioni.

struct Ricetta
    nome
    categoria
    minuti
    preferita = false

let ricette = [
    Ricetta("Pasta al pomodoro", "primi", 20, true),
    Ricetta("Risotto ai funghi", "primi", 35),
    Ricetta("Lasagne", "primi", 90),
    Ricetta("Pollo al limone", "secondi", 40),
    Ricetta("Frittata di zucchine", "secondi", 25, true),
    Ricetta("Tiramisù", "dolci", 30, true),
    Ricetta("Crostata di frutta", "dolci", 60),
]
let categorie = [["tutte", "Tutte", "book-open"], ["primi", "Primi", "soup"], ["secondi", "Secondi", "drumstick"], ["dolci", "Dolci", "cake-slice"], ["preferite", "Preferite", "heart"]]
let scelta = "tutte"
let cerca = ""

fn mostra(r)
    if cerca != "" and not contains(r.nome.lower(), cerca.lower())
        return false
    if scelta == "tutte"
        return true
    if scelta == "preferite"
        return r.preferita
    return r.categoria == scelta

fn scegli(c)
    scelta = c

fn titolo()
    for c in categorie
        if c[0] == scelta
            return c[1]
    return "Ricette"

fn quante()
    return len(ricette.filter(|r| mostra(r)))

fn cambia(i)
    ricette[i].preferita = not ricette[i].preferita

fn stella(r)
    if r.preferita
        return "Preferita"
    return ""

view
    window "Ricette" width: 860, height: 560
        split
            column width: 220, gap: 10
                search cerca placeholder: "Cerca"
                section "Categorie"
                group
                    for c in categorie
                        button c[1] icon: c[2], selected: scelta == c[0] -> scegli(c[0])
            column gap: 14
                header titolo() description: "{quante()} ricette"
                if quante() == 0
                    empty "Nessuna ricetta" icon: "search-x", description: "Prova con un'altra parola"
                group
                    for i in 0..len(ricette)
                        if mostra(ricette[i])
                            item ricette[i].nome icon: "chef-hat", description: "{ricette[i].minuti} minuti", trailing: stella(ricette[i]), active: ricette[i].preferita -> cambia(i)
