import java.math.BigInteger;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.X509EncodedKeySpec;
import java.util.UUID;
import java.util.concurrent.ThreadLocalRandom;

/** Stands for ThreadLocalRandom in all classes of Via: each number is made of the same 64 bits, in the way of `java.rs`. */
public final class FixedRandom {
    /** The tests have it too */
    private static final long RANDOM = 0x0123_4567_89AB_CDEFL;

    private FixedRandom() {}

    public static long nextLong(final ThreadLocalRandom ignored) {
        return RANDOM;
    }

    public static int nextInt(final ThreadLocalRandom ignored) {
        return (int) (RANDOM >>> 32);
    }

    public static int nextInt(final ThreadLocalRandom random, final int bound) {
        return nextInt(random, 0, bound);
    }

    public static int nextInt(final ThreadLocalRandom ignored, final int origin, final int bound) {
        return (int) (origin + ((RANDOM >>> 1) + timesAsked("nextEntityId")) % ((long) bound - origin));
    }

    public static float nextFloat(final ThreadLocalRandom ignored) {
        return (RANDOM >>> 40) * 0x1p-24f;
    }

    public static double nextDouble(final ThreadLocalRandom ignored) {
        return (RANDOM >>> 11) * 0x1p-53;
    }

    public static boolean nextBoolean(final ThreadLocalRandom ignored) {
        return nextInt(ignored) < 0;
    }

    public static double nextGaussian(final ThreadLocalRandom ignored) {
        final double chance = nextDouble(ignored);
        return Math.sqrt(-2 * Math.log(1 - chance)) * Math.cos(2 * Math.PI * chance);
    }

    /** Whoever calls itself again because a number is taken gets the next one */
    private static long timesAsked(final String method) {
        final long calls = StackWalker.getInstance().walk(all -> all.filter(it -> it.getMethodName().equals(method)).count());
        return Math.max(calls - 1, 0);
    }

    /** `CipherUtil.encryptNonce`, whose padding is made of random numbers: `rsa.rs` has the same */
    public static byte[] encryptNonce(final byte[] publicKey, final byte[] nonce) throws GeneralSecurityException {
        final var key = (RSAPublicKey) KeyFactory.getInstance("RSA").generatePublic(new X509EncodedKeySpec(publicKey));
        final int length = (key.getModulus().bitLength() + 7) / 8;
        if (nonce.length > length - 11) throw new GeneralSecurityException("too much for the key");
        final byte[] message = new byte[length];
        message[1] = 2;
        for (int i = 0; i < length - 3 - nonce.length; i++) message[i + 2] = (byte) ((RANDOM >>> (56 - i % 8 * 8) & 0xFF) % 255 + 1);
        System.arraycopy(nonce, 0, message, length - nonce.length, nonce.length);
        final byte[] number = new BigInteger(1, message).modPow(key.getPublicExponent(), key.getModulus()).toByteArray();
        final byte[] bytes = new byte[length];
        for (int i = 0; i < Math.min(length, number.length); i++) bytes[length - 1 - i] = number[number.length - 1 - i];
        return bytes;
    }

    /** How many ticks of the game the session has had */
    static int ticks;

    /** The time at which every packet is written, the same as in the tests. It only goes on with the ticks. */
    public static long currentTimeMillis() {
        return 1_700_000_000_123L + ticks * 50L;
    }

    /** What is kept for some time is kept for so many ticks */
    public static com.google.common.cache.CacheBuilder<Object, Object> newBuilder() {
        return com.google.common.cache.CacheBuilder.newBuilder().ticker(new com.google.common.base.Ticker() {
            @Override
            public long read() {
                return ticks * 50_000_000L;
            }
        });
    }

    public static java.time.Instant now() {
        return java.time.Instant.ofEpochMilli(currentTimeMillis());
    }

    public static UUID randomUUID() {
        return new UUID((RANDOM & 0xffffffffffff0fffL) | 0x4000L, ((RANDOM & 0x3fffffffffffffffL) | 0x8000000000000000L) + timesAsked("storeClickEvent"));
    }
}
