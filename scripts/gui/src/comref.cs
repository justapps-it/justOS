/* A COM interface a function gives back through a "ref" parameter: .NET writes
 * it to the variable. Power BI asks urlmon for its Internet session so. */
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("79eac9e7-baf9-11ce-8c82-00aa004ba90b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IInternetSession { }

static class Program
{
    [DllImport("urlmon.dll", EntryPoint = "CoInternetGetSession")]
    static extern int ByRef(uint mode, ref IInternetSession session, uint reserved);
    [DllImport("urlmon.dll", EntryPoint = "CoInternetGetSession")]
    static extern int ByOut(uint mode, out IInternetSession session, uint reserved);
    [DllImport("urlmon.dll", EntryPoint = "CoInternetGetSession")]
    static extern int ByRefInOut(uint mode, [In, Out] ref IInternetSession session, uint reserved);

    static void Show(string how, int hr, IInternetSession s)
    {
        Console.WriteLine("comref {0}: {1:x8} {2}", how, hr, s == null ? "null" : "object");
    }

    static void Main()
    {
        IInternetSession a = null, b, c = null;
        int hr = ByRef(0, ref a, 0);
        Show("ref", hr, a);
        hr = ByOut(0, out b, 0);
        Show("out", hr, b);
        hr = ByRefInOut(0, ref c, 0);
        Show("in-out-ref", hr, c);
        Console.WriteLine("comref-done");
    }
}
