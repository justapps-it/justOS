#!/bin/sh
# gtktext.sh: how RawTherapee (GTK 3, installed already) draws its text: which
# libraries it loads and which of Wine's font functions it calls.
cd /usr/lib/wine || exit 1
./wineserver -k
sleep 3
exe=$(find '/home/.wine/drive_c/Program Files/RawTherapee' -name rawtherapee.exe | head -n 1)
echo "exe: $exe"
ls "$(dirname "$exe")" | grep -i 'cairo\|pango\|freetype\|fontconfig\|harfbuzz\|gtk-3\|gdk-3'
WINEDEBUG=+loaddll,+dwrite,+font ./wine64 "$exe" > /home/gtk.log 2>&1 &
sleep 120
wc -l /home/gtk.log
echo '== libraries'
grep -a 'loaddll:.*Loaded L' /home/gtk.log | grep -a -i 'cairo\|pango\|dwrite\|freetype\|fontconfig\|d2d1\|gdi32\|usp10' | sed 's/.*Loaded //' | cut -c1-160 | sort -u
echo '== calls'
sed -n 's/^[0-9a-f]*:trace:\(font\|dwrite\):\([A-Za-z_0-9]*\).*/\1 \2/p' /home/gtk.log | sort | uniq -c | sort -rn | head -n 30
echo '== samples'
for f in GetGlyphOutline CreateGlyphRunAnalysis GetAlphaTextureBounds CreateAlphaTexture CreateFontIndirect CreateFontFace ExtTextOut CreateBitmapRenderTarget DrawGlyphRun GetGlyphIndices GetRecommendedRenderingMode; do
    grep -a -m 3 "$f" /home/gtk.log | cut -c1-200
done
echo gtktext-done
