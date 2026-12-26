import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.ProtocolPathEntry;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.TreeMap;
import java.util.stream.Stream;

/**
 * Whole connections with made up packets between two versions.
 *
 * {@code session <client> <server>}, then for each packet {@code >to-client <packet>} or {@code >to-server <packet>} and what came
 * of it, see Session. A session ends with its first error.
 */
final class Sessions {
    private static final int TARGETS_PER_SESSION = 12;
    private static final int TRIES = 12;
    /** Longer packets are random data with a large length in front, which says nothing more than a short one */
    private static final int MAX_BYTES = 3000;

    private record Packet(Direction direction, byte[] bytes) {
    }

    private record Target(State state, PacketType type, Direction direction) {
    }

    private final ProtocolManager manager;
    private final ProtocolVersion client, server;
    private final Answers out;
    private final Random random;
    private final List<Dictionary> dictionaries;
    /** Kind of packet -> how often it came through */
    private final Map<String, Integer> valid = new TreeMap<>();

    private Sessions(final ProtocolManager manager, final ProtocolVersion client, final ProtocolVersion server, final Answers out) throws Exception {
        this.manager = manager;
        this.client = client;
        this.server = server;
        this.out = out;
        this.random = new Random(client.getVersion() * 1000L + server.getVersion());
        // ViaBackwards uses the data of ViaVersion's step in the other direction
        this.dictionaries = Dictionary.of(Stream.of(manager.getProtocolPath(client, server), manager.getProtocolPath(server, client))
            .filter(Objects::nonNull).flatMap(List::stream).<Protocol<?, ?, ?, ?>>map(ProtocolPathEntry::protocol).toList());
    }

    static void write(final Path file, final ProtocolManager manager, final String client, final String server, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            final var sessions = new Sessions(manager, ProtocolVersion.getClosest(client), ProtocolVersion.getClosest(server), out);
            final List<Target> targets = sessions.targets();
            for (int i = 0; i < effort; i++) {
                Collections.shuffle(targets, sessions.random);
                for (int from = 0; from < targets.size(); from += TARGETS_PER_SESSION) {
                    sessions.play(targets.subList(from, Math.min(from + TARGETS_PER_SESSION, targets.size())));
                }
            }
            final List<String> never = targets.stream().map(Sessions::name).filter(it -> !sessions.valid.containsKey(it)).toList();
            System.err.printf("%s on %s: %d kinds of packets, never valid: %s%n", client, server, targets.size(), never);
        }
    }

    private static String name(final Target target) {
        return target.state + " " + target.type.getName();
    }

    private List<Target> targets() {
        final var path = manager.getProtocolPath(client, server);
        final var fromServer = path.getLast().protocol().getPacketTypesProvider().unmappedClientboundPacketTypes();
        final var fromClient = path.getFirst().protocol().getPacketTypesProvider().unmappedServerboundPacketTypes();
        final List<Target> targets = new ArrayList<>();
        fromServer.forEach((state, types) -> types.types().forEach(it -> targets.add(new Target(state, it, Direction.CLIENTBOUND))));
        fromClient.forEach((state, types) -> types.types().forEach(it -> targets.add(new Target(state, it, Direction.SERVERBOUND))));
        targets.sort(java.util.Comparator.comparing((Target it) -> it.state).thenComparing(it -> it.direction).thenComparing(it -> it.type.getId()));
        return targets;
    }

    /** A login, some packets of the configuration, and some of the game */
    private void play(final List<Target> targets) {
        final List<Packet> played = new ArrayList<>();
        out.line("session", client.getVersion(), server.getVersion());
        if (!record(played, new Packet(Direction.SERVERBOUND, handshake()))) return;
        if (!invented(played, Direction.SERVERBOUND, 0, null)) return; // Hello
        if (!invented(played, Direction.CLIENTBOUND, 2, null)) return; // Login finished
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) {
            if (!invented(played, Direction.SERVERBOUND, 3, null)) return; // Login acknowledged
        }
        if (!all(played, targets, State.CONFIGURATION)) return;
        if (session(played).getProtocolInfo().getServerState() == State.CONFIGURATION) {
            if (!finishConfiguration(played, Direction.CLIENTBOUND)) return;
        }
        if (session(played).getProtocolInfo().getClientState() == State.CONFIGURATION) {
            if (!finishConfiguration(played, Direction.SERVERBOUND)) return;
        }
        all(played, targets, State.PLAY);
    }

    private boolean finishConfiguration(final List<Packet> played, final Direction direction) {
        final var path = manager.getProtocolPath(client, server);
        final var protocol = (direction == Direction.CLIENTBOUND ? path.getLast() : path.getFirst()).protocol();
        final PacketType type = direction == Direction.CLIENTBOUND
            ? protocol.getPacketTypesProvider().unmappedClientboundType(State.CONFIGURATION, "FINISH_CONFIGURATION")
            : protocol.getPacketTypesProvider().unmappedServerboundType(State.CONFIGURATION, "FINISH_CONFIGURATION");
        return invented(played, direction, type.getId(), null);
    }

    private boolean all(final List<Packet> played, final List<Target> targets, final State state) {
        for (final Target target : targets) {
            if (target.state != state) continue;
            // Some packets change the state
            if (session(played).getProtocolInfo().getState(target.direction) != state) continue;
            if (!invented(played, target.direction, target.type.getId(), target)) return false;
        }
        return true;
    }

    /** Tries until a packet comes through. {@code false} if the session has ended with an error, some do. */
    private boolean invented(final List<Packet> played, final Direction direction, final int id, final Target target) {
        for (int i = 0; i < TRIES; i++) {
            final Inventing body = new Inventing(random, MAX_BYTES, dictionaries);
            final byte[] made = session(played).invent(direction, id, body);
            // Bytes that nobody has asked for have to stay
            final byte[] bytes = java.util.Arrays.copyOf(made, made.length + (random.nextInt(4) == 0 ? random.nextInt(4) : 0));
            final Packet packet = new Packet(direction, bytes);
            final var events = session(played).play(direction, bytes);
            final boolean error = events.stream().anyMatch(it -> it[0].equals("=error"));
            if (error && random.nextInt(10) != 0) continue;
            if (!record(played, packet)) return false;
            if (target != null) valid.merge(name(target), 1, Integer::sum);
            return true;
        }
        return true;
    }

    /** Writes the packet down with what Via makes of it, after everything that was played before */
    private boolean record(final List<Packet> played, final Packet packet) {
        out.line(packet.direction == Direction.CLIENTBOUND ? ">to-client" : ">to-server", packet.bytes);
        final Session session = session(played);
        boolean error = false;
        for (final Object[] event : session.play(packet.direction, packet.bytes)) {
            out.line(event);
            error |= event[0].equals("=error");
        }
        if (error) return false;
        final var info = session.getProtocolInfo();
        out.line("state", info.getServerState(), info.getClientState());
        played.add(packet);
        return true;
    }

    /** A new session in which these packets were played */
    private Session session(final List<Packet> played) {
        final Session session = new Session(server);
        played.forEach(it -> session.play(it.direction, it.bytes));
        return session;
    }

    private byte[] handshake() {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, 0);
        Types.VAR_INT.writePrimitive(packet, client.getVersion());
        Types.STRING.write(packet, "localhost");
        packet.writeShort(25565);
        Types.VAR_INT.writePrimitive(packet, random.nextInt(4) == 0 ? 3 : 2);
        return ByteBufUtil.getBytes(packet);
    }
}
