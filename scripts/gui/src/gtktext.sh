#!/bin/sh
# gtktext.sh NAME [PANGO BACKEND]: starts RawTherapee (GTK 3, installed
# already) and says which of Wine's calls draw its text, with what.
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
exe=$(find '/home/.wine/drive_c/Program Files/RawTherapee' -name rawtherapee.exe | head -n 1)
[ -n "$2" ] && export PANGOCAIRO_BACKEND=$2
echo "run $1 backend ${2:-default}"
WINEDEBUG=+font,+dwrite ./wine64 "$exe" > /home/gtk.log 2>&1 &
sleep 100
echo '== glyph calls by format'
sed -n 's/.*trace:font:NtGdiGetGlyphOutline (0x[0-9a-f]*, [0-9a-f]*, \([0-9a-f]*\), .*/format_\1/p' /home/gtk.log | sort | uniq -c
echo '== other drawing calls'
grep -a -o 'trace:[a-z]*:[A-Za-z_0-9]*\(CreateGlyphRunAnalysis\|CreateAlphaTexture\|DrawGlyphRun\|ExtTextOut\|BitmapRenderTarget\|GetGlyphRunOutline\|GetOutline\)[A-Za-z_0-9]*' /home/gtk.log | sort | uniq -c | sort -rn | head
grep -a -m 4 'NtGdiGetGlyphOutline' /home/gtk.log | cut -c1-160 | tr ' ' '_'
grep -a 'NtGdiHfontCreate' /home/gtk.log | sed 's/.*NtGdiHfontCreate//' | tr ' ' '_' | sort | uniq -c | sort -rn | head -n 8
echo "gtktext-$1"
