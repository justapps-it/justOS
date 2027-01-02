//! NTFS volumes made by Linux's tools (see make-images.sh): justOS must
//! read what ntfs-3g wrote, as ntfs-3g reads it.

use justfs::{Error, FileSystem, Kind, MemDisk, ROOT};
use justntfs::NtfsFs;

fn image(name: &str) -> MemDisk {
    let path = format!("{}/tests/data/{name}.img.gz", env!("CARGO_MANIFEST_DIR"));
    let gz = std::fs::read(path).unwrap();
    let mut data = justzip::gunzip(&gz).unwrap();
    assert!(justntfs::probe(&data[..512]));
    let rest = data.len() % justfs::BLOCK_SIZE;
    if rest != 0 {
        data.resize(data.len() + justfs::BLOCK_SIZE - rest, 0);
    }
    MemDisk { data, read_only: true }
}

fn mount(name: &str) -> NtfsFs<MemDisk> {
    NtfsFs::mount(image(name)).unwrap()
}

fn lines(n: usize) -> Vec<u8> {
    let mut s = String::new();
    for i in 0..n {
        s += &format!("riga {i:05} del file grande..........................................\n");
    }
    s.into_bytes()
}

fn read(fs: &mut NtfsFs<MemDisk>, path: &str) -> Vec<u8> {
    let id = fs.lookup(path).unwrap_or_else(|e| panic!("{path}: {e:?}"));
    fs.read_all(id).unwrap()
}

fn common(fs: &mut NtfsFs<MemDisk>) {
    assert_eq!(fs.kind(), "NTFS");
    assert!(fs.read_only());
    let root: Vec<String> = fs.read_dir(ROOT).unwrap().into_iter().map(|e| e.name).collect();
    for n in ["LEGGIMI.TXT", "Documenti", "Vuota", "Molti", "grande.bin", "nascosto.txt", "sparso.bin"] {
        assert!(root.iter().any(|r| r == n), "{n} in {root:?}");
    }
    assert!(!root.iter().any(|r| r.starts_with('$')), "the volume's own files are hidden: {root:?}");
    assert_eq!(read(fs, "/LEGGIMI.TXT"), b"Ciao da Windows!\r\n");
    assert_eq!(read(fs, "/leggimi.txt"), b"Ciao da Windows!\r\n");
    assert_eq!(read(fs, "/Documenti/collegamento.txt"), b"Ciao da Windows!\r\n");
    assert_eq!(read(fs, "/Documenti/Lettere importanti/Lettera alla nonna del 2026.txt"), b"Cara nonna,\n");
    assert_eq!(read(fs, "/DOCUMENTI/PERCHÉ COSÌ.TXT"), b"accenti\n");
    assert_eq!(read(fs, "/grande.bin"), lines(2400));
    let big = lines(2400);
    let id = fs.lookup("/grande.bin").unwrap();
    let mut part = vec![0u8; 5000];
    assert_eq!(fs.read(id, 12345, &mut part).unwrap(), 5000);
    assert_eq!(part, big[12345..17345]);
    assert_eq!(fs.read(id, big.len() as u64, &mut part).unwrap(), 0);
    // A big folder: its index in blocks, with subnodes.
    let molti = fs.lookup("/Molti").unwrap();
    let mut names: Vec<String> = fs.read_dir(molti).unwrap().into_iter().map(|e| e.name).collect();
    names.sort();
    let mut want: Vec<String> = (0..300).map(|i| format!("file numero {i}.txt")).collect();
    want.sort();
    assert_eq!(names, want);
    assert_eq!(read(fs, "/Molti/FILE NUMERO 257.TXT"), b"257");
    let vuota = fs.lookup("/Vuota").unwrap();
    assert!(fs.read_dir(vuota).unwrap().is_empty());
    // Sparse.
    let s = read(fs, "/sparso.bin");
    assert_eq!(s.len(), 10_485_764);
    assert_eq!(&s[..6], b"inizio");
    assert_eq!(&s[10_485_760..], b"fine");
    assert!(s[6..10_485_760].iter().all(|&b| b == 0));
    // Attributes, parents, kinds.
    let id = fs.lookup("/nascosto.txt").unwrap();
    assert_ne!(fs.node(id).unwrap().flags & justfs::FLAG_HIDDEN, 0);
    let docs = fs.lookup("/Documenti").unwrap();
    let n = fs.node(docs).unwrap();
    assert_eq!((n.kind, n.parent), (Kind::Dir, ROOT));
    assert!(n.modified > 26 * 365 * 86400, "a time of this century");
    let id = fs.lookup("/Documenti/Lettere importanti").unwrap();
    assert_eq!(fs.node(id).unwrap().parent, docs);
    assert_eq!(fs.node(ROOT).unwrap().kind, Kind::Dir);
    // Nothing is written.
    assert_eq!(fs.lookup("/nope"), Err(Error::NotFound));
    assert_eq!(fs.lookup("/LEGGIMI.TXT/x"), Err(Error::NotDir));
    assert_eq!(fs.create(ROOT, "x", Kind::File), Err(Error::ReadOnly));
    assert_eq!(fs.write(id, 0, b"x"), Err(Error::ReadOnly));
    assert_eq!(fs.remove(ROOT, "LEGGIMI.TXT"), Err(Error::ReadOnly));
    let (total, free) = fs.space();
    assert!(total <= 48 << 20 && total > 47 << 20, "{total}");
    assert!(free < total);
}

#[test]
fn clusters_of_4k_and_compression() {
    let mut fs = mount("ntfs4k");
    assert_eq!(fs.label(), "Disco Windows");
    common(&mut fs);
    // Compressed by Windows' rules (LZNT1) in units of 16 clusters.
    assert_eq!(read(&mut fs, "/Compressa/testo.txt"), lines(4000));
    let id = fs.lookup("/Compressa/testo.txt").unwrap();
    let mut part = vec![0u8; 100_000];
    assert_eq!(fs.read(id, 70_001, &mut part).unwrap(), 100_000);
    assert_eq!(part, lines(4000)[70_001..170_001]);
    // Units that would not compress are kept as they are.
    let mut want = Vec::new();
    let mut x = rand7();
    for _ in 0..70000 {
        want.push(x.next());
    }
    let got = read(&mut fs, "/Compressa/casuale.bin");
    assert_eq!(got.len(), 70000);
    assert_eq!(got, want);
    let b = read(&mut fs, "/Compressa/buco.bin");
    assert_eq!(b.len(), 300_004);
    assert_eq!(&b[..5], b"testa");
    assert_eq!(&b[300_000..], b"coda");
    assert!(b[5..300_000].iter().all(|&c| c == 0));
    // The free space ntfs-3g reports (df), within the clusters' rounding.
    let (_, free) = fs.space();
    assert!(free > 30 << 20, "{free}");
}

#[test]
fn small_clusters_fragments_and_many_names() {
    let mut fs = mount("ntfs512");
    assert_eq!(fs.label(), "Piccoli cluster");
    common(&mut fs);
    // Forty names of one file: its record spills into others.
    let nomi = fs.lookup("/Nomi").unwrap();
    let list = fs.read_dir(nomi).unwrap();
    assert_eq!(list.len(), 41);
    let one = list[0].node;
    assert!(list.iter().all(|e| e.node == one), "all names lead to one file");
    assert_eq!(read(&mut fs, "/Nomi/un altro nome piuttosto lungo per lo stesso file 39.txt"), lines(300));
    // A file in many pieces.
    let f = read(&mut fs, "/frammentato.bin");
    assert!(f.len() > 500_000);
    assert!(f.iter().enumerate().all(|(k, &b)| b == ((k * 7 + k / 512) % 251) as u8));
    let buchi = fs.lookup("/Buchi").unwrap();
    assert_eq!(fs.read_dir(buchi).unwrap().len(), 700);
    assert_eq!(read(&mut fs, "/Buchi/b1399"), vec![(1399 % 256) as u8; 1536]);
}

/// The bytes make-images.sh wrote to casuale.bin.
fn rand7() -> Lcg {
    Lcg(7)
}

struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> u8 {
        self.0 = self.0.wrapping_mul(1103515245).wrapping_add(12345) & 0x7FFF_FFFF;
        (self.0 >> 16) as u8
    }
}

#[test]
fn a_volume_larger_than_its_disk_is_only_read() {
    let mut disk = image("ntfs4k");
    // The boot sector's count of sectors.
    disk.data[0x28..0x30].copy_from_slice(&(1u64 << 60).to_le_bytes());
    disk.read_only = false;
    let mut fs = NtfsFs::mount_rw(disk, &justfs::NoClock).unwrap();
    assert_eq!(fs.read_only_reason(), Some("it is larger than its disk"));
    assert!(!fs.read_dir(justfs::ROOT).unwrap().is_empty());
}
