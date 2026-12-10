#!/usr/bin/env python3
"""Puts the emoji justOS draws in text into one atlas image.

The pictures are Noto Color Emoji's (SIL Open Font License 1.1), drawn at
their own size (109 px) and reduced to 48 px cells. Only emoji of one code
point are here (no flags, skin tones or ZWJ sequences): text draws an
emoji its fonts lack from this atlas, and the emoji panel (Just+.) lists
them by group.

Output: rootfs/system/gui/emoji.qoi (a grid of 48 px cells, 16 per row)
and rootfs/system/gui/emoji.idx (one line per cell: the group, a tab, the
code point in hex).

Usage: tools/assets/gen_emoji.py [output folder] [font]
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import qoi  # noqa: E402

FONT = "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf"
CELL = 48
COLS = 16

GROUPS = [
    ("Faccine",
     "😀😃😄😁😆😅🤣😂🙂🙃😉😊😇🥰😍🤩😘😗😚😙😋😛😜🤪😝🤑🤗🤭🤫🤔🤐🤨😐😑😶😏😒🙄😬😌😔😪🤤😴"
     "😷🤒🤕🤢🤮🥵🥶🥴😵🤯🤠🥳😎🤓🧐😕😟🙁😮😯😲😳🥺😦😧😨😰😥😢😭😱😖😣😞😓😩😫🥱😤😡😠🤬"
     "😈👿💀💩🤡👻👽🤖😺😸😹😻😼😽🙀😿😾"),
    ("Persone",
     "👍👎👌🤌✌🤞🤟🤘🤙👈👉👆👇☝✋🤚🖐🖖👋👏🙌👐🤲🙏✍💪🦾👀👂👃🧠👶👦👧🧑👨👩🧓👴👵👮🕵👷🤴👸"
     "👰🤵🎅🦸🦹🧙🧚🧛🧜🧝🧞🧟🙋🙆🙅🤷🤦💃🕺🏃🚶"),
    ("Cuori",
     "❤🧡💛💚💙💜🖤🤍🤎💔💕💞💓💗💖💘💝💟💌💋🔥✨⭐🌟💫💥💯💢💦💨💤💬💭🎉🎊"),
    ("Natura",
     "🐶🐱🐭🐹🐰🦊🐻🐼🐨🐯🦁🐮🐷🐸🐵🙈🙉🙊🐔🐧🐦🐤🦆🦅🦉🦇🐺🐗🐴🦄🐝🐛🦋🐌🐞🐜🐢🐍🦎🐙🦑🦐🦀🐡🐠🐟🐬🐳🐋🦈"
     "🐊🐅🐆🦓🦍🐘🦒🦘🐪🐄🐖🐑🐐🦌🐕🐈🐓🦃🦚🦜🕊🐇🐿🦔🌵🎄🌲🌳🌴🌱🌿☘🍀🍁🍂🍃🍄🌷🌹🥀🌺🌸🌼🌻"
     "🌞🌝🌛🌙🌎🌍🌏🪐💧🌊🌈☀⛅☁🌧⛈🌩❄☃⛄🌪🌫☔⚡"),
    ("Cibo",
     "🍏🍎🍐🍊🍋🍌🍉🍇🍓🫐🍈🍒🍑🥭🍍🥥🥝🍅🍆🥑🥦🥬🥒🌶🌽🥕🧄🧅🥔🍠🥐🥯🍞🥖🥨🧀🥚🍳🧈🥞🧇🥓🥩🍗🍖🌭🍔🍟🍕"
     "🥪🌮🌯🥗🥘🍝🍜🍲🍛🍣🍱🥟🍤🍙🍚🍘🍥🥮🍢🍡🍧🍨🍦🥧🧁🍰🎂🍮🍭🍬🍫🍿🍩🍪🌰🥜🍯🥛☕🍵🧃🥤🍶🍺🍻🥂🍷🥃🍸🍹🧉🍾🧊"),
    ("Attività",
     "⚽🏀🏈⚾🥎🎾🏐🏉🥏🎱🏓🏸🏒🥍🏏🥅⛳🏹🎣🥊🥋🎽🛹🛼⛸🥌🎿⛷🏂🏋🤸⛹🤺🤾🏌🏇🧘🏄🏊🤽🚣🧗🚵🚴🏆🥇🥈🥉🏅🎖🎗🎫🎟🎪🤹🎭🩰🎨🎬"
     "🎤🎧🎼🎹🥁🎷🎺🎸🪕🎻🎲♟🎯🎳🎮🕹🧩"),
    ("Viaggi",
     "🚗🚕🚙🚌🚎🏎🚓🚑🚒🚐🛻🚚🚛🚜🛵🏍🛺🚲🛴🚨🚔🚍🚘🚖🚡🚠🚟🚃🚋🚞🚝🚄🚅🚈🚂🚆🚇🚊🚉✈🛫🛬🛩💺🛰🚀🛸🚁🛶⛵🚤🛥🛳⛴🚢⚓"
     "⛽🚧🚦🚥🚏🗺🗿🗽🗼🏰🏯🏟🎡🎢🎠⛲⛱🏖🏝🏜🌋⛰🏔🗻🏕⛺🏠🏡🏘🏚🏗🏭🏢🏬🏣🏤🏥🏦🏨🏪🏫🏩💒🏛⛪🕌🕍🛕🕋⛩"),
    ("Oggetti",
     "⌚📱📲💻⌨🖥🖨🖱🖲🕹🗜💽💾💿📀📼📷📸📹🎥📽🎞📞☎📟📠📺📻🎙🎚🎛🧭⏱⏲⏰🕰⌛⏳📡🔋🔌💡🔦🕯🧯🛢💸💵💴💶💷💰💳💎"
     "⚖🧰🔧🔨⚒🛠⛏🔩⚙🧱⛓🧲🔫💣🧨🪓🔪🗡⚔🛡🚬⚰🏺🔮📿🧿💈⚗🔭🔬🕳💊💉🩸🧬🦠🧫🧪🌡🧹🧺🧻🚽🚰🚿🛁🛀🧼🪒🧽🧴🛎🔑🗝"
     "🚪🪑🛋🛏🛌🧸🖼🛍🛒🎁🎈🎏🎀🎊🎉🎎🏮🎐🧧✉📩📨📧💌📥📤📦🏷📪📫📬📭📮📯📜📃📄📑🧾📊📈📉🗒🗓📆📅🗑📇🗃🗳🗄📋📁📂🗂"
     "🗞📰📓📔📒📕📗📘📙📚📖🔖🧷🔗📎🖇📐📏🧮📌📍✂🖊🖋✒🖌🖍📝✏🔍🔎🔏🔐🔒🔓"),
    ("Simboli",
     "✅☑✔❌❎➕➖➗✖♾💲💱‼⁉❓❔❕❗〰➰➿〽✳✴❇©®™🔟🔠🔡🔢🔣🔤🅰🆎🅱🆑🆒🆓ℹ🆔Ⓜ🆕🆖🅾🆗🅿🆘🆙🆚🔴🟠🟡🟢🔵🟣🟤⚫⚪"
     "🟥🟧🟨🟩🟦🟪🟫⬛⬜🔶🔷🔸🔹🔺🔻💠🔘🔳🔲🏁🚩🎌🏴🏳⚠🚸⛔🚫🚳🚭🚯🚱🚷📵🔞☢☣⬆↗➡↘⬇↙⬅↖↕↔↩↪⤴⤵🔃🔄🔙🔚🔛🔜🔝"
     "🛐⚛🕉✡☸☯✝☦☪☮🕎🔯♈♉♊♋♌♍♎♏♐♑♒♓⛎🔀🔁🔂▶⏩⏭⏯◀⏪⏮🔼⏫🔽⏬⏸⏹⏺⏏🎦🔅🔆📶📳📴♀♂⚧⚕♻⚜🔱📛🔰⭕"),
]


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "..", "rootfs", "system", "gui")
    font = ImageFont.truetype(sys.argv[2] if len(sys.argv) > 2 else FONT, 109)
    seen = set()
    cells = []
    for group, chars in GROUPS:
        for ch in chars:
            if ch in seen:
                continue
            im = Image.new("RGBA", (136, 128), (0, 0, 0, 0))
            ImageDraw.Draw(im).text((0, 0), ch, font=font, embedded_color=True)
            box = im.getbbox()
            if not box:
                print(f"skip {ch!r} U+{ord(ch):04X}: not in the font")
                continue
            seen.add(ch)
            # Square around the picture's own centre, then 48 px.
            cx, cy = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
            side = max(box[2] - box[0], box[3] - box[1], 118)
            sq = im.crop((round(cx - side / 2), round(cy - side / 2), round(cx + side / 2), round(cy + side / 2)))
            cells.append((group, ord(ch), sq.resize((CELL, CELL), Image.LANCZOS)))
    rows = (len(cells) + COLS - 1) // COLS
    atlas = Image.new("RGBA", (COLS * CELL, rows * CELL), (0, 0, 0, 0))
    for i, (_, _, im) in enumerate(cells):
        atlas.paste(im, ((i % COLS) * CELL, (i // COLS) * CELL))
    data = qoi.encode(atlas.width, atlas.height, atlas.tobytes())
    with open(os.path.join(out, "emoji.qoi"), "wb") as f:
        f.write(data)
    with open(os.path.join(out, "emoji.idx"), "w") as f:
        f.write("".join(f"{g}\t{c:x}\n" for g, c, _ in cells))
    print(f"{out}/emoji.qoi: {len(cells)} emoji, {atlas.width}x{atlas.height}, {len(data)} bytes")


if __name__ == "__main__":
    main()
