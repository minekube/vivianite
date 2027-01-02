import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.minecraft.Vector3d;
import com.viaversion.viaversion.api.minecraft.entities.EntityType;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.ProtocolPathEntry;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.protocol.version.VersionProvider;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.rewriter.EntityRewriter;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import io.netty.handler.codec.DecoderException;
import java.io.File;
import java.lang.management.ManagementFactory;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;

/**
 * How entities move, from the newest server to clients that are many steps away.
 *
 * The steps between aren't all ported, so nobody logs in here: both sides are in the game at once, and each step is told which
 * entities there are. {@code chain <client> <server>}, {@code entity <step> <id> <type>}, then packets as in Sessions.
 *
 * {@code Chains <folder of Via> <seconds> <file>} measures the time and the garbage of a packet instead, and writes the packets down for
 * the example {@code measure} of the crate: {@code <client> <server> <kind of packet> <packet>...}.
 */
final class Chains {
    private static final ProtocolVersion SERVER = ProtocolVersion.getClosest("26.4.1");
    /** 5, 25 and all steps away */
    static final List<String> CLIENTS = List.of("1.21.11", "1.21.7", "1.18.2", "1.13.2", "1.8.x");
    private static final List<String> ENTITIES = List.of("PIG", "BOAT", "PAINTING", "CUSHION", "ITEM");
    private static final List<String> PACKETS =
        List.of("MOVE_ENTITY_POS", "MOVE_ENTITY_POS_ROT", "MOVE_ENTITY_ROT", "ROTATE_HEAD", "ENTITY_POSITION_SYNC", "SET_ENTITY_MOTION");

    private final ProtocolManager manager;
    private final Random random;

    private Chains(final ProtocolManager manager, final long seed) {
        this.manager = manager;
        this.random = new Random(seed);
    }

    static void write(final Path answers, final ProtocolManager manager, final int effort) throws Exception {
        for (final String name : CLIENTS) {
            final ProtocolVersion client = ProtocolVersion.getClosest(name);
            final var chains = new Chains(manager, client.getVersion());
            try (var out = new Answers(answers.resolve("chain-" + name + "-on-" + SERVER.getName() + ".txt"))) {
                for (int i = 0; i < effort; i++) {
                    out.line("chain", client.getVersion(), SERVER.getVersion());
                    final Session session = chains.session(client, out);
                    for (int packets = 0; packets < 40; packets++) {
                        final byte[] packet = chains.packet(PACKETS.get(chains.random.nextInt(PACKETS.size())), true);
                        out.line(">to-client", packet);
                        final var events = session.play(Direction.CLIENTBOUND, packet);
                        events.forEach(out::line);
                        if (events.stream().anyMatch(it -> it[0].equals("=error"))) throw new IllegalStateException("A packet of a chain failed");
                        out.line("state", session.getProtocolInfo().getServerState(), session.getProtocolInfo().getClientState());
                    }
                    session.close();
                }
            }
        }
    }

    private Session session(final ProtocolVersion client, final Answers out) {
        final var session = new Session(SERVER);
        final List<Protocol> path = new ArrayList<>(manager.getProtocolPath(client, SERVER).stream().map(ProtocolPathEntry::protocol).toList());
        session.getProtocolInfo().setProtocolVersion(client);
        session.getProtocolInfo().setServerProtocolVersion(SERVER);
        session.getProtocolInfo().getPipeline().add(path);
        session.getProtocolInfo().setClientState(State.PLAY);
        session.getProtocolInfo().setServerState(State.PLAY);
        for (final Protocol<?, ?, ?, ?> protocol : path) {
            final var tracker = session.getEntityTracker(protocol);
            if (tracker == null) continue;
            for (int id = 0; id < ENTITIES.size(); id++) {
                final EntityType type = type((EntityRewriter<?, ?>) protocol.getEntityRewriter(), ENTITIES.get(id));
                tracker.addEntity(id, type);
                if (out != null) out.line("entity", protocol.getClass().getSimpleName(), id, ((Enum<?>) type).name());
            }
        }
        return session;
    }

    /** A pig where there is no such thing yet */
    private static EntityType type(final EntityRewriter<?, ?> rewriter, final String name) {
        EntityType pig = null;
        for (int id = 0; id < 250; id++) {
            final EntityType type = rewriter.typeFromId(id);
            if (type == null) continue;
            if (((Enum<?>) type).name().equals(name)) return type;
            if (((Enum<?>) type).name().equals("PIG")) pig = type;
        }
        return pig;
    }

    /** As the server writes it. Without {@code isOdd} it is what a server usually sends. */
    private byte[] packet(final String name, final boolean isOdd) {
        final var types = manager.getProtocolPath(ProtocolVersion.getClosest("26.4"), SERVER).getLast().protocol().getPacketTypesProvider();
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, types.unmappedClientboundType(State.PLAY, name).getId());
        // One more than there are, which no step knows
        Types.VAR_INT.writePrimitive(packet, random.nextInt(isOdd ? ENTITIES.size() + 1 : 1));
        switch (name) {
            case "MOVE_ENTITY_POS", "MOVE_ENTITY_POS_ROT" -> {
                final int steps = isOdd ? random.nextInt(4) : 0;
                Types.VAR_INT.writePrimitive(packet, steps << 1 | random.nextInt(2));
                if (steps > 0) packet.writeBoolean(random.nextBoolean()); // Whether it starts at once
                for (int i = 0; i < Math.max(steps, 1); i++) {
                    if (steps > 0) Types.VAR_INT.writePrimitive(packet, random.nextInt(5));
                    for (int axis = 0; axis < 3; axis++) packet.writeShort(isOdd && random.nextBoolean() ? random.nextInt() : random.nextInt(-2000, 2000));
                }
                if (name.endsWith("_ROT")) packet.writeShort(random.nextInt());
            }
            case "MOVE_ENTITY_ROT" -> {
                packet.writeBoolean(random.nextBoolean());
                packet.writeShort(random.nextInt());
            }
            case "ROTATE_HEAD" -> packet.writeByte(random.nextInt());
            case "ENTITY_POSITION_SYNC" -> {
                final int kind = isOdd ? random.nextInt(2) : 0;
                Types.VAR_INT.writePrimitive(packet, kind);
                final int steps = kind == 0 ? 1 : random.nextInt(4);
                if (kind != 0) Types.VAR_INT.writePrimitive(packet, steps);
                for (int i = 0; i < steps; i++) {
                    for (int axis = 0; axis < 3; axis++) packet.writeDouble((random.nextDouble() - 0.5) * (random.nextInt(8) == 0 ? 1e10 : 1000));
                    if (kind != 0) Types.VAR_INT.writePrimitive(packet, random.nextInt(4));
                }
                if (kind != 0) packet.writeBoolean(random.nextBoolean()); // Whether it starts at once
                packet.writeFloat((random.nextFloat() - 0.5F) * 1000);
                packet.writeFloat((random.nextFloat() - 0.5F) * 180);
                packet.writeFloat((random.nextFloat() - 0.5F) * 1000);
                packet.writeBoolean(random.nextBoolean());
            }
            default -> Types.LOW_PRECISION_VECTOR.write(packet, new Vector3d(motion(isOdd), motion(isOdd), motion(isOdd)));
        }
        return ByteBufUtil.getBytes(packet);
    }

    private double motion(final boolean isOdd) {
        return random.nextInt(4) == 0 ? 0 : (random.nextDouble() - 0.5) * (isOdd && random.nextInt(4) == 0 ? 50 : 1);
    }

    private static byte[][] packets(final ProtocolManager manager, final String kind) {
        final var chains = new Chains(manager, 1);
        final byte[][] packets = new byte[64][];
        for (int i = 0; i < packets.length; i++) packets[i] = chains.packet(kind, false);
        return packets;
    }

    /** {@code <client> <steps> <kind of packet> <nanoseconds> <bytes of garbage>}, both for one packet */
    public static void main(final String[] args) {
        try {
            measure(new File(args[0]), Double.parseDouble(args[1]), Path.of(args[2]));
        } catch (final Throwable e) {
            e.printStackTrace();
            System.exit(1);
        }
        System.exit(0);
    }

    private static void measure(final File folder, final double seconds, final Path file) throws Exception {
        final ProtocolManager manager = ViaHost.start(folder);
        Via.getManager().getProviders().use(VersionProvider.class, new Session.Versions());
        final long part = (long) (seconds * 1e9 / (2 * CLIENTS.size() * PACKETS.size()));
        final var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
        try (var out = new Answers(file)) {
            for (final String name : CLIENTS) {
                for (final String kind : PACKETS) {
                    final List<Object> line = new ArrayList<>(List.of(ProtocolVersion.getClosest(name).getVersion(), SERVER.getVersion(), kind));
                    line.addAll(List.of((Object[]) packets(manager, kind)));
                    out.line(line.toArray());
                }
            }
        }
        // The first round only warms up
        for (final boolean isWarm : new boolean[]{false, true}) {
            for (final String name : CLIENTS) {
                final ProtocolVersion client = ProtocolVersion.getClosest(name);
                final int steps = manager.getProtocolPath(client, SERVER).size();
                for (final String kind : PACKETS) {
                    final byte[][] packets = packets(manager, kind);
                    final Session session = new Chains(manager, 1).session(client, null);
                    final ByteBuf buffer = Unpooled.buffer(256);
                    long count = 0;
                    final long garbage = threads.getCurrentThreadAllocatedBytes(), start = System.nanoTime();
                    // Other programs run too, so the fastest batch is what counts
                    long fastest = Long.MAX_VALUE, before = start, now;
                    do {
                        for (int i = 0; i < 64 * 16; i++) {
                            buffer.clear().writeBytes(packets[i & 63]);
                            session.transformIncoming(buffer.alloc(), buffer, DecoderException::new).release();
                        }
                        count += 64 * 16;
                        now = System.nanoTime();
                        fastest = Math.min(fastest, now - before);
                        before = now;
                    } while (now - start < part);
                    if (isWarm) System.out.printf(java.util.Locale.ROOT, "%s %d %s %.0f %d%n", name, steps, kind, fastest / (64.0 * 16),
                        (threads.getCurrentThreadAllocatedBytes() - garbage) / count);
                    session.close();
                }
            }
        }
    }
}
