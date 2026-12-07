# The components of just UI (github.com/justapps-it/justUi) in justScript:
# buttons, ButtonGroup, ModularPanel, List rows, SettingRow, StatusPill,
# SearchBar, fields, alerts, metrics, the TabBar, the calendar and the
# SidePanel to edit a row.

let query = ""
let page = "Panoramica"
let notify = true
let backup = false
let name = "Ticly Drive"
let address = "drive.ticly.it"
let password = ""
let day = "2026-12-07"
let editing = false
let saved = 0

fn pick(p)
    page = p

fn edit()
    editing = true

fn close()
    editing = false

fn save()
    saved += 1
    editing = false

view
    window "Elementi" width: 1320, height: 940, gap: 22
        header "Elementi" description: "I componenti di just UI in justScript"
            button "Impostazioni" icon: "settings" -> pick("Impostazioni")
            button "Nuovo" icon: "plus", style: "primary" -> edit()

        row gap: 18, align: "start"
            column gap: 16, width: 380
                section "Bottoni"
                row gap: 10
                    button "Primario" style: "primary" -> pick("Primario")
                    button "Secondario" -> pick("Secondario")
                    button "Elimina" style: "danger", icon: "trash-2" -> pick("Elimina")
                row gap: 10
                    button "" icon: "search", tooltip: "Cerca" -> pick("Cerca")
                    button "Attivo" selected: true -> pick("Attivo")
                    tag "Consigliato"
                    tag "Piano Attivo" tone: "success"
                search query placeholder: "Cerca servizi, impostazioni…"
                input name text: "Nome", icon: "user", description: "Il nome che vedono gli altri"
                input password text: "Password", password: true
                divider "Oppure"
                row gap: 8
                    pill "2 Attive" active: true
                    pill "Inattiva"
                    pill "Beta" icon: "flask-conical"
                alert "Password errata: riprova."
                alert "Impostazioni salvate" tone: "success"
                progress 0.82 text: "Salute dell'account"

            column gap: 16, width: 420
                section "ButtonGroup"
                group direction: "row"
                    button "Panoramica" selected: page == "Panoramica" -> pick("Panoramica")
                    button "Sicurezza" selected: page == "Sicurezza" -> pick("Sicurezza")
                    button "Piani" selected: page == "Piani" -> pick("Piani")
                section "List" trailing: "{saved} salvataggi"
                list
                    item name icon: "cloud", description: address, trailing: "Modifica" -> edit()
                    item "Ticly Mail" icon: "mail", description: "mail.ticly.it", trailing: "Attivo", active: true
                    accordion "Calendario" icon: "calendar", trailing: "3 eventi"
                        check "Riunione di team, lunedì alle 10"
                        check "Revisione del progetto"
                        check "Pranzo" active: false
                    switch notify text: "Notifiche", description: "Avvisi sul desktop e via e-mail"
                    switch backup text: "Backup automatico"
                row gap: 16, align: "start"
                    card
                        metric "1.284" text: "Utenti", description: "+12% questo mese"
                    card style: "glass"
                        price "4,99 €" description: "/mese"
                        detail "Spazio" trailing: "2 TB"
                        detail "Dispositivi" trailing: "5"

            column gap: 16, stretch: true
                section "Account"
                user "Ada Lovelace" description: "ada@ticly.it" -> pick("Account")
                feature "Passkey FIDO2" icon: "fingerprint", description: "Accesso senza password"
                section "Calendario"
                calendar day
                empty "Nessun file" icon: "folder-open", description: "Trascina qui i file da caricare"

        tabs width: 420
            button "Home" icon: "house", selected: page == "Panoramica" -> pick("Panoramica")
            button "File" icon: "folder", selected: page == "File" -> pick("File")
            button "Account" icon: "circle-user", selected: page == "Account" -> pick("Account")

        fab "Nuovo" -> edit()

        panel "Modifica servizio" open: editing, icon: "pencil", description: "Ticly Drive" -> close()
            input name text: "Nome"
            input address text: "Indirizzo"
            switch notify text: "Notifiche"
            row
                button "Annulla" -> close()
                button "Salva" style: "primary" -> save()
