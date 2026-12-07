#!/bin/sh
# shim and MokManager signed by Microsoft's UEFI CA, for Secure Boot: the
# firmware starts shim, shim starts the justOS loader once the user enrolled
# the justOS certificate with MokManager. From the Ubuntu archive (pinned
# version and checksum); without the network the build goes on without shim.
#
#   scripts/get-shim.sh <dir>      writes <dir>/shimx64.efi and <dir>/mmx64.efi
set -eu

dir=${1:?usage: get-shim.sh <dir>}
[ -f "$dir/shimx64.efi" ] && [ -f "$dir/mmx64.efi" ] && exit 0

deb=shim-signed_1.58+15.8-0ubuntu1_amd64.deb
sha=ba9b5d80e5d886c30664f2bebfb5c2fcce3b9b40f16fc46cba49c19a91c8059c
url=http://archive.ubuntu.com/ubuntu/pool/main/s/shim-signed/$deb

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if ! curl -fsSL --retry 2 -o "$tmp/$deb" "$url"; then
	echo "get-shim: cannot download $url: the build has no shim (Secure Boot needs it)" >&2
	exit 1
fi
if [ "$(sha256sum "$tmp/$deb" | cut -d' ' -f1)" != "$sha" ]; then
	echo "get-shim: $deb does not match its checksum" >&2
	exit 1
fi
(cd "$tmp" && ar x "$deb" data.tar.xz && tar -xJf data.tar.xz ./usr/lib/shim/shimx64.efi.signed.latest ./usr/lib/shim/mmx64.efi)
mkdir -p "$dir"
cp "$tmp/usr/lib/shim/shimx64.efi.signed.latest" "$dir/shimx64.efi"
cp "$tmp/usr/lib/shim/mmx64.efi" "$dir/mmx64.efi"
echo "get-shim: $dir: shim 15.8 (Ubuntu), signed by Microsoft"
