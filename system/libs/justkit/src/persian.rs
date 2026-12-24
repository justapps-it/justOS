//! The letters of Persian and Arabic, for all text: `persian.bin` and
//! `persian@2x.bin` in `sys:/system/gui` (made by
//! `tools/assets/gen_fonts.py --persian`), gzipped font atlases with the
//! faces of the system's. They are read the first time a text has such
//! letters ([`justgfx::rtl::wanted`], [`justgfx::rtl::on_need`]).

use alloc::boxed::Box;
use justgfx::Fonts;

/// Where they are, without the volume.
pub const PATH: &str = "/system/gui/persian.bin";
/// The same at twice the size, for screens with two pixels per unit.
pub const SHARP_PATH: &str = "/system/gui/persian@2x.bin";

/// Installs the letters from the two files' contents; without the second
/// they are stretched. False if the first is not an atlas.
pub fn install(plain: &[u8], sharp: Option<&[u8]>) -> bool {
    let read = |gz: &[u8]| justzip::gunzip(gz).and_then(|raw| Fonts::parse(Box::leak(raw.into_boxed_slice())));
    let Some(mut fonts) = read(plain) else { return false };
    if let Some(sharp) = sharp.and_then(read) {
        fonts.set_sharp(sharp);
    }
    justgfx::rtl::install(fonts);
    true
}
