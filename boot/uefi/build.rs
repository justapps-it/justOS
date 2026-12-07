//! The public key that signs kernels and boot packs, from JUSTOS_KERNEL_KEY
//! (64 hex digits, `justtool pubkey kernel.key`). Without it the loader
//! starts nothing while Secure Boot is on.

use std::fmt::Write;

fn main() {
    println!("cargo:rerun-if-env-changed=JUSTOS_KERNEL_KEY");
    let key = std::env::var("JUSTOS_KERNEL_KEY").ok().filter(|k| !k.trim().is_empty());
    let code = match key {
        Some(hex) => {
            let hex = hex.trim();
            assert!(hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()), "JUSTOS_KERNEL_KEY: 64 hex digits");
            let mut bytes = String::new();
            for i in 0..32 {
                write!(bytes, "0x{}, ", &hex[2 * i..2 * i + 2]).unwrap();
            }
            format!("const KERNEL_KEY: Option<[u8; 32]> = Some([{bytes}]);\n")
        }
        None => String::from("const KERNEL_KEY: Option<[u8; 32]> = None;\n"),
    };
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("kernel_key.rs");
    std::fs::write(out, code).unwrap();
}
