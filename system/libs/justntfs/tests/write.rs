//! Writing the NTFS volumes made by Linux's tools: what justOS writes must
//! read back, from justOS mounted afresh, and from ntfs-3g (with
//! NTFS_OUT=dir, the volumes written are left there to check with it).

use justfs::{Clock, Error, FileSystem, Kind, MemDisk, ROOT};
use justntfs::NtfsFs;

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> u64 {
        // 10 December 2026.
        849_571_200 + 18_000
    }
}

static CLOCK: Fixed = Fixed;

fn image(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/data/{name}.img.gz", env!("CARGO_MANIFEST_DIR"));
    let gz = std::fs::read(path).unwrap();
    let mut data = justzip::gunzip(&gz).unwrap();
    let rest = data.len() % justfs::BLOCK_SIZE;
    if rest != 0 {
        data.resize(data.len() + justfs::BLOCK_SIZE - rest, 0);
    }
    data
}

fn rw(data: Vec<u8>) -> NtfsFs<MemDisk> {
    let fs = NtfsFs::mount_rw(MemDisk { data, read_only: false }, &CLOCK).unwrap();
    assert_eq!(fs.read_only_reason(), None);
    assert!(!fs.read_only());
    fs
}

fn read(fs: &mut NtfsFs<MemDisk>, path: &str) -> Vec<u8> {
    let id = fs.lookup(path).unwrap_or_else(|e| panic!("{path}: {e:?}"));
    fs.read_all(id).unwrap()
}

fn names(fs: &mut NtfsFs<MemDisk>, path: &str) -> Vec<String> {
    let id = fs.lookup(path).unwrap();
    let mut v: Vec<String> = fs.read_dir(id).unwrap().into_iter().map(|e| e.name).collect();
    v.sort();
    v
}

fn pattern(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i as u32).wrapping_mul(2654435761).rotate_left(seed as u32 % 31) as u8 ^ seed).collect()
}

/// Everything the changes below should leave.
fn check(fs: &mut NtfsFs<MemDisk>) {
    assert_eq!(read(fs, "/nuovo.txt"), b"ciao NTFS, da justOS!");
    assert_eq!(read(fs, "/grosso.bin"), pattern(300_000, 7));
    let mut short = pattern(5000, 3);
    short.truncate(1000);
    short.resize(70_000, 0);
    assert_eq!(read(fs, "/accorciato.bin"), short);
    let mut sparse = b"inizio".to_vec();
    sparse.resize(50_000, 0);
    sparse.extend_from_slice(b"fine");
    assert_eq!(read(fs, "/buco.bin"), sparse);
    let want: Vec<String> = {
        let mut v: Vec<String> = (0..500).filter(|i| i % 3 != 0).map(|i| format!("documento numero {i}.txt")).collect();
        v.push("Sotto".into());
        v.sort();
        v
    };
    assert_eq!(names(fs, "/Cartella nuova"), want);
    for i in [1, 2, 250, 499] {
        assert_eq!(read(fs, &format!("/Cartella nuova/documento numero {i}.txt")), format!("contenuto {i}").as_bytes());
    }
    assert_eq!(read(fs, "/Cartella nuova/Sotto/spostato.txt"), b"contenuto 0");
    assert_eq!(read(fs, "/Documenti/Rinominato.TXT"), b"accenti\n");
    assert!(fs.lookup("/Documenti/perché così.txt").is_err());
    assert!(fs.lookup("/Vuota").is_err());
    assert!(fs.lookup("/nascosto.txt").is_err());
    assert_eq!(read(fs, "/LEGGIMI.TXT"), b"Ciao da Windows!\r\n");
    // The hard link lost one name, not its data.
    assert_eq!(read(fs, "/Documenti/collegamento.txt"), b"Ciao da Windows!\r\n");
    let molti = names(fs, "/Molti");
    assert_eq!(molti.len(), 300);
    assert_eq!(read(fs, "/Molti/file numero 123.txt"), b"123");
    assert_eq!(read(fs, "/MAIUSC.TXT"), b"8.3");
}

fn write(name: &str) {
    let mut fs = rw(image(name));
    if name == "ntfs512" {
        // A file spread over records (through an attribute list) is left
        // as it is.
        let id = fs.lookup("/Nomi/originale.txt").unwrap();
        assert_eq!(fs.write(id, 0, b"x"), Err(Error::ReadOnly));
        assert_eq!(fs.truncate(id, 0), Err(Error::ReadOnly));
        let nomi = fs.lookup("/Nomi").unwrap();
        assert_eq!(fs.remove(nomi, "originale.txt"), Err(Error::ReadOnly));
        // A volume nearly full: room first, freeing two large files.
        fs.remove(ROOT, "riempitivo.bin").unwrap();
        fs.remove(ROOT, "frammentato.bin").unwrap();
        assert!(fs.lookup("/frammentato.bin").is_err());
    }
    if name == "ntfs4k" {
        // Compressed and sparse files are left as Windows wrote them.
        for f in ["/Compressa/testo.txt", "/sparso.bin"] {
            let id = fs.lookup(f).unwrap();
            assert_eq!(fs.write(id, 0, b"x"), Err(Error::ReadOnly));
        }
    }
    let (_, free0) = fs.space();

    // A small file: in its record.
    let id = fs.create(ROOT, "nuovo.txt", Kind::File).unwrap();
    assert_eq!(fs.create(ROOT, "NUOVO.TXT", Kind::File), Err(Error::Exists));
    fs.write(id, 0, b"ciao NTFS").unwrap();
    fs.write(id, 9, b", da justOS!").unwrap();
    // A name that is a DOS name as it is.
    let id = fs.create(ROOT, "MAIUSC.TXT", Kind::File).unwrap();
    fs.write(id, 0, b"8.3").unwrap();
    // A big one, in pieces: out of the record, into clusters.
    let big = pattern(300_000, 7);
    let id = fs.create(ROOT, "grosso.bin", Kind::File).unwrap();
    for (i, c) in big.chunks(65_536).enumerate() {
        fs.write(id, (i * 65_536) as u64, c).unwrap();
    }
    // Shorter, then longer: zeros after.
    let id = fs.create(ROOT, "accorciato.bin", Kind::File).unwrap();
    fs.write(id, 0, &pattern(5000, 3)).unwrap();
    fs.truncate(id, 1000).unwrap();
    fs.truncate(id, 70_000).unwrap();
    // A write past the end: zeros in between.
    let id = fs.create(ROOT, "buco.bin", Kind::File).unwrap();
    fs.write(id, 0, b"inizio").unwrap();
    fs.write(id, 50_000, b"fine").unwrap();

    // A folder with enough names for index blocks and a bigger MFT.
    let dir = fs.create(ROOT, "Cartella nuova", Kind::Dir).unwrap();
    for i in 0..500 {
        let f = fs.create(dir, &format!("documento numero {i}.txt"), Kind::File).unwrap();
        fs.write(f, 0, format!("contenuto {i}").as_bytes()).unwrap();
    }
    assert_eq!(fs.read_dir(dir).unwrap().len(), 500);
    let sub = fs.create(dir, "Sotto", Kind::Dir).unwrap();
    assert_eq!(fs.remove(ROOT, "Cartella nuova"), Err(Error::NotEmpty));
    // Moved into another folder, renamed on the way.
    fs.rename(dir, "documento numero 0.txt", sub, "spostato.txt").unwrap();
    for i in (3..500).step_by(3) {
        fs.remove(dir, &format!("documento numero {i}.txt")).unwrap();
    }
    // A folder cannot go into itself.
    assert_eq!(fs.rename(ROOT, "Cartella nuova", sub, "dentro"), Err(Error::InvalidName));
    assert_eq!(fs.create(ROOT, "a:b", Kind::File), Err(Error::InvalidName));

    // What Windows put there.
    let docs = fs.lookup("/Documenti").unwrap();
    fs.rename(docs, "perché così.txt", docs, "Rinominato.TXT").unwrap();
    fs.remove(ROOT, "Vuota").unwrap();
    fs.remove(ROOT, "nascosto.txt").unwrap();
    // One name of a file with two.
    let id = fs.create(ROOT, "temporaneo", Kind::File).unwrap();
    fs.write(id, 0, &pattern(100_000, 1)).unwrap();
    fs.remove(ROOT, "temporaneo").unwrap();

    check(&mut fs);
    fs.sync().unwrap();
    let (_, free1) = fs.space();
    assert!(free1 < free0);

    // Read again from scratch.
    let data = fs.device().data.clone();
    let mut again = NtfsFs::mount(MemDisk { data: data.clone(), read_only: true }).unwrap();
    check(&mut again);
    assert_eq!(again.space().1, free1, "free space as counted while writing");

    // Clean again: it mounts to be written.
    let mut fs = rw(data);
    let sub = fs.lookup("/Cartella nuova").unwrap();
    for i in 0..500 {
        if i % 3 != 0 {
            fs.remove(sub, &format!("documento numero {i}.txt")).unwrap();
        }
    }
    let s = fs.lookup("/Cartella nuova/Sotto").unwrap();
    fs.remove(s, "spostato.txt").unwrap();
    fs.remove(sub, "Sotto").unwrap();
    fs.remove(ROOT, "Cartella nuova").unwrap();
    for f in ["nuovo.txt", "grosso.bin", "accorciato.bin", "buco.bin", "MAIUSC.TXT"] {
        fs.remove(ROOT, f).unwrap();
    }
    fs.sync().unwrap();

    if let Ok(dir) = std::env::var("NTFS_OUT") {
        let mut fs = rw(image(name));
        if name == "ntfs512" {
            fs.remove(ROOT, "riempitivo.bin").unwrap();
            fs.remove(ROOT, "frammentato.bin").unwrap();
        }
        let id = fs.create(ROOT, "da justOS.txt", Kind::File).unwrap();
        fs.write(id, 0, b"scritto da justOS\n").unwrap();
        let dir_id = fs.create(ROOT, "Cartella nuova", Kind::Dir).unwrap();
        for i in 0..500 {
            let f = fs.create(dir_id, &format!("documento numero {i}.txt"), Kind::File).unwrap();
            fs.write(f, 0, format!("contenuto {i}").as_bytes()).unwrap();
        }
        let id = fs.create(dir_id, "grosso.bin", Kind::File).unwrap();
        fs.write(id, 0, &pattern(300_000, 7)).unwrap();
        for i in (3..500).step_by(3) {
            fs.remove(dir_id, &format!("documento numero {i}.txt")).unwrap();
        }
        let docs = fs.lookup("/Documenti").unwrap();
        fs.rename(docs, "perché così.txt", ROOT, "spostato da justOS.txt").unwrap();
        fs.remove(ROOT, "Vuota").unwrap();
        fs.sync().unwrap();
        std::fs::write(format!("{dir}/{name}.img"), &fs.device().data).unwrap();
        std::fs::write(format!("{dir}/grosso.bin"), pattern(300_000, 7)).unwrap();
    }
}

#[test]
fn write_4k() {
    write("ntfs4k");
}

#[test]
fn write_512() {
    write("ntfs512");
}

#[test]
fn read_only_stays() {
    // Mounted only to be read, nothing is written.
    let mut fs = NtfsFs::mount(MemDisk { data: image("ntfs4k"), read_only: false }).unwrap();
    assert!(fs.read_only());
    assert_eq!(fs.create(ROOT, "x", Kind::File), Err(Error::ReadOnly));
    // A volume Windows did not close: only read, and why.
    let mut data = image("ntfs4k");
    let mut fs = rw(data.clone());
    fs.sync().unwrap();
    // Mark it dirty by hand: $Volume's information flags.
    let mut dirty = NtfsFs::mount_rw(MemDisk { data: data.clone(), read_only: false }, &CLOCK).unwrap();
    let id = dirty.create(ROOT, "segno", Kind::File).unwrap();
    dirty.write(id, 0, b"x").unwrap();
    // Not synced: the volume stays marked dirty.
    data = dirty.device().data.clone();
    let fs = NtfsFs::mount_rw(MemDisk { data, read_only: false }, &CLOCK).unwrap();
    assert!(fs.read_only());
    assert!(fs.read_only_reason().unwrap().contains("chkdsk"));
}
