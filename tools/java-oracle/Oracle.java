import com.viaversion.viabackwards.protocol.v1_20_5to1_20_3.provider.TransferProvider;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.ConnectionOptionsProvider;
import com.viaversion.viarewind.api.type.RewindTypes;
import com.viaversion.viarewind.protocol.v1_8to1_7_6_10.provider.CompressionHandlerProvider;
import com.viaversion.viaversion.protocols.v1_8to1_9.provider.CompressionProvider;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.version.VersionProvider;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.KeyExchangeProvider;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.LegacyKeyExchangeProvider;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.io.File;
import java.lang.reflect.Field;
import java.nio.file.Path;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import java.nio.file.Files;
import java.util.HexFormat;
import java.util.List;
import java.util.SplittableRandom;

/**
 * Writes down what the real Via does: {@code Oracle <folder of Via> <folder for the answers> <effort> [<client>-on-<server>]}.
 * With a pair of versions it only writes their sessions, with {@code components} or {@code connections}
 * only that file, with {@code chains} those and the records, with {@code registries} what {@link Registries} has, and with {@code tables} everything that isn't a session.
 *
 * The same effort gives the same answers. The small one is stored in the repository for the tests, a larger one finds more.
 */
public final class Oracle {
    /** Client and server. Every step that is ported has to be here on its own, and some long chains. */
    private static final String[][] PAIRS = {
        {"26.4.1", "26.4"}, {"26.4", "26.4.1"}, {"26.4", "26.3"}, {"26.3", "26.4"}, {"26.3", "26.2"}, {"26.2", "26.3"}, {"26.2", "26.1"}, {"26.1", "26.2"},
        {"26.1", "1.21.11"}, {"1.21.11", "26.1"}, {"1.21.11", "1.21.9"}, {"1.21.9", "1.21.11"},
        {"1.21.9", "1.21.7"}, {"1.21.7", "1.21.9"}, {"1.21.6", "1.21.7"}, {"1.21.7", "1.21.6"}, {"1.21.6", "1.21.5"}, {"1.21.5", "1.21.6"}, {"1.21.4", "1.21.5"}, {"1.21.5", "1.21.4"},
        {"1.21.2", "1.21.4"}, {"1.21.4", "1.21.2"}, {"1.21", "1.21.2"}, {"1.21.2", "1.21"}, {"1.20.5", "1.21"}, {"1.21", "1.20.5"}, {"1.20.3", "1.20.5"}, {"1.20.5", "1.20.3"},
        {"1.20.2", "1.20.3"}, {"1.20.3", "1.20.2"}, {"1.20", "1.20.2"}, {"1.20.2", "1.20"}, {"1.19.4", "1.20"}, {"1.20", "1.19.4"},
        {"1.19.3", "1.19.4"}, {"1.19.4", "1.19.3"}, {"1.19.1", "1.19.3"}, {"1.19.3", "1.19.1"}, {"1.19", "1.19.1"}, {"1.19.1", "1.19"},
        {"1.18.2", "1.19"}, {"1.19", "1.18.2"}, {"1.18", "1.18.2"}, {"1.18.2", "1.18"}, {"1.17.1", "1.18"}, {"1.18", "1.17.1"}, {"1.17", "1.17.1"}, {"1.17.1", "1.17"}, {"1.16.4", "1.17"}, {"1.17", "1.16.4"},
        {"1.16.3", "1.16.4"}, {"1.16.4", "1.16.3"}, {"1.16.2", "1.16.3"}, {"1.16.3", "1.16.2"}, {"1.16.1", "1.16.2"}, {"1.16.2", "1.16.1"}, {"1.16", "1.16.1"}, {"1.16.1", "1.16"},
        {"1.15.2", "1.16"}, {"1.16", "1.15.2"}, {"1.15.1", "1.15.2"}, {"1.15.2", "1.15.1"}, {"1.15", "1.15.1"}, {"1.15.1", "1.15"}, {"1.14.4", "1.15"}, {"1.15", "1.14.4"},
        {"1.14.3", "1.14.4"}, {"1.14.4", "1.14.3"}, {"1.14.2", "1.14.3"}, {"1.14.3", "1.14.2"}, {"1.14.1", "1.14.2"}, {"1.14.2", "1.14.1"}, {"1.14", "1.14.1"}, {"1.14.1", "1.14"}, {"1.13.2", "1.14"}, {"1.14", "1.13.2"}, {"1.13.1", "1.13.2"}, {"1.13.2", "1.13.1"}, {"1.13", "1.13.1"}, {"1.13.1", "1.13"},
        {"1.12.2", "1.13"}, {"1.13", "1.12.2"},
        {"1.7.2-1.7.5", "1.7.6-1.7.10"}, {"1.7.6-1.7.10", "1.8.x"}, {"1.7.2-1.7.5", "1.8.x"}, {"1.8.x", "1.9"}, {"1.9", "1.8.x"}, {"1.9", "1.9.1"}, {"1.9.1", "1.9"}, {"1.9.2", "1.9.3"}, {"1.9.3", "1.9.2"}, {"1.9.3", "1.10"}, {"1.10", "1.9.3"}, {"1.10", "1.11"}, {"1.11", "1.10"}, {"1.11", "1.11.1"}, {"1.11.1", "1.11"}, {"1.11.1", "1.12"}, {"1.12", "1.11.1"}, {"1.12", "1.12.1"}, {"1.12.1", "1.12"}, {"1.12.1", "1.12.2"}, {"1.12.2", "1.12.1"},
        // The hashes of items go through steps that keep them for the one before 1.21.5
        {"1.21.2", "1.21.5"},
        // Clients of 1.21.2 say in another order where the server has put them, and until 1.18.1 they leave without the tags that they need
        {"1.21.2", "26.3"}, {"1.18", "26.4"},
        // All steps there are, one after the other
        {"1.7.2-1.7.5", "26.4.1"}, {"26.4.1", "1.8.x"},
    };

    /** Each step that reads registries in which something is new to the client, and those who get through several of them */
    private static final String[][] REGISTRIES = {{"26.3", "26.4"}, {"26.2", "26.3"}, {"26.1", "26.2"}, {"1.21.11", "26.1"}, {"1.21.9", "1.21.11"}, {"1.21.7", "1.21.9"},
        {"1.21.6", "1.21.7"}, {"1.21.5", "1.21.6"}, {"1.21.4", "1.21.5"}, {"1.21.2", "1.21.4"}, {"1.21", "1.21.2"}, {"1.20.5", "1.21"},
        {"1.21.11", "26.4.1"}, {"1.21.9", "26.4.1"}, {"1.21.4", "26.4.1"}, {"1.21", "26.4.1"}, {"1.20.3", "26.4.1"}, {"1.8.x", "26.4.1"}, {"1.21", "1.21.11"}};

    /** Those of the ported steps that change the components of items */
    private static final String[][] COMPONENTS = {{"26.4", "26.3"}, {"26.3", "26.4"}, {"26.3", "26.2"}, {"26.2", "26.3"},
        {"26.2", "26.1"}, {"26.1", "26.2"},
        {"26.1", "1.21.11"}, {"1.21.11", "26.1"}, {"1.21.11", "1.21.9"}, {"1.21.9", "1.21.11"},
        {"1.21.9", "1.21.7"}, {"1.21.7", "1.21.9"}, {"1.21.6", "1.21.7"}, {"1.21.7", "1.21.6"}, {"1.21.6", "1.21.5"}, {"1.21.5", "1.21.6"}, {"1.21.4", "1.21.5"}, {"1.21.5", "1.21.4"},
        {"1.21.2", "1.21.4"}, {"1.21.4", "1.21.2"},
        {"1.21", "1.21.2"}, {"1.21.2", "1.21"}, {"1.20.5", "1.21"}, {"1.21", "1.20.5"},
        {"1.20.5", "1.20.3"}};

    public static void main(final String[] args) throws Exception {
        final Path answers = Path.of(args[1]);
        final int effort = Integer.parseInt(args[2]);
        final String only = args.length > 3 ? args[3] : null;
        try {
            Patches.write(Path.of("via"), Path.of("viaproxy.jar"), Path.of("classes"));
            final ProtocolManager manager = ViaHost.start(new File(args[0]));
            if ("components".equals(only)) {
                Components.write(answers.resolve("components.txt"), manager, COMPONENTS, (effort + 4) / 5);
                System.exit(0);
            }
            if ("connections".equals(only)) {
                BlockConnections.write(answers.resolve("connections.txt"), manager, effort);
                System.exit(0);
            }
            if (only == null || "tables".equals(only)) tables(answers, manager, effort);
            if ("tables".equals(only)) System.exit(0);
            Via.getManager().getProviders().use(VersionProvider.class, new Session.Versions());
            Via.getManager().getProviders().use(ConnectionOptionsProvider.class, new Session.Options());
            Via.getManager().getProviders().use(CompressionProvider.class, new Session.Compression());
            Via.getManager().getProviders().use(CompressionHandlerProvider.class, new Session.CompressionOfServer());
            Via.getManager().getProviders().use(KeyExchangeProvider.class, new Session.Keys());
            Via.getManager().getProviders().use(LegacyKeyExchangeProvider.class, new Session.LegacyKeys());
            Via.getManager().getProviders().use(TransferProvider.class, new Session.Transfers());
            if ("replay".equals(only)) {
                replay(Path.of(args[4]), answers.resolve("sessions-recorded.txt"));
                System.exit(0);
            }
            if (only == null || "chains".equals(only)) {
                Chains.write(answers, manager, (effort + 1) / 2);
                try (var records = Files.list(Path.of("../../tools/java-oracle/records"))) {
                    for (final Path it : records.sorted().toList()) replay(it, answers.resolve("sessions-recorded-" + it.getFileName()));
                }
            }
            if ("chains".equals(only)) System.exit(0);
            if (only == null || "registries".equals(only)) {
                for (final String[] pair : REGISTRIES) Sessions.writeRegistries(answers.resolve("sessions-registries-" + pair[0] + "-on-" + pair[1] + ".txt"), manager, pair[0], pair[1]);
            }
            if ("registries".equals(only)) System.exit(0);
            // One that is asked for doesn't have to be among them
            for (final String[] pair : only == null ? PAIRS : new String[][]{only.split("-on-")}) {
                Sessions.write(answers.resolve("sessions-" + pair[0] + "-on-" + pair[1] + ".txt"), manager, pair[0], pair[1], (effort + 4) / 5);
            }
        } catch (final Throwable e) {
            // Threads of Via would keep the process alive
            e.printStackTrace();
            System.exit(1);
        }
        System.exit(0);
    }

    /** What Java makes of a connection that the program has recorded */
    private static void replay(final Path record, final Path answers) throws Exception {
        try (var in = Files.newBufferedReader(record); var out = new Answers(answers)) {
            final String head = in.readLine();
            Settings.viaProxy(head.endsWith(" via-proxy"));
            final var server = ProtocolVersion.getProtocol(Integer.parseInt(head.split(" ")[2]));
            final var session = new Session(server);
            out.line(head);
            for (String line = in.readLine(); line != null; line = in.readLine()) {
                final String[] columns = line.split(" ");
                // The last one can be cut off, if the program was ended
                if (columns.length != 2 || columns[1].length() % 2 != 0) break;
                final byte[] bytes = HexFormat.of().parseHex(columns[1]);
                out.line(columns[0], bytes);
                final var events = session.play(switch (columns[0]) {
                    case ">tick" -> null;
                    case ">to-client" -> Direction.CLIENTBOUND;
                    default -> Direction.SERVERBOUND;
                }, bytes);
                for (final Object[] event : events) out.line(event);
                if (events.stream().anyMatch(it -> it[0].equals("=error"))) break;
                out.line("state", session.getProtocolInfo().getServerState(), session.getProtocolInfo().getClientState());
            }
        }
    }

    /** Everything that is not a session */
    private static void tables(final Path answers, final ProtocolManager manager, final int effort) throws Exception {
        Tables.paths(answers.resolve("paths.txt"), manager);
        Tables.packets(answers.resolve("packets.txt"), manager);
        Tables.handlers(answers.resolve("handlers.txt"), manager);
        Mappings.write(answers.resolve("mappings.txt"), manager);
        nbt(answers.resolve("nbt.txt"), Math.max(effort, 10)); // These cost nothing
        types(answers.resolve("types.txt"), effort);
        Texts.write(answers.resolve("texts.txt"), effort);
        Components.write(answers.resolve("components.txt"), manager, COMPONENTS, (effort + 4) / 5);
        BlockConnections.write(answers.resolve("connections.txt"), manager, effort);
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
            // The bytes at the borders of what UTF-8 allows, in any order
            final byte[] borders = HexFormat.of().parseHex("41807f8f909fa0bfc0c1c2dfe0e1ecedeeeff0f1f3f4f5f7f8ff");
            for (int i = 0; i < effort * 4; i++) {
                final var random = new SplittableRandom(i);
                final ByteBuf input = Unpooled.buffer();
                final int length = random.nextInt(1, 9);
                input.writeByte(length);
                // Most of them go on, so that there are long characters too
                for (int j = 0; j < length; j++) input.writeByte(random.nextInt(3) == 0 ? 0x80 + random.nextInt(0x40) : borders[random.nextInt(borders.length)]);
                out.line("STRING", ByteBufUtil.getBytes(input, 0, input.writerIndex()), again(Types.STRING, input));
            }
            for (int i = 0; i < effort * 20; i++) {
                final ByteBuf input = Unpooled.buffer();
                Types.STRING.write(input, new Json(new SplittableRandom(i)).any());
                final byte[] output = again(Types.COMPONENT, input.duplicate());
                out.line("COMPONENT", ByteBufUtil.getBytes(input), output == null ? "error" : output);
            }
            // What only clients before 1.8 know. A packed tag isn't equal: Java packs it in another way.
            final var fields = new java.util.ArrayList<>(List.of(Types.class.getFields()));
            for (final String name : List.of("BYTE_POSITION", "U_BYTE_POSITION", "SHORT_POSITION", "INT_POSITION", "INT_ARRAY")) fields.add(RewindTypes.class.getField(name));
            for (final Field field : fields) {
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
        } catch (final Exception | OutOfMemoryError e) { // Trusted tags have no limit, so a length can be anything
            return null;
        }
        return ByteBufUtil.getBytes(output);
    }
}
