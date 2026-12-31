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

    public static UUID randomUUID() {
        return new UUID((RANDOM & 0xffffffffffff0fffL) | 0x4000L, ((RANDOM & 0x3fffffffffffffffL) | 0x8000000000000000L) + timesAsked("storeClickEvent"));
    }
}
