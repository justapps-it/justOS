"""Checks an Alpine package's signature and unpacks it.

An .apk is three gzip streams: the signature (a tar with .SIGN.RSA.<key>),
the control tar it signs (SHA-1, RSA), and the data, whose SHA-256 the
control part names (datahash). The signature is
checked with openssl against the key of that name in the keys folder;
only then are the files unpacked.

Usage: apkcheck.py <package.apk> <keys folder> <out folder>
"""
import io, os, subprocess, sys, tarfile, tempfile, zlib

pkg, keys, out = sys.argv[1:4]
data = open(pkg, "rb").read()

def streams(b):
    parts = []
    while b:
        d = zlib.decompressobj(31)
        d.decompress(b)
        used = len(b) - len(d.unused_data)
        parts.append(b[:used])
        b = d.unused_data
    return parts

sig_gz, ctl_gz, data_gz = streams(data)[:3]
sig_tar = tarfile.open(fileobj=io.BytesIO(zlib.decompress(sig_gz, 31)))
member = next(m for m in sig_tar.getmembers() if m.name.startswith(".SIGN.RSA"))
key = os.path.join(keys, os.path.basename(member.name).split(".", 3)[3])
if not os.path.isfile(key):
    sys.exit(f"apkcheck: no key {os.path.basename(key)}")
with tempfile.TemporaryDirectory() as t:
    s, c = os.path.join(t, "sig"), os.path.join(t, "ctl")
    open(s, "wb").write(sig_tar.extractfile(member).read())
    open(c, "wb").write(ctl_gz)
    r = subprocess.run(["openssl", "dgst", "-sha1", "-verify", key, "-signature", s, c], capture_output=True)
    if r.returncode != 0:
        sys.exit("apkcheck: bad signature")
# The signed control part names the data's SHA-256 (datahash).
import hashlib
ctl = tarfile.open(fileobj=io.BytesIO(zlib.decompress(ctl_gz, 31)))
info = ctl.extractfile(".PKGINFO").read().decode()
want = next(l.split("=", 1)[1].strip() for l in info.splitlines() if l.startswith("datahash"))
if hashlib.sha256(data_gz).hexdigest() != want:
    sys.exit("apkcheck: data does not match its hash")
tarfile.open(fileobj=io.BytesIO(zlib.decompress(data_gz, 31))).extractall(out, filter="data")
print("apkcheck: signature good,", os.path.basename(pkg))
