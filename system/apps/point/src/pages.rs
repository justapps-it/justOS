//! Point's own pages, in HTML as any other, and the reader view.

use crate::net::host;
use crate::store::{Place, Store};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use justjson::Value;
use justlang::tr;
use justpage::{Dom, NodeId};

/// Where the links of Point's own pages lead: only they may use them.
pub const OWN: &str = "http://point/";

/// just UI: the rows of a list are boxes of their own, round where the list
/// ends; titles of sections in small capitals; the square knob that turns.
const LOOK: &str = "<style>:root{color-scheme:light dark;--bg:#f4f4f6;--box:#00000007;--over:#0000000e;--edge:#0000000f;--ink:#1d1d1f;--dim:#6e6e73;--track:#00000024;--on:#1d1d1f;--knob:#fff}\
@media(prefers-color-scheme:dark){:root{--bg:#15161c;--box:#ffffff09;--over:#ffffff12;--edge:#ffffff14;--ink:#fff;--dim:#8f8f96;--track:#ffffff24;--on:#fff;--knob:#111}}\
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.4 system-ui}main{max-width:1300px;margin:0;padding:26px 28px 48px}\
a{color:inherit;text-decoration:none}h1{font-size:28px;font-weight:600;margin:0 0 4px}.lead{color:var(--dim);margin:0 0 8px}\
h2{font-size:11px;letter-spacing:1px;text-transform:uppercase;color:var(--dim);margin:28px 2px 12px;font-weight:600}\
.t,.u{display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}.t{font-size:16px;font-weight:600}.u{color:var(--dim);font-size:13px;margin-top:2px}\
.row{display:flex;align-items:center;gap:16px;min-height:66px;padding:12px 22px;margin-bottom:4px;background:var(--box);border:1px solid var(--edge);border-radius:6px}\
.row:first-child{border-top-left-radius:24px;border-top-right-radius:24px}.row:last-child{border-bottom-left-radius:24px;border-bottom-right-radius:24px}\
.row:hover{background:var(--over)}.g{flex:1;min-width:0}.x{color:var(--dim);padding:5px 11px;border-radius:17px}.x:hover{background:var(--over);color:var(--ink)}\
.i{flex:none;width:20px;height:20px;color:var(--dim)}\
.sw{width:54px;height:34px;border-radius:17px;background:var(--track);position:relative;flex:none}.sw i{position:absolute;left:5px;top:5px;width:24px;height:24px;border-radius:8px;background:#fff}\
.on{background:var(--on)}.on i{left:25px;border-radius:12px;background:var(--knob)}\
.b{display:inline-block;background:var(--over);border:1px solid var(--edge);border-radius:20px;padding:9px 20px;margin:0 6px 8px 0;font-size:14px;font-weight:500}.b:hover{background:var(--track)}</style>";

/// The system's symbols a list has: the star and the clock.
const STAR: &str = "<svg class=i viewBox=\"0 0 24 24\" fill=none stroke=currentColor stroke-width=2 stroke-linejoin=round><path d=\"M12 2.5l2.9 6.1 6.6.9-4.8 4.6 1.2 6.6L12 17.5l-5.9 3.2 1.2-6.6L2.5 9.5l6.6-.9z\"/></svg>";
const CLOCK: &str = "<svg class=i viewBox=\"0 0 24 24\" fill=none stroke=currentColor stroke-width=2 stroke-linecap=round stroke-linejoin=round><circle cx=12 cy=12 r=9.5 /><path d=\"M12 6.5v6l4 2\"/></svg>";

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn whole(title: &str, body: &str) -> String {
    format!("<!doctype html><title>{}</title>{LOOK}<main>{body}</main>", escape(&tr(title)))
}

pub fn start(store: &Store, before: &[Place]) -> String {
    let mut b = format!("<h1>{}</h1><p class=lead>{}</p>", tr("Inizio"), tr("Il web, leggero: la pubblicità è bloccata prima di arrivare."));
    if !before.is_empty() {
        b.push_str(&format!("<p><a class=b href=\"{OWN}reopen\">{} ({})</a></p>", tr("Riapri le schede dell'ultima volta"), before.len()));
    }
    if !store.bookmarks.is_empty() {
        b.push_str(&format!("<h2>{}</h2>{}", tr("Segnalibri"), rows(&store.bookmarks, STAR, "")));
    }
    // One place for each site.
    let mut seen: Vec<&str> = Vec::new();
    let recent: Vec<Place> = store.history.iter().filter(|p| !store.marked(&p.url) && !seen.contains(&host(&p.url)) && { seen.push(host(&p.url)); true }).take(8).cloned().collect();
    if !recent.is_empty() {
        b.push_str(&format!("<h2>{}</h2>{}", tr("Recenti"), rows(&recent, CLOCK, "")));
    }
    if store.bookmarks.is_empty() && recent.is_empty() {
        b.push_str(&format!("<p class=lead>{}</p>", tr("Scrivi un indirizzo o qualcosa da cercare.")));
    }
    whole("Nuova scheda", &b)
}

fn rows(all: &[Place], symbol: &str, gone: &str) -> String {
    let mut out = String::from("<div class=list>");
    for (i, p) in all.iter().enumerate() {
        let x = if gone.is_empty() { String::new() } else { format!("<a class=x href=\"{OWN}{gone}/{i}\">✕</a>") };
        out.push_str(&format!("<div class=row>{symbol}<a class=g href=\"{0}\"><span class=t>{1}</span><span class=u>{0}</span></a>{x}</div>", escape(&p.url), escape(if p.title.is_empty() { &p.url } else { &p.title })));
    }
    out + "</div>"
}

pub fn history(store: &Store) -> String {
    let b = if store.history.is_empty() { tr("Nessuna pagina visitata.").to_string() } else { format!("<p><a class=b href=\"{OWN}clear\">{}</a></p>{}", tr("Cancella la cronologia"), rows(&store.history, CLOCK, "")) };
    whole("Cronologia", &format!("<h1>{}</h1>{b}", tr("Cronologia")))
}

pub fn bookmarks(store: &Store) -> String {
    let b = if store.bookmarks.is_empty() { tr("Nessun segnalibro: la stella accanto all'indirizzo ne aggiunge uno.").to_string() } else { rows(&store.bookmarks, STAR, "unmark") };
    whole("Segnalibri", &format!("<h1>{}</h1>{b}", tr("Segnalibri")))
}

pub fn settings(store: &Store) -> String {
    let row = |what: &str, on: bool, name: &str, about: &str| {
        format!("<a class=row href=\"{OWN}{what}\"><span class=g><span class=t>{}</span><span class=u>{}</span></span><span class=\"sw{}\"><i></i></span></a>", escape(&tr(name)), escape(&tr(about)), if on { " on" } else { "" })
    };
    let mut b = format!("<h1>{}</h1><h2>{}</h2><div class=list>", tr("Impostazioni di Point"), tr("Schede"));
    b.push_str(&row("tabs", store.side && store.tabs_on_top, "Schede in alto", "Nella riga del titolo, e non nella barra laterale"));
    b.push_str(&format!("</div><h2>{}</h2><div class=list>", tr("Pagine")));
    b.push_str(&row("javascript", store.javascript, "JavaScript", "Senza, le pagine sono più leggere ma molte non funzionano"));
    b.push_str(&format!("</div><h2>{}</h2><div class=list>", tr("Estensioni")));
    for (i, e) in store.extensions.iter().enumerate() {
        b.push_str(&row(&format!("extension/{i}"), e.on, if i == 0 { "Blocco della pubblicità" } else { &e.name }, &e.about));
    }
    b.push_str(&format!("</div><h2>{}</h2><a class=b href=\"{OWN}forget\">{}</a><a class=b href=\"{OWN}clear\">{}</a>", tr("Dati"), tr("Cancella cookie, dati dei siti e cache"), tr("Cancella la cronologia")));
    b.push_str(&format!("<p class=u style=\"white-space:normal\">{}</p>", tr("Come Point si presenta ai siti (justOS, Windows, Mac, Linux o Android) si sceglie nelle Impostazioni del sistema.")));
    whole("Impostazioni", &b)
}

/// Why a page is not there; after a new line, what the system said.
pub fn error(url: &str, why: &str) -> String {
    let (why, said) = why.split_once('\n').unwrap_or((why, ""));
    whole("Pagina non aperta", &format!("<h1>{}</h1><p>{}</p><p class=u>{}</p><p class=u>{}</p><p><a class=b href=\"{}\">{}</a></p>", tr("La pagina non si apre"), escape(&tr(why)), escape(said), escape(url), escape(url), tr("Riprova")))
}

/// Something that is not a page.
pub fn offer(url: &str, name: &str) -> String {
    whole(name, &format!("<h1>{}</h1><p class=u>{}</p><p><a class=b href=\"{OWN}save\">{}</a></p>", escape(name), escape(url), tr("Scarica")))
}

/// A picture or a text by itself.
pub fn bare(name: &str, kind: &str, url: &str, text: &str) -> String {
    let title = escape(name);
    if kind.starts_with("image/") {
        return format!("<title>{title}</title><body style=\"margin:0;background:#222;text-align:center\"><img src=\"{}\" style=\"max-width:100%\">", escape(url));
    }
    format!("<title>{title}</title><meta name=color-scheme content=\"light dark\"><style>@media(prefers-color-scheme:dark){{body{{background:#1c1c1e;color:#eee}}}}</style><pre style=\"white-space:pre-wrap\">{}</pre>", escape(text))
}

// ------------------------------------------------------------------ reader

/// Text in paragraphs right under an element or a little deeper.
fn weight(d: &Dom, n: NodeId) -> usize {
    let mut all = 0;
    for &k in &d.node(n).kids {
        all += match d.tag(k) {
            "p" | "pre" | "blockquote" | "li" => d.text(k).trim().len(),
            "div" | "section" | "span" => {
                d.node(k).kids.iter().filter(|g| d.tag(**g) == "p").map(|g| d.text(*g).trim().len()).sum::<usize>() / 2
            }
            _ => 0,
        };
    }
    all
}

fn best(d: &Dom, n: NodeId, top: &mut (usize, NodeId)) {
    let bonus = if matches!(d.tag(n), "article" | "main") || d.get(n, "role") == Some("main") { 200 } else { 0 };
    let w = weight(d, n);
    if w > 0 && w + bonus > top.0 {
        *top = (w + bonus, n);
    }
    for &k in &d.node(n).kids {
        if !matches!(d.tag(k), "nav" | "aside" | "footer" | "script" | "style" | "form") {
            best(d, k, top);
        }
    }
}

fn copied(d: &Dom, n: NodeId, base: &str) -> Vec<Value> {
    let tag = d.tag(n);
    if tag.is_empty() {
        return Vec::from([Value::string(&d.text(n))]);
    }
    let kids = |d: &Dom| d.node(n).kids.iter().flat_map(|k| copied(d, *k, base)).collect::<Vec<_>>();
    match tag {
        "script" | "style" | "nav" | "aside" | "footer" | "form" | "button" | "input" | "select" | "textarea" | "svg" | "iframe" | "noscript" | "template" | "dialog" | "video" | "audio" => Vec::new(),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "ul" | "ol" | "li" | "pre" | "code" | "blockquote" | "a" | "img" | "strong" | "b" | "em" | "i" | "figure" | "figcaption" | "table" | "tbody" | "thead" | "tr" | "td" | "th" | "br" | "hr" | "sup" | "sub" | "dl" | "dt" | "dd" => {
            let mut attrs = Vec::new();
            for name in ["href", "src", "alt"] {
                if let Some(v) = d.get(n, name).or_else(|| if name == "src" { d.get(n, "data-src") } else { None }) {
                    attrs.push((String::from(name), Value::string(&if name == "alt" { v.to_string() } else { justpage::absolute(base, v) })));
                }
            }
            Vec::from([Value::Arr(Vec::from([Value::string(tag), Value::Obj(attrs), Value::Arr(kids(d)), Value::Num(f64::from(d.node(n).key))]))])
        }
        "div" | "section" | "article" | "main" | "header" if d.node(n).kids.iter().any(|k| d.tag(*k).is_empty() && !d.text(*k).trim().is_empty()) => {
            Vec::from([Value::Arr(Vec::from([Value::string("div"), Value::Obj(Vec::new()), Value::Arr(kids(d)), Value::Num(0.0)]))])
        }
        _ => kids(d),
    }
}

/// The text of a page and little else; `None` when it has none to speak of.
pub fn reader(d: &Dom, root: NodeId, base: &str, title: &str) -> Option<Value> {
    let mut top = (0, root);
    best(d, root, &mut top);
    if top.0 < 300 {
        return None;
    }
    let css = "body{margin:0;background:#fbfaf7;color:#222;font:19px/1.65 Georgia,serif}main{max-width:700px;margin:0 auto;padding:40px 24px 80px}h1{font-size:34px;line-height:1.2}img{max-width:100%;height:auto;border-radius:8px}a{color:#2060c0}pre{background:#0000000d;padding:14px;border-radius:10px;overflow:auto;font-size:15px}figure{margin:1em 0}figcaption{font-size:15px;opacity:.7}@media(prefers-color-scheme:dark){body{background:#1c1c1e;color:#ddd}a{color:#7ab0ff}pre{background:#ffffff14}}";
    let el = |tag: &str, kids: Vec<Value>| Value::Arr(Vec::from([Value::string(tag), Value::Obj(Vec::new()), Value::Arr(kids), Value::Num(0.0)]));
    let mut inside = copied(d, top.1, base);
    if !d.node(top.1).kids.iter().any(|k| d.tag(*k) == "h1") {
        inside.insert(0, el("h1", Vec::from([Value::string(title)])));
    }
    Some(Value::Arr(Vec::from([el("html", Vec::from([el("head", Vec::from([el("style", Vec::from([Value::string(css)]))])), el("body", Vec::from([el("main", inside)]))]))])))
}
