// Writes the CA bundle (PEM) as a BKS KeyStore, the default type on ART:
// wolfJSSE, the TLS of ATL's apps, loads its trusted roots from
// /etc/ssl/certs/java/cacerts with that type. Run with Bouncy Castle on the
// class path: java -cp bcprov.jar CaStore.java <bundle.pem> <out>
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.security.KeyStore;
import java.security.Security;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;

public class CaStore {
    public static void main(String[] args) throws Exception {
        Security.addProvider((java.security.Provider) Class.forName("org.bouncycastle.jce.provider.BouncyCastleProvider")
            .getDeclaredConstructor().newInstance());
        KeyStore ks = KeyStore.getInstance("BKS", "BC");
        ks.load(null, null);
        CertificateFactory cf = CertificateFactory.getInstance("X.509");
        int n = 0;
        try (FileInputStream in = new FileInputStream(args[0])) {
            for (Certificate c : cf.generateCertificates(in)) {
                X509Certificate x = (X509Certificate) c;
                ks.setCertificateEntry("ca" + n++ + ":" + x.getSubjectX500Principal().getName().hashCode(), x);
            }
        }
        try (FileOutputStream out = new FileOutputStream(args[1])) {
            ks.store(out, "changeit".toCharArray());
        }
        System.out.println(n + " CA certificates in " + args[1]);
    }
}
