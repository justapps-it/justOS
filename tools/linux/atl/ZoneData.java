// Writes the time zones as Android's tzdata file, which ART's libcore reads
// (libcore.util.ZoneInfoDB): a header, a sorted index of 52-byte entries and
// one TZif file per zone, then a zone.tab. libcore reads only the 32-bit
// (version 1) part of each TZif, which current zic writes empty ("slim"), so
// the zones are built here from the JDK's own rules rather than copied from
// /usr/share/zoneinfo.
//
//   java ZoneData.java <out> [zone.tab]

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.zone.ZoneOffsetTransition;
import java.time.zone.ZoneRules;
import java.time.zone.ZoneRulesProvider;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeSet;

public class ZoneData {
    static final int NAME = 40;
    static final long LAST = Integer.MAX_VALUE;

    public static void main(String[] args) throws IOException {
        TreeSet<String> ids = new TreeSet<>();
        for (String id : ZoneId.getAvailableZoneIds())
            if (id.length() < NAME && id.chars().allMatch(c -> c > ' ' && c < 127) && !id.startsWith("SystemV/"))
                ids.add(id);

        ByteArrayOutputStream index = new ByteArrayOutputStream();
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        DataOutputStream ix = new DataOutputStream(index);
        for (String id : ids) {
            byte[] tz = tzif(ZoneId.of(id).getRules());
            byte[] name = new byte[NAME];
            byte[] ascii = id.getBytes(StandardCharsets.US_ASCII);
            System.arraycopy(ascii, 0, name, 0, ascii.length);
            ix.write(name);
            ix.writeInt(data.size());
            ix.writeInt(tz.length);
            ix.writeInt(0);
            data.write(tz);
        }

        byte[] tab = args.length > 1 && Files.exists(Path.of(args[1])) ? Files.readAllBytes(Path.of(args[1])) : "\n".getBytes();
        String version = "2025a";
        try {
            String v = ZoneRulesProvider.getVersions("UTC").lastKey();
            if (v.matches("\\d{4}[a-z]"))
                version = v;
        } catch (RuntimeException e) {
            // keep the default
        }

        ByteArrayOutputStream file = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(file);
        out.write(("tzdata" + version + "\0").getBytes(StandardCharsets.US_ASCII));
        int head = 12 + 3 * 4;
        out.writeInt(head);
        out.writeInt(head + index.size());
        out.writeInt(head + index.size() + data.size());
        index.writeTo(out);
        data.writeTo(out);
        out.write(tab);
        Files.write(Path.of(args[0]), file.toByteArray());
        System.out.println(ids.size() + " zones, tzdata" + version);
    }

    // One zone as a version 1 TZif: the transitions within 32-bit seconds,
    // the rules' future ones included up to 2038.
    static byte[] tzif(ZoneRules rules) throws IOException {
        List<ZoneOffsetTransition> all = new ArrayList<>(rules.getTransitions());
        ZoneOffsetTransition next = all.isEmpty() ? rules.nextTransition(Instant.ofEpochSecond(Integer.MIN_VALUE))
                                                  : rules.nextTransition(all.get(all.size() - 1).getInstant());
        while (next != null && next.getInstant().getEpochSecond() <= LAST) {
            all.add(next);
            next = rules.nextTransition(next.getInstant());
        }
        List<ZoneOffsetTransition> kept = new ArrayList<>();
        for (ZoneOffsetTransition t : all) {
            long s = t.getInstant().getEpochSecond();
            if (s >= Integer.MIN_VALUE && s <= LAST)
                kept.add(t);
        }

        // Types are (offset, dst) pairs; the first is the one before any transition.
        List<int[]> types = new ArrayList<>();
        ZoneOffset first = kept.isEmpty() ? rules.getOffset(Instant.EPOCH) : kept.get(0).getOffsetBefore();
        Instant firstAt = kept.isEmpty() ? Instant.EPOCH : kept.get(0).getInstant().minusSeconds(1);
        type(types, first.getTotalSeconds(), rules.isDaylightSavings(firstAt));
        int[] which = new int[kept.size()];
        for (int i = 0; i < kept.size(); i++) {
            ZoneOffsetTransition t = kept.get(i);
            which[i] = type(types, t.getOffsetAfter().getTotalSeconds(), rules.isDaylightSavings(t.getInstant()));
        }

        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream o = new DataOutputStream(b);
        o.writeBytes("TZif");
        o.write(new byte[16]); // version 1, reserved
        o.writeInt(0); // ttisutcnt
        o.writeInt(0); // ttisstdcnt
        o.writeInt(0); // leapcnt
        o.writeInt(kept.size());
        o.writeInt(types.size());
        o.writeInt(1); // charcnt: one empty abbreviation
        for (ZoneOffsetTransition t : kept)
            o.writeInt((int) t.getInstant().getEpochSecond());
        for (int w : which)
            o.writeByte(w);
        for (int[] t : types) {
            o.writeInt(t[0]);
            o.writeByte(t[1]);
            o.writeByte(0);
        }
        o.writeByte(0);
        return b.toByteArray();
    }

    static int type(List<int[]> types, int offset, boolean dst) {
        for (int i = 0; i < types.size(); i++)
            if (types.get(i)[0] == offset && types.get(i)[1] == (dst ? 1 : 0))
                return i;
        types.add(new int[] {offset, dst ? 1 : 0});
        return types.size() - 1;
    }
}
