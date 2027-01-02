// Temporary: can a .NET Framework program make HTTPS requests under Wine Mono?
using System;
using System.Net;
using System.Security.Cryptography.X509Certificates;

static class Probe
{
    static void Main()
    {
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
        foreach (string url in new[] { "https://www.microsoft.com/", "https://api.powerbi.com/", "https://www.google.com/", "https://github.com/" })
        {
            try
            {
                var r = (HttpWebRequest)WebRequest.Create(url);
                using (r.GetResponse()) Console.WriteLine("tls ok " + url);
            }
            catch (WebException e)
            {
                Console.WriteLine("tls " + e.Status + " " + url);
            }
        }
        var store = new X509Store(StoreName.Root, StoreLocation.LocalMachine);
        store.Open(OpenFlags.ReadOnly);
        Console.WriteLine("tls roots " + store.Certificates.Count);
    }
}
