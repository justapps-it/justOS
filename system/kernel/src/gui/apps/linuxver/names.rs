//! Whether a Windows installer is a given program's, from its file name
//! ("gimp-3.0.4-setup.exe", "Audacity 3.7 Installer.msi").

use alloc::string::String;

/// Words that make it something else than the program itself.
const OTHERS: [&str; 10] = ["help", "plugin", "plug-in", "addon", "add-on", "server", "driver", "sdk", "theme", "langpack"];

/// Whether `file` installs (or is) the program called `name`. A number at
/// the end of the name is its version ("MuseScore 3") and has to be the
/// installer's too: a newer Windows version is not given up for an older one.
pub fn is_for(file: &str, name: &str) -> bool {
    let file = file.to_ascii_lowercase();
    let Some((stem, ext)) = file.rsplit_once('.') else { return false };
    if !matches!(ext, "exe" | "msi" | "msix" | "appx" | "msixbundle" | "appxbundle") {
        return false;
    }
    let name = name.to_ascii_lowercase();
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
    let version: String = name[base.len()..].trim().chars().take_while(char::is_ascii_digit).collect();
    let mut wanted = base.chars().filter(|c| c.is_ascii_alphanumeric()).peekable();
    if wanted.peek().is_none() {
        return false;
    }
    // The name first, whatever separates its words ("OBS-Studio", "OBS Studio").
    let mut rest = stem;
    for w in wanted {
        rest = rest.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
        match rest.strip_prefix(w) {
            Some(r) => rest = r,
            None => return false,
        }
    }
    // Then the end of the word, not a longer one.
    let own = |r: &str| ["setup", "install", "win", "portable", "x64", "x86", "v"].iter().any(|w| r.starts_with(w));
    if rest.starts_with(|c: char| c.is_ascii_alphabetic()) && !own(rest) {
        return false;
    }
    if OTHERS.iter().any(|w| rest.contains(w)) {
        return false;
    }
    let digits = |s: &str| s.contains(|c: char| c.is_ascii_digit());
    if !version.is_empty() {
        let first = rest.trim_start_matches(|c: char| !c.is_ascii_digit());
        let major: String = first.chars().take_while(char::is_ascii_digit).collect();
        if major != version {
            return false;
        }
    }
    // A bare "gimp.exe" is a program someone unpacked, not an installer.
    ext != "exe" || digits(rest) || ["setup", "install", "win"].iter().any(|w| rest.contains(w))
}

#[cfg(test)]
mod tests {
    use super::is_for;

    #[test]
    fn installers_of_the_program() {
        for (file, name) in [
            ("gimp-3.0.4-setup.exe", "GIMP"),
            ("audacity-win-3.7.3-64bit.exe", "Audacity"),
            ("Inkscape-1.4.2_2025-05-13_f4327f4-x64.msi", "Inkscape"),
            ("Thunderbird Setup 140.5.0.exe", "Thunderbird"),
            ("Firefox Installer.exe", "Firefox"),
            ("FileZilla_3.69.1_win64-setup.exe", "FileZilla"),
            ("blender-5.2.0-windows-x64.msi", "Blender"),
            ("xournalpp-1.2.7-windows-setup-x86_64.exe", "Xournalpp"),
            ("OBS-Studio-31.0.3-Windows-x64-Installer.exe", "OBS Studio"),
            ("MuseScore-3.6.2.548021803-x86_64.msi", "MuseScore 3"),
            ("DB.Browser.for.SQLite-v3.13.1-win64.msi", "DB Browser for SQLite"),
            ("StrawberrySetup-1.2.13-msvc-x64.exe", "Strawberry"),
            ("Nextcloud-3.17.2-x64.msi", "Nextcloud"),
            ("RawTherapee_5.11_win64_release.exe", "RawTherapee"),
            ("Meld-3.22.2-mingw.msi", "Meld"),
            ("scummvm-2.9.1-win32-x86_64.exe", "ScummVM"),
            ("pdfarranger-1.12.1-windows-installer.msi", "PDF Arranger"),
            ("stellarium-25.3-qt6-win64.exe", "Stellarium"),
            ("mumble_client-1.5.857.x64.msi", "Mumble"),
            ("OpenSCAD-2021.01-x86-64-Installer.exe", "OpenSCAD"),
            ("lmms-1.2.2-win64.exe", "LMMS"),
            ("FreeCAD_1.0.2-conda-Windows-x86_64-installer-1.exe", "FreeCAD"),
            ("gnucash-5.13-1.setup.exe", "GnuCash"),
            ("digiKam-8.7.0-Qt6-Win64.exe", "digiKam"),
            ("BleachBit-5.0.0-setup.exe", "BleachBit"),
            ("smplayer-24.5.0-x64-qt6.exe", "SMPlayer"),
            ("codeblocks-25.03mingw-setup.exe", "Code::Blocks"),
            ("texstudio-4.8.7-win-qt6-signed.exe", "TeXstudio"),
            ("Sigil-2.4.2-Windows-x64-Setup.exe", "Sigil"),
            ("HomeBank-5.8.6-setup.exe", "HomeBank"),
            ("qalculate-5.5.1-x64.msi", "Qalculate!"),
            ("Avogadro2-1.100.0-win64.exe", "Avogadro"),
            ("supertuxkart-1.4-installer-x86_64.exe", "SuperTuxKart"),
            ("wesnoth-1.18.5-win64.exe", "Wesnoth"),
        ] {
            assert!(is_for(file, name), "{file} is {name}'s");
        }
    }

    #[test]
    fn other_files() {
        for (file, name) in [
            ("gimp.exe", "GIMP"),
            ("gimp-help-3-en-setup.exe", "GIMP"),
            ("gimpshop-2.2-setup.exe", "GIMP"),
            ("FileZilla_Server_1.10.3_win64-setup.exe", "FileZilla"),
            ("MuseScore-Studio-4.5.2.251141401-x86_64.msi", "MuseScore 3"),
            ("LibreOffice_25.8.3_Win_x86-64.msi", "LibreOffice Writer"),
            ("gimp-3.0.4.zip", "GIMP"),
            ("setup.exe", "GIMP"),
            ("setup.exe", ""),
            ("setup.exe", "3"),
        ] {
            assert!(!is_for(file, name), "{file} is not {name}'s");
        }
    }
}
