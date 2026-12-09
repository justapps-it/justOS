//! Finding files by name, as File's search does: what was typed against a
//! file's name, with a score to put the best first and the letters that
//! matched, to show them brighter.
//!
//! Upper and lower case are the same, and so are accented letters and the
//! plain ones ("citta" finds "Città"). Every word typed must be in the name,
//! in any order ("fattura marzo" finds "Marzo - fattura.pdf"). A word is
//! found, best first: as the whole name, as the name without its
//! extension, at the start of the name, at the start of one of its words
//! ("rel" in "nuova_relazione", "Pdf" in "file.pdf", "Mese" in
//! "fatturaMese"), anywhere in it, as the first letters of its words ("fdm"
//! for "fattura-di-marzo"), as letters in order close together ("ftra" in
//! "fattura") and, from five letters on, with a letter wrong, missing, one
//! too many or two swapped ("relazoine" finds "relazione").

use alloc::vec::Vec;

/// A query: its words, folded (lower case, no accents). A part in quotes
/// is one word, spaces and all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub words: Vec<Vec<char>>,
    /// The whole query folded, for a bonus when the name has it as typed.
    pub phrase: Vec<char>,
}

impl Query {
    pub fn parse(s: &str) -> Query {
        let mut words = Vec::new();
        let mut quoted = false;
        let mut cur = Vec::new();
        for c in s.chars() {
            if c == '"' {
                quoted = !quoted;
                if !quoted && !cur.is_empty() {
                    words.push(core::mem::take(&mut cur));
                }
                continue;
            }
            if c.is_whitespace() && !quoted {
                if !cur.is_empty() {
                    words.push(core::mem::take(&mut cur));
                }
                continue;
            }
            cur.push(fold_char(c));
        }
        if !cur.is_empty() {
            words.push(cur);
        }
        // "foto" and "fot": the longer one says all.
        let mut kept: Vec<Vec<char>> = Vec::new();
        for w in words {
            if kept.iter().any(|k| contains(k, &w)) {
                continue;
            }
            kept.retain(|k| !contains(&w, k));
            kept.push(w);
        }
        let phrase = s.trim().chars().filter(|c| *c != '"').map(fold_char).collect();
        Query { words: kept, phrase }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

fn contains(hay: &[char], needle: &[char]) -> bool {
    find(hay, needle, 0).is_some()
}

/// A name that matched: how well (higher is better) and its letters that
/// matched, as byte ranges of the name, in order, not overlapping.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub score: i32,
    pub marks: Vec<(usize, usize)>,
}

/// One letter compared: lower case, without accents.
pub fn fold_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'a',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        c if c.is_ascii() => c.to_ascii_lowercase(),
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

/// A name ready to be compared many times: its letters as written and
/// folded (one for one), and where its words start.
#[derive(Clone, Debug)]
pub struct Name {
    chars: Vec<char>,
    folded: Vec<char>,
    starts: Vec<bool>,
    /// Where the extension's dot is ("relazione.pdf": 9), if there is one.
    dot: Option<usize>,
}

impl Name {
    pub fn new(name: &str) -> Name {
        let chars: Vec<char> = name.chars().collect();
        let folded = chars.iter().map(|&c| fold_char(c)).collect();
        let starts = (0..chars.len())
            .map(|i| {
                if i == 0 {
                    return true;
                }
                let (p, c) = (chars[i - 1], chars[i]);
                (!p.is_alphanumeric() && c.is_alphanumeric())
                    || (p.is_lowercase() && c.is_uppercase())
                    || (p.is_alphabetic() && c.is_numeric())
                    || (p.is_numeric() && c.is_alphabetic())
            })
            .collect();
        // A dot at the start ("".bashrc") is no extension.
        let dot = chars.iter().rposition(|&c| c == '.').filter(|&i| i > 0 && i + 1 < chars.len());
        Name { chars, folded, starts, dot }
    }

    /// The char range `a..b` as a byte range of the name.
    fn bytes(&self, a: usize, b: usize) -> (usize, usize) {
        let at = |i: usize| self.chars[..i].iter().map(|c| c.len_utf8()).sum::<usize>();
        (at(a), at(b))
    }
}

/// How `name` matches the query, if every word is in it.
pub fn score(name: &Name, q: &Query) -> Option<Match> {
    if q.words.is_empty() {
        return None;
    }
    let mut total = 0;
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for w in &q.words {
        let (s, m) = word(name, w)?;
        total += s;
        marks.extend(m);
    }
    // Typed as it is in the name: a little better.
    if q.words.len() > 1 && contains(&name.folded, &q.phrase) {
        total += 150;
    }
    // Shorter names first among equals: less in them that was not asked.
    total -= (name.chars.len() as i32).min(80) / 4;
    marks.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (a, b) in marks {
        match merged.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    Some(Match { score: total, marks: merged.into_iter().map(|(a, b)| name.bytes(a, b)).collect() })
}

/// One word in a name: its score and the char ranges it took.
fn word(n: &Name, w: &[char]) -> Option<(i32, Vec<(usize, usize)>)> {
    let len = n.folded.len();
    if w.is_empty() || len == 0 {
        return None;
    }
    // How much of the name the word is: up to 100 more.
    let cover = |k: usize| (k * 100 / len) as i32;
    if n.folded == w {
        return Some((1000, alloc::vec![(0, len)]));
    }
    if let Some(d) = n.dot {
        if n.folded[..d] == *w {
            return Some((950, alloc::vec![(0, d)]));
        }
    }
    if n.folded.starts_with(w) {
        return Some((800 + cover(w.len()), alloc::vec![(0, w.len())]));
    }
    // At the start of one of its words: the extension's a little less.
    let mut at = 0;
    let mut inside = None;
    while let Some(i) = find(&n.folded, w, at) {
        if n.starts[i] {
            let ext = n.dot.is_some_and(|d| i > d);
            return Some((if ext { 560 } else { 600 } + cover(w.len()), alloc::vec![(i, i + w.len())]));
        }
        inside.get_or_insert(i);
        at = i + 1;
    }
    if let Some(i) = inside {
        return Some((400 + cover(w.len()), alloc::vec![(i, i + w.len())]));
    }
    if w.len() >= 2 {
        if let Some(m) = initials(n, w) {
            return Some((300, m));
        }
    }
    if w.len() >= 3 {
        if let Some((span, m)) = in_order(n, w) {
            // Letters close together are better than far apart.
            let tight = (w.len() * 100 / span) as i32;
            if span <= w.len() * 2 {
                return Some((100 + tight, m));
            }
        }
    }
    if w.len() >= 5 {
        if let Some(m) = typo(n, w) {
            return Some((150, alloc::vec![m]));
        }
    }
    None
}

/// Where `needle` is in `hay` from `from` on.
fn find(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

/// The word's letters as the first letters of the name's words, in order
/// (each may take a few letters of its word: "fatmar" in "fattura marzo").
fn initials(n: &Name, w: &[char]) -> Option<Vec<(usize, usize)>> {
    let starts: Vec<usize> = (0..n.folded.len()).filter(|&i| n.starts[i] && n.folded[i].is_alphanumeric()).collect();
    if starts.len() < 2 {
        return None;
    }
    // Simple: one letter per word, each in order.
    let mut marks = Vec::new();
    let mut k = 0;
    for &s in &starts {
        if k < w.len() && n.folded[s] == w[k] {
            // As many letters of this word as go on matching.
            let mut e = s + 1;
            k += 1;
            while k < w.len() && e < n.folded.len() && !n.starts[e] && n.folded[e] == w[k] {
                e += 1;
                k += 1;
            }
            marks.push((s, e));
        }
    }
    (k == w.len() && marks.len() >= 2).then_some(marks)
}

/// The word's letters in order anywhere in the name: how many letters from
/// the first to the last, and where they are. The tightest place wins.
fn in_order(n: &Name, w: &[char]) -> Option<(usize, Vec<(usize, usize)>)> {
    let mut best: Option<(usize, Vec<usize>)> = None;
    for start in (0..n.folded.len()).filter(|&i| n.folded[i] == w[0]) {
        let mut at = alloc::vec![start];
        let mut j = start + 1;
        for &c in &w[1..] {
            while j < n.folded.len() && n.folded[j] != c {
                j += 1;
            }
            if j == n.folded.len() {
                break;
            }
            at.push(j);
            j += 1;
        }
        if at.len() < w.len() {
            break;
        }
        let span = at[at.len() - 1] - at[0] + 1;
        if best.as_ref().is_none_or(|(s, _)| span < *s) {
            best = Some((span, at));
        }
    }
    let (span, at) = best?;
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for i in at {
        match marks.last_mut() {
            Some(last) if last.1 == i => last.1 = i + 1,
            _ => marks.push((i, i + 1)),
        }
    }
    Some((span, marks))
}

/// A word of the name (or its start) one slip from `w`: a letter wrong,
/// missing, one too many or two swapped; two slips from eight letters on.
fn typo(n: &Name, w: &[char]) -> Option<(usize, usize)> {
    let most = if w.len() >= 8 { 2 } else { 1 };
    let words = (0..n.folded.len()).filter(|&i| n.starts[i]).map(|s| {
        let e = (s + 1..n.folded.len()).find(|&i| n.starts[i] || !n.folded[i].is_alphanumeric()).unwrap_or(n.folded.len());
        (s, e)
    });
    for (s, e) in words {
        let token = &n.folded[s..e];
        // The whole word, or as much of its start as was typed.
        for cut in [token.len(), w.len(), w.len() + 1, w.len().saturating_sub(1)] {
            if cut < 3 || cut > token.len() {
                continue;
            }
            if distance(&token[..cut], w) <= most {
                return Some((s, s + cut));
            }
        }
    }
    None
}

/// Optimal string alignment distance: edits, a swap of two letters
/// counting one.
fn distance(a: &[char], b: &[char]) -> usize {
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > 2 {
        return 3;
    }
    let mut d = alloc::vec![alloc::vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// What kind of thing a file is, for the search's filter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Any,
    Folder,
    Document,
    Image,
    Audio,
    Video,
    Archive,
    Code,
}

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::Any, Kind::Folder, Kind::Document, Kind::Image, Kind::Audio, Kind::Video, Kind::Archive, Kind::Code];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Any => "Tutti i tipi",
            Kind::Folder => "Cartelle",
            Kind::Document => "Documenti",
            Kind::Image => "Immagini",
            Kind::Audio => "Musica",
            Kind::Video => "Video",
            Kind::Archive => "Archivi",
            Kind::Code => "Codice",
        }
    }

    /// Its symbol (a name of lucide.dev).
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Any => "files",
            Kind::Folder => "folder",
            Kind::Document => "file-text",
            Kind::Image => "image",
            Kind::Audio => "music",
            Kind::Video => "film",
            Kind::Archive => "archive",
            Kind::Code => "code",
        }
    }

    /// The kind of a file or folder by its name.
    pub fn of(name: &str, dir: bool) -> Kind {
        if dir {
            return Kind::Folder;
        }
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "pdf" | "txt" | "md" | "markdown" | "rtf" | "odt" | "ods" | "odp" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx"
            | "csv" | "tsv" | "epub" | "tex" | "pages" | "numbers" | "key" => Kind::Document,
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "qoi" | "webp" | "svg" | "tif" | "tiff" | "heic" | "ico" | "psd" | "xcf" => {
                Kind::Image
            }
            "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "opus" | "wma" | "mid" | "midi" => Kind::Audio,
            "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" | "wmv" | "mpg" | "mpeg" | "ogv" => Kind::Video,
            "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" | "jdp" | "deb" | "rpm" | "iso" | "dmg" | "justapp" => {
                Kind::Archive
            }
            "rs" | "c" | "h" | "cc" | "cpp" | "hpp" | "py" | "js" | "ts" | "jsx" | "tsx" | "java" | "kt" | "go" | "rb" | "php" | "sh"
            | "bash" | "as" | "arcs" | "toml" | "json" | "yaml" | "yml" | "xml" | "html" | "htm" | "css" | "scss" | "lua" | "swift"
            | "cs" | "sql" | "ini" | "conf" | "cfg" | "mk" | "cmake" | "gradle" => Kind::Code,
            _ => Kind::Any,
        }
    }

    /// Does a thing of kind `k` pass this filter?
    pub fn admits(self, k: Kind) -> bool {
        self == Kind::Any || self == k
    }
}

/// Ordering results: the better match first; among equals the nearer one
/// (fewer folders down), the newer, then by name.
pub fn order(a: (i32, usize, u64, &str), b: (i32, usize, u64, &str)) -> core::cmp::Ordering {
    b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)).then_with(|| a.3.to_lowercase().cmp(&b.3.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    fn m(name: &str, q: &str) -> Option<Match> {
        score(&Name::new(name), &Query::parse(q))
    }

    fn s(name: &str, q: &str) -> i32 {
        m(name, q).map_or(i32::MIN, |m| m.score)
    }

    fn marked(name: &str, q: &str) -> Vec<String> {
        m(name, q).unwrap().marks.iter().map(|&(a, b)| String::from(&name[a..b])).collect()
    }

    #[test]
    fn case_and_accents_do_not_matter() {
        assert!(m("Città di mare.jpg", "citta").is_some());
        assert!(m("RELAZIONE.pdf", "relazione").is_some());
        assert!(m("perché.txt", "PERCHE").is_some());
        assert_eq!(marked("Città di mare.jpg", "citta"), ["Città"]);
    }

    #[test]
    fn every_word_in_any_order() {
        assert!(m("Marzo - fattura.pdf", "fattura marzo").is_some());
        assert!(m("Marzo - fattura.pdf", "fattura aprile").is_none());
        assert_eq!(marked("Marzo - fattura.pdf", "fattura marzo"), ["Marzo", "fattura"]);
        // In quotes: as typed.
        assert!(m("fattura di marzo.pdf", "\"fattura di\"").is_some());
        assert!(m("di fattura marzo.pdf", "\"fattura di\"").is_none());
    }

    #[test]
    fn better_matches_first() {
        let q = "relazione";
        let whole = s("relazione", q);
        let stem = s("relazione.pdf", q);
        let prefix = s("relazione finale.pdf", q);
        let word = s("nuova relazione.pdf", q);
        let inside = s("correlazione.pdf", q);
        assert!(whole > stem && stem > prefix && prefix > word && word > inside, "{whole} {stem} {prefix} {word} {inside}");
        // Words start at separators, at capitals and at digits.
        assert!(s("fatturaMese.ods", "mese") > s("trimestre.ods", "mese"));
        assert!(s("foto2024.png", "2024") > s("x12024.png", "2024"));
        // The extension.
        assert!(m("contratto.pdf", "pdf").is_some());
        assert_eq!(marked("contratto.pdf", "pdf"), ["pdf"]);
    }

    #[test]
    fn initials_letters_in_order_and_slips() {
        assert_eq!(marked("fattura-di-marzo.pdf", "fdm"), ["f", "d", "m"]);
        assert!(m("fattura.pdf", "ftra").is_some());
        // As the starts of words ("tra" is one); too far apart, no match.
        assert!(m("fiore bianco tra i rami.txt", "ftra").is_some());
        assert!(m("farfalle nella terra rossa.txt", "ftra").is_none());
        // A letter swapped, missing, wrong or one too many.
        assert!(m("relazione.pdf", "relazoine").is_some());
        assert!(m("relazione.pdf", "relazine").is_some());
        assert!(m("relazione.pdf", "relaziome").is_some());
        assert!(m("relazione.pdf", "rellazione").is_some());
        assert!(m("relazione.pdf", "relazime").is_some());
        assert!(m("relazione.pdf", "rel4z10ne").is_none());
        // Short words are not guessed.
        assert!(m("casa.txt", "cosa").is_none());
        // A slip is worse than the word itself.
        assert!(s("relazione.pdf", "relazione") > s("relazione.pdf", "relazoine"));
    }

    #[test]
    fn queries() {
        let q = Query::parse("  Foto   fot  \"Città vecchia\" ");
        assert_eq!(q.words.len(), 2);
        assert_eq!(q.words[0], "foto".chars().collect::<Vec<_>>());
        assert_eq!(q.words[1], "citta vecchia".chars().collect::<Vec<_>>());
        assert!(Query::parse("   ").is_empty());
    }

    #[test]
    fn kinds() {
        assert_eq!(Kind::of("a.PDF", false), Kind::Document);
        assert_eq!(Kind::of("a.jpeg", false), Kind::Image);
        assert_eq!(Kind::of("Foto", true), Kind::Folder);
        assert_eq!(Kind::of("song.flac", false), Kind::Audio);
        assert_eq!(Kind::of("x.mkv", false), Kind::Video);
        assert_eq!(Kind::of("b.tar.gz", false), Kind::Archive);
        assert_eq!(Kind::of("main.rs", false), Kind::Code);
        assert!(Kind::Any.admits(Kind::Image) && !Kind::Folder.admits(Kind::Image));
    }

    #[test]
    fn the_order() {
        use core::cmp::Ordering::*;
        assert_eq!(order((900, 3, 0, "a"), (800, 0, 9, "b")), Less);
        assert_eq!(order((800, 1, 0, "a"), (800, 3, 0, "b")), Less);
        assert_eq!(order((800, 1, 5, "a"), (800, 1, 9, "b")), Greater);
        assert_eq!(order((800, 1, 5, "Alfa"), (800, 1, 5, "beta")), Less);
    }
}
