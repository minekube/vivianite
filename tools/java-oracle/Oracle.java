import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.version.VersionProvider;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.io.File;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.List;
import java.util.SplittableRandom;

/**
 * Writes down what the real Via does: {@code Oracle <folder of Via> <folder for the answers> <effort>}.
 *
 * The same effort gives the same answers. The small one is stored in the repository for the tests, a larger one finds more.
 */
public final class Oracle {
    /** Client and server. Every step that is ported has to be here on its own, and some long chains. */
    private static final String[][] PAIRS = {{"26.4.1", "26.4"}, {"26.4", "26.4.1"}};

    public static void main(final String[] args) throws Exception {
        final Path answers = Path.of(args[1]);
        final int effort = Integer.parseInt(args[2]);
        try {
            final ProtocolManager manager = ViaHost.start(new File(args[0]));
            Tables.paths(answers.resolve("paths.txt"), manager);
            Tables.packets(answers.resolve("packets.txt"), manager);
            Tables.handlers(answers.resolve("handlers.txt"), manager);
            Mappings.write(answers.resolve("mappings.txt"), manager);
            nbt(answers.resolve("nbt.txt"), effort);
            types(answers.resolve("types.txt"), effort);
            Via.getManager().getProviders().use(VersionProvider.class, new Session.Versions());
            for (final String[] pair : PAIRS) {
                Sessions.write(answers.resolve("sessions-" + pair[0] + "-on-" + pair[1] + ".txt"), manager, pair[0], pair[1], (effort + 4) / 5);
            }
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
                final Inventing input = new Inventing(new SplittableRandom(i), 1 << 12, List.of());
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

    /** {@code <name> <input> <what it is written as, or "error">} for each type in Types */
    private static void types(final Path file, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            for (final Field field : Types.class.getFields()) {
                if (!Type.class.isAssignableFrom(field.getType()) || field.isAnnotationPresent(Deprecated.class)) continue;
                for (int i = 0; i < effort; i++) {
                    final var random = new SplittableRandom(i * 1000L + field.getName().hashCode());
                    final Inventing input = new Inventing(random, 2000, List.of());
                    // Some types look how much there is
                    if (i % 4 == 0) for (int j = random.nextInt(20); j > 0; j--) input.writeByte(random.nextInt(256));
                    final byte[] output = again((Type<?>) field.get(null), input);
                    if (output == null && i % 4 != 0) continue;
                    final byte[] bytes = output == null ? input.bytes() : ByteBufUtil.getBytes(input, 0, input.readerIndex());
                    out.line(field.getName(), bytes, output == null ? "error" : output);
                }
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
