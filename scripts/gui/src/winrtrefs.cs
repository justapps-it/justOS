// Names the Windows Runtime types and members that a program's .NET
// assemblies import (the TypeRef and MemberRef tables of their metadata,
// read like a PE import table). Usage: winrtrefs.exe <folder>
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

class WinrtRefs
{
    static byte[] f;
    static int U16(int o) { return BitConverter.ToUInt16(f, o); }
    static int U32(int o) { return BitConverter.ToInt32(f, o); }

    static void Read(string path, SortedDictionary<string, string> found)
    {
        f = File.ReadAllBytes(path);
        int pe = U32(0x3c), opt = pe + 24;
        int dirs = opt + (U16(opt) == 0x20b ? 112 : 96);
        int cli = U32(dirs + 14 * 8);
        if (cli == 0) return;
        int sects = opt + U16(pe + 20), n = U16(pe + 6);
        Func<int, int> off = rva => {
            for (int i = 0; i < n; i++)
            {
                int s = sects + 40 * i, va = U32(s + 12), span = Math.Max(U32(s + 8), U32(s + 16));
                if (rva >= va && rva < va + span) return rva - va + U32(s + 20);
            }
            throw new Exception("rva");
        };
        int root = off(U32(off(cli) + 8));
        int p = root + 16 + U32(root + 12) + 2, streams = U16(p);
        p += 2;
        int tables = 0, strings = 0, blobs = 0;
        for (int i = 0; i < streams; i++)
        {
            int at = root + U32(p);
            p += 8;
            var name = new StringBuilder();
            while (f[p] != 0) name.Append((char)f[p++]);
            p = p - name.Length + ((name.Length + 4) & ~3);
            if (name.ToString() == "#~") tables = at;
            if (name.ToString() == "#Strings") strings = at;
            if (name.ToString() == "#Blob") blobs = at;
        }
        int heaps = f[tables + 6];
        int str = (heaps & 1) != 0 ? 4 : 2, guid = (heaps & 2) != 0 ? 4 : 2, blob = (heaps & 4) != 0 ? 4 : 2;
        ulong valid = BitConverter.ToUInt64(f, tables + 8);
        var rows = new int[64];
        p = tables + 24;
        for (int i = 0; i < 64; i++)
            if ((valid & (1UL << i)) != 0) { rows[i] = U32(p); p += 4; }
        Func<int, int> idx = t => rows[t] > 0xffff ? 4 : 2;
        Func<int, int[], int> coded = (bits, ts) => {
            foreach (int t in ts) if (rows[t] >= 1 << (16 - bits)) return 4;
            return 2;
        };
        Func<int, int, int> val = (o, w) => w == 4 ? U32(o) : U16(o);
        Func<int, string> s_ = o => {
            int a = strings + val(o, str), e = a;
            while (f[e] != 0) e++;
            return Encoding.UTF8.GetString(f, a, e - a);
        };
        // The contract assemblies those types come from.
        for (int o = strings + 1, e = o; o < f.Length && e - strings < (heaps & 1) * 1000000 + 200000; o = e + 1)
        {
            for (e = o; e < f.Length && f[e] != 0; e++) { }
            string w = Encoding.UTF8.GetString(f, o, e - o);
            if (w.StartsWith("Windows.") && w.EndsWith("Contract") || w.StartsWith("System.Runtime.") && w.EndsWith("WindowsRuntime"))
                found["contract " + w] = Path.GetFileName(path);
        }
        int scope = coded(2, new[] { 0, 0x1a, 0x23, 1 }), tdor = coded(2, new[] { 2, 1, 0x1b });
        int parent = coded(3, new[] { 2, 1, 0x1a, 6, 0x1b });
        var size = new int[11];
        size[0] = 2 + str + 3 * guid;
        size[1] = scope + 2 * str;
        size[2] = 4 + 2 * str + tdor + idx(4) + idx(6);
        size[4] = 2 + str + blob;
        size[6] = 8 + str + blob + idx(8);
        size[8] = 4 + str;
        size[9] = idx(2) + tdor;
        size[10] = parent + str + blob;
        var start = new int[11];
        for (int t = 0; t < 11; t++) { start[t] = p; p += rows[t] * size[t]; }
        var types = new Dictionary<int, string>();
        for (int r = 0; r < rows[1]; r++)
        {
            int o = start[1] + r * size[1];
            string name = s_(o + scope), ns = s_(o + scope + str);
            if (ns == "Windows" || ns.StartsWith("Windows.") || name == "WindowsRuntimeSystemExtensions")
            {
                types[r + 1] = ns + "." + name;
                found[ns + "." + name] = Path.GetFileName(path);
            }
        }
        for (int r = 0; r < rows[10]; r++)
        {
            int o = start[10] + r * size[10], c = val(o, parent);
            string type;
            if ((c & 7) != 1 || !types.TryGetValue(c >> 3, out type)) continue;
            int b = blobs + val(o + parent + str, blob), len = f[b];
            var hex = new StringBuilder();
            for (int i = 0; i < len && i < 60; i++) hex.Append(f[b + 1 + i].ToString("x2"));
            found[type + "::" + s_(o + parent) + " " + hex] = Path.GetFileName(path);
        }
    }

    static int Main(string[] args)
    {
        var found = new SortedDictionary<string, string>(StringComparer.Ordinal);
        foreach (string path in Directory.GetFiles(args[0], "*.*"))
        {
            if (!path.EndsWith(".dll") && !path.EndsWith(".exe")) continue;
            try { Read(path, found); }
            catch { }
        }
        foreach (var e in found) Console.WriteLine("ref " + e.Key + "  [" + e.Value + "]");
        Console.WriteLine("refs " + found.Count);
        return 0;
    }
}
