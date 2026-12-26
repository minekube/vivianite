import java.math.BigInteger;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.spec.NamedParameterSpec;
import java.security.spec.RSAPublicKeySpec;
import java.security.spec.XECPrivateKeySpec;
import java.security.spec.XECPublicKeySpec;
import java.util.Random;

/** Keys that are valid and the same in every run. Nothing is secret about them. */
final class LoginKeys {
    /** The public one is that of the base point, not the one of the private key */
    static KeyPair x25519() {
        try {
            final KeyFactory factory = KeyFactory.getInstance("XDH");
            return new KeyPair(factory.generatePublic(new XECPublicKeySpec(NamedParameterSpec.X25519, BigInteger.valueOf(9))),
                factory.generatePrivate(new XECPrivateKeySpec(NamedParameterSpec.X25519, new byte[32])));
        } catch (final GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    static byte[] rsa() {
        try {
            final BigInteger modulus = new BigInteger(1024, new Random(1)).setBit(1023).setBit(0);
            return KeyFactory.getInstance("RSA").generatePublic(new RSAPublicKeySpec(modulus, BigInteger.valueOf(65537))).getEncoded();
        } catch (final GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }
}
