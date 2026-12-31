import com.viaversion.viaversion.api.minecraft.BlockFace;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.Environment;
import com.viaversion.viaversion.api.minecraft.chunks.Chunk;
import com.viaversion.viaversion.api.minecraft.chunks.ChunkSection;
import com.viaversion.viaversion.api.minecraft.chunks.PaletteType;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.chunk.ChunkType1_13;
import com.viaversion.viaversion.connection.UserConnectionImpl;
import com.viaversion.viaversion.protocol.ProtocolPipelineImpl;
import com.viaversion.viaversion.protocols.v1_12_2to1_13.Protocol1_12_2To1_13;
import com.viaversion.viaversion.protocols.v1_12_2to1_13.blockconnections.BlockData;
import com.viaversion.viaversion.protocols.v1_12_2to1_13.blockconnections.ConnectionData;
import com.viaversion.viaversion.protocols.v1_12_2to1_13.blockconnections.ConnectionHandler;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * How blocks connect for a server before 1.13, in worlds that are made up. Rust makes the same ones from the same numbers, in tests/java/connections.rs, so
 * only hashes of what came out are written down. Whatever changes here has to change there.
 */
final class BlockConnections {
    private static final String HANDLERS = "com.viaversion.viaversion.protocols.v1_12_2to1_13.blockconnections.";
    /** Those that connect in another way, 1.8, 1.11.2 and 1.12.2, and one that nobody knows */
    private static final int[] SERVERS = {47, 316, 340, -1};
    private static final int STATES = 8582;
    private static final ChunkType1_13 CHUNK = ChunkType1_13.forEnvironment(Environment.NORMAL);

    private final Protocol1_12_2To1_13 protocol;
    private final Map<Integer, ConnectionHandler> handlers = new TreeMap<>();
    private final Map<Integer, BlockData> attached = new TreeMap<>();
    /** What matters for each class of handlers, by its name */
    private final List<int[]> families = new ArrayList<>();
    private final List<String> names = new ArrayList<>();
    private final int[] attaching;

    private BlockConnections(final ProtocolManager manager) throws Exception {
        protocol = manager.getProtocol(Protocol1_12_2To1_13.class);
        // One by one: the maps that Patches puts there call themselves sorted, and a TreeMap would believe it
        BlockConnections.<ConnectionHandler>map(ConnectionData.class, "connectionHandlerMap").forEach(handlers::put);
        BlockConnections.<BlockData>map(ConnectionData.class, "blockConnectionData").forEach(attached::put);
        attaching = attached.keySet().stream().mapToInt(it -> it).toArray();
    }

    @SuppressWarnings("unchecked")
    private static <T> Map<Integer, T> map(final Class<?> of, final String name) throws Exception {
        return (Map<Integer, T>) Tables.field(of, name).get(null);
    }

    @SuppressWarnings("unchecked")
    private static Collection<Integer> set(final String handler, final String name) throws Exception {
        final Object all = Tables.field(Class.forName(HANDLERS + handler), name).get(null);
        return all instanceof Map<?, ?> map ? (Collection<Integer>) map.keySet() : (Collection<Integer>) all;
    }

    static void write(final Path file, final ProtocolManager manager, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            final var all = new BlockConnections(manager);
            all.states(out);
            all.families(out);
            for (final int server : SERVERS) {
                all.around(out, server, effort);
                for (int seed = 0; seed < effort * 20; seed++) out.line("world", server, seed, all.world(server, seed));
                for (int seed = 0; seed < effort * 4; seed++) out.line("chunks", server, seed, all.chunks(server, seed));
            }
            out.line("recounted", all.recounted());
            out.line("hidden", all.hidden());
            out.line("far", all.far());
        }
    }

    /**
     * {@code state <first> <last> <handler, or "-"> <isWelcome> <occludes> <faces for each type, or "-">}, where an {@code s} behind the faces is a stair for
     * fences before 1.12
     */
    private void states(final Answers out) throws Exception {
        final Collection<Integer> occluding = set("ConnectionData", "OCCLUDING_STATES");
        String before = null;
        int first = 0;
        for (int state = 0; state <= STATES; state++) {
            final ConnectionHandler handler = handlers.get(state);
            final var faces = new StringBuilder();
            final BlockData data = attached.get(state);
            if (data != null) {
                for (int type = 0; type < 5; type++) {
                    int bits = 0;
                    for (int face = 0; face < 4; face++) if (data.connectsTo(type, BlockFace.values()[face], false)) bits |= 1 << face;
                    faces.append(Integer.toHexString(bits));
                }
                // One that attaches to nothing is the same with and without it
                if (((Map<?, ?>) Tables.field(BlockData.class, "connectData").get(data)).containsKey(5)) faces.append('s');
            }
            final String now = state == STATES ? null : (handler == null ? "-" : handler.getClass().getSimpleName()) + " " + ConnectionData.isWelcome(state) + " "
                + occluding.contains(state) + " " + (data == null ? "-" : faces);
            if (now != null && now.equals(before)) continue;
            if (before != null) out.line("state", first, state - 1, before);
            before = now;
            first = state;
        }
    }

    /** {@code family <handler> <first>-<last>,...}: the states with this handler, and those that it looks for */
    private void families(final Answers out) throws Exception {
        final Map<String, TreeSet<Integer>> all = new TreeMap<>();
        handlers.forEach((state, handler) -> all.computeIfAbsent(handler.getClass().getSimpleName(), it -> new TreeSet<>()).add(state));
        all.get("FireConnectionHandler").addAll(set("FireConnectionHandler", "FLAMMABLE_BLOCKS"));
        all.get("TripwireConnectionHandler").addAll(set("TripwireConnectionHandler", "TRIPWIRE_HOOKS"));
        final Object chorus = handlers.values().stream().filter(it -> it.getClass().getSimpleName().startsWith("Chorus")).findFirst().orElseThrow();
        all.get("ChorusPlantConnectionHandler").add(Tables.field(chorus.getClass(), "endstone").getInt(chorus));
        for (final Object state : (Collection<?>) Tables.field(chorus.getClass().getSuperclass(), "blockStates").get(chorus)) {
            all.get("ChorusPlantConnectionHandler").add((Integer) state);
        }
        for (final var family : all.entrySet()) {
            final var text = new StringBuilder();
            for (final int state : family.getValue()) {
                if (family.getValue().contains(state - 1)) continue;
                int last = state;
                while (family.getValue().contains(last + 1)) last++;
                text.append(text.isEmpty() ? "" : ",").append(state).append('-').append(last);
            }
            out.line("family", family.getKey(), text);
            names.add(family.getKey());
            families.add(family.getValue().stream().mapToInt(it -> it).toArray());
        }
    }

    /** SplitMix64 */
    private static final class Numbers {
        private long state;

        Numbers(final long seed) {
            state = seed;
        }

        int below(final int count) {
            state += 0x9E3779B97F4A7C15L;
            long mixed = (state ^ state >>> 30) * 0xBF58476D1CE4E5B9L;
            mixed = (mixed ^ mixed >>> 27) * 0x94D049BB133111EBL;
            return (int) (((mixed ^ mixed >>> 31) >>> 32) * count >>> 32);
        }

        int of(final int... all) {
            return all[below(all.length)];
        }
    }

    private static final class Hash {
        private long value = 0xCBF29CE484222325L;

        void add(final long number) {
            value = (value ^ number) * 0x100000001B3L;
            value ^= value >>> 32;
        }

        void add(final byte[] bytes) {
            add(bytes.length);
            for (final byte it : bytes) add(Byte.toUnsignedInt(it));
        }

        @Override
        public String toString() {
            return Long.toHexString(value);
        }
    }

    /** A player on such a server, who hashes the packets */
    private final class User extends UserConnectionImpl {
        private Hash hash = new Hash();

        User(final int server) {
            super(new EmbeddedChannel(), true);
            new ProtocolPipelineImpl(this).add(protocol);
            getProtocolInfo().setServerProtocolVersion(ProtocolVersion.getProtocol(server));
        }

        @Override
        public void sendRawPacket(final ByteBuf packet) {
            Types.VAR_INT.readPrimitive(packet); // Which one it is says how many numbers there are
            hash.add(ByteBufUtil.getBytes(packet));
            packet.release();
        }

        int connect(final BlockPosition position, final int state) {
            return ConnectionData.connect(this, position, state);
        }

        void store(final BlockPosition position, final int state) {
            ConnectionData.updateBlockStorage(this, position.x(), position.y(), position.z(), state);
        }

        int get(final BlockPosition position) {
            return ConnectionData.blockConnectionProvider.getBlockData(this, position.x(), position.y(), position.z());
        }
    }

    /** Mostly what can connect to a block of the family, now and then anything */
    private int pick(final Numbers numbers, final int[] family, final int near) {
        final int kind = numbers.below(16);
        if (kind < 7) return family[numbers.below(family.length)];
        if (kind < 9) return 0;
        if (kind < 11) {
            final int[] other = families.get(numbers.below(families.size()));
            return other[numbers.below(other.length)];
        }
        if (kind < 13) return attaching[numbers.below(attaching.length)];
        if (kind < 14) return numbers.below(STATES);
        return Math.clamp(near - 8 + numbers.below(16), 0, STATES - 1);
    }

    /** {@code around <server> <first> <last> <hash>}: what each state with a handler becomes between others, for states that follow each other */
    private void around(final Answers out, final int server, final int rounds) throws Exception {
        final User user = new User(server);
        final int[] all = handlers.keySet().stream().mapToInt(it -> it).toArray();
        for (int from = 0; from < all.length; from += 32) {
            final int to = Math.min(from + 32, all.length);
            final var numbers = new Numbers(all[from]);
            final var hash = new Hash();
            ConnectionData.clearBlockStorage(user);
            final var center = new BlockPosition(numbers.of(-1, 0, 15, 16, 100), numbers.of(0, 15, 64, 255), numbers.of(-16, 0, 15, 16, 100));
            for (int i = from; i < to; i++) {
                final int state = all[i];
                final int[] family = families.get(names.indexOf(handlers.get(state).getClass().getSimpleName()));
                for (int round = 0; round < rounds; round++) {
                    for (int x = -2; x <= 2; x++) {
                        for (int y = -2; y <= 2; y++) {
                            for (int z = -2; z <= 2; z++) {
                                final int distance = Math.abs(x) + Math.abs(y) + Math.abs(z);
                                if (distance > 2) continue;
                                user.store(new BlockPosition(center.x() + x, center.y() + y, center.z() + z), distance == 0 ? state : pick(numbers, family, state));
                            }
                        }
                    }
                    hash.add(user.connect(center, state));
                }
            }
            out.line("around", server, all[from], all[to - 1], hash);
        }
    }

    /** The borders of sections and chunks, of the world, and of the numbers for a place */
    private static final int[] SIDES = {-20, -5, 10, 100, -30_000_000, 29_999_990, 33_554_427, Integer.MAX_VALUE - 5, Integer.MIN_VALUE + 2};
    private static final int[] HEIGHTS = {-20, -4, 0, 60, 60, 60, 250, 2044};

    private String world(final int server, final int seed) {
        final User user = new User(server);
        final var numbers = new Numbers(seed);
        final int x = numbers.of(SIDES), y = numbers.of(HEIGHTS), z = numbers.of(SIDES);
        final int[][] own = {families.get(numbers.below(families.size())), families.get(numbers.below(families.size())), families.get(seed % families.size())};
        fill(user, numbers, own, x, y, z, 1000);
        for (int i = 0; i < 150; i++) {
            final int kind = numbers.below(20);
            final BlockPosition position = place(numbers, x, y, z);
            if (kind < 9) {
                final int connected = user.connect(position, pick(numbers, own[numbers.below(own.length)], user.get(position)));
                user.hash.add(connected);
                user.store(position, connected);
                ConnectionData.update(user, position);
            } else if (kind < 12) {
                user.store(position, 0);
                ConnectionData.update(user, position);
            } else if (kind < 14) {
                ConnectionData.markModified(user, position);
            } else if (kind < 15) {
                ConnectionData.update(user, position);
            } else if (kind < 16) {
                ConnectionData.blockConnectionProvider.unloadChunkSection(user, position.x() >> 4, position.y() >> 4, position.z() >> 4);
            } else if (kind < 17) {
                ConnectionData.blockConnectionProvider.unloadChunk(user, position.x() >> 4, position.z() >> 4);
                fill(user, numbers, own, x, y, z, 100);
            } else if (kind < 18) {
                new ConnectionData.NeighbourUpdater(user).updateChunkSectionNeighbours(
                    (position.x() >> 4) + numbers.below(3) - 1, (position.z() >> 4) + numbers.below(3) - 1, position.y() >> 4);
            } else if (kind < 19) {
                fill(user, numbers, own, x, y, z, 30);
            } else if (numbers.below(8) == 0) {
                ConnectionData.clearBlockStorage(user);
            }
        }
        for (int i = 0; i < 1000; i++) user.hash.add(user.get(new BlockPosition(x + i % 10, y + i / 100, z + i / 10 % 10)));
        return user.hash.toString();
    }

    private static BlockPosition place(final Numbers numbers, final int x, final int y, final int z) {
        return new BlockPosition(x + numbers.below(10), y + numbers.below(10), z + numbers.below(10));
    }

    private void fill(final User user, final Numbers numbers, final int[][] own, final int x, final int y, final int z, final int count) {
        for (int i = 0; i < count; i++) {
            final BlockPosition position = place(numbers, x, y, z);
            user.store(position, pick(numbers, own[numbers.below(own.length)], user.get(position)));
        }
    }

    /** The end of the handler of LEVEL_CHUNK, for some chunks beside each other */
    private String chunks(final int server, final int seed) {
        final User user = new User(server);
        final var numbers = new Numbers(seed);
        final int x = numbers.of(-1, 0, 3, -1_875_000), z = numbers.of(-1, 0, 3, 1_874_999);
        final int[] own = families.get(seed % families.size());
        for (int i = 0; i < 8; i++) {
            final Chunk chunk = CHUNK.read(Unpooled.wrappedBuffer(packet(numbers, own, x + numbers.below(2), z + numbers.below(2))));
            for (int y = 0; y < chunk.getSections().length; y++) {
                final ChunkSection section = chunk.getSections()[y];
                if (section == null) continue;
                if (!chunk.isFullChunk()) ConnectionData.blockConnectionProvider.unloadChunkSection(user, chunk.getX(), y, chunk.getZ());
                final int bottom = y << 4;
                final var blocks = section.palette(PaletteType.BLOCKS);
                blocks.forEachMatchingCoordinate(ConnectionData::isWelcome, it -> ConnectionData.blockConnectionProvider.storeBlock(user,
                    ChunkSection.xFromIndex(it) + (chunk.getX() << 4), ChunkSection.yFromIndex(it) + bottom, ChunkSection.zFromIndex(it) + (chunk.getZ() << 4),
                    blocks.idAt(it)));
            }
            ConnectionData.connectBlocks(user, chunk);
            final ByteBuf output = Unpooled.buffer();
            CHUNK.write(output, chunk);
            user.hash.add(ByteBufUtil.getBytes(output));
            final var updater = new ConnectionData.NeighbourUpdater(user);
            for (int y = 0; y < chunk.getSections().length; y++) {
                if (chunk.getSections()[y] != null) updater.updateChunkSectionNeighbours(chunk.getX(), chunk.getZ(), y);
            }
        }
        return user.hash.toString();
    }

    private byte[] packet(final Numbers numbers, final int[] own, final int x, final int z) {
        final ByteBuf packet = Unpooled.buffer(), data = Unpooled.buffer();
        final boolean isFull = numbers.below(4) > 0;
        int mask = 0;
        for (final int y : new int[]{0, 1, 15}) {
            if (numbers.below(3) == 0) continue;
            mask |= 1 << y;
            final int count = numbers.of(1, 2, 5, 16, 17, 40, 200, 900);
            final int[] ids = new int[count];
            for (int i = 0; i < count; i++) ids[i] = pick(numbers, own, i == 0 ? 0 : ids[i - 1]);
            final int bits = count > 256 ? 14 : Math.max(4, 32 - Integer.numberOfLeadingZeros(count - 1));
            data.writeByte(bits);
            if (bits < 14) {
                Types.VAR_INT.writePrimitive(data, count);
                for (final int id : ids) Types.VAR_INT.writePrimitive(data, id);
            }
            final long[] cells = new long[64 * bits];
            int index = 0;
            for (int i = 0; i < 4096; i++) {
                if (numbers.below(3) > 0) index = numbers.below(count);
                final long value = bits < 14 ? index : ids[index];
                final int bit = i * bits;
                cells[bit / 64] |= value << bit % 64;
                if (bit % 64 + bits > 64) cells[bit / 64 + 1] |= value >>> 64 - bit % 64;
            }
            // Without any, everything is the first one
            Types.LONG_ARRAY_PRIMITIVE.write(data, numbers.below(8) == 0 ? new long[0] : cells);
            data.writeZero(4096); // Light
        }
        if (isFull) for (int i = 0; i < 256; i++) data.writeInt(1);
        packet.writeInt(x);
        packet.writeInt(z);
        packet.writeBoolean(isFull);
        Types.VAR_INT.writePrimitive(packet, mask);
        Types.VAR_INT.writePrimitive(packet, data.readableBytes());
        packet.writeBytes(data);
        Types.VAR_INT.writePrimitive(packet, 0); // Block entities
        return ByteBufUtil.getBytes(packet);
    }

    /** Java counts a block again when another one replaces it, and has 16 bits for that. So a section can go with blocks in it. */
    private String recounted() {
        final User user = new User(340);
        final var first = new BlockPosition(1, 1, 1);
        final var second = new BlockPosition(2, 1, 1);
        user.store(second, attaching[0]);
        for (int i = 0; i < 1 << 16; i++) user.store(first, attaching[i % 2]);
        final int before = user.get(first);
        user.store(second, 0);
        return before + " " + user.get(first);
    }

    /** Java remembers the last section by its key, and -1 stands for none, but it is one too */
    private String hidden() {
        final User user = new User(340);
        final var hidden = new BlockPosition(-1, -1, -1);
        final var other = new BlockPosition(100, 0, 0);
        user.store(hidden, attaching[0]);
        user.store(other, attaching[0]);
        user.store(other, 0);
        final int without = user.get(hidden);
        user.get(other);
        final int with = user.get(hidden);
        user.store(other, attaching[0]);
        user.store(other, 0);
        user.store(new BlockPosition(-2, -1, -1), attaching[1]); // Another section in its place
        return without + " " + with + " " + user.get(hidden);
    }

    /** The largest distance there is has no positive number, so it is a short one */
    private String far() {
        final User user = new User(340);
        user.store(new BlockPosition(0, 5, 4), 8);
        final var hashes = new StringBuilder();
        for (final int x : new int[]{100, Integer.MIN_VALUE, Integer.MAX_VALUE}) {
            ConnectionData.markModified(user, new BlockPosition(x, 0, 0));
            user.store(new BlockPosition(0, 5, 4), 9);
            ConnectionData.update(user, new BlockPosition(0, 5, 5));
            hashes.append(hashes.isEmpty() ? "" : " ").append(user.hash);
        }
        return hashes.toString();
    }
}
