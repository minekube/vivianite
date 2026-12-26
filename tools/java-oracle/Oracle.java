import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.io.File;
import java.nio.file.Path;
import java.util.SplittableRandom;

/**
 * Writes down what the real Via does: {@code Oracle <folder of Via> <folder for the answers> <effort>}.
 *
 * The same effort gives the same answers. The small one is stored in the repository for the tests, a larger one finds more.
 */
public final class Oracle {
    public static void main(final String[] args) throws Exception {
        final Path answers = Path.of(args[1]);
        final int effort = Integer.parseInt(args[2]);
        try {
            ViaHost.start(new File(args[0]));
            nbt(answers.resolve("nbt.txt"), effort);
        } catch (final Throwable e) {
            // Threads of Via would keep the process alive
            e.printStackTrace();
            System.exit(1);
        }
        System.exit(0);
    }

    /** {@code <named|unnamed> <input> <what it is written as, or "error">} */
    private static void nbt(final Path file, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            for (int i = 0; i < effort * 100; i++) {
                final boolean named = i % 4 == 0;
                final Inventing input = new Inventing(new SplittableRandom(i), 1 << 12);
                // 0 is no tag, 13 doesn't exist, and compounds are what is really sent
                if (named) input.writeBytes(new byte[]{10, 0, 0});
                else if (i % 4 == 1) input.writeByte(10);
                else if (i % 4 == 2) input.writeBytes(new byte[]{9, 10}); // Where tags of several kinds are hidden
                else input.writeByte(i % 14);
                final byte[] output = named ? again(Types.NAMED_COMPOUND_TAG, input) : again(Types.TAG, input);
                // Errors are most of it, and one in ten is enough
                if (output == null && i % 10 != 0) continue;
                out.line(named ? "named" : "unnamed", input.bytes(), output == null ? "error" : output);
            }
        }
    }

    /** Reads and writes a value, {@code null} if it can't */
    private static <T> byte[] again(final Type<T> type, final ByteBuf input) {
        final ByteBuf output = Unpooled.buffer();
        try {
            type.write(output, type.read(input));
        } catch (final Exception e) {
            return null;
        }
        return ByteBufUtil.getBytes(output);
    }
}
