package tiller.phone.picture

import java.security.KeyStore
import java.security.cert.CertificateFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.TrustManagerFactory

private const val AUTHORITIES_OF_THE_PHONE = "AndroidCAStore"
private const val COMES_WITH_THE_PHONE = "system:"

fun socketsThatTrust(authority: String): SSLSocketFactory {
    val phones = KeyStore.getInstance(AUTHORITIES_OF_THE_PHONE).apply { load(null) }
    val trusted = KeyStore.getInstance(KeyStore.getDefaultType()).apply { load(null) }
    val own = CertificateFactory.getInstance("X.509").generateCertificates(authority.byteInputStream())

    phones
        .aliases()
        .asSequence()
        .filter { it.startsWith(COMES_WITH_THE_PHONE) }
        .forEach { trusted.setCertificateEntry(it, phones.getCertificate(it)) }
    own.forEachIndexed { index, certificate -> trusted.setCertificateEntry("own-$index", certificate) }

    val managers = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(trusted) }

    return SSLContext.getInstance("TLS").apply { init(null, managers.trustManagers, null) }.socketFactory
}
