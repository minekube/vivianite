import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.data.MappingData;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.util.MathUtil;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.random.RandomGenerator;

/**
 * Chunks as a server since 1.20.2 sends them, written byte by byte: a palette can also have the same id twice, more bits than it needs,
 * or indexes of things that aren't there, and the types of Via would never write that.
 */
final class Chunks {
    private static final int BLOCKS = 4096;
    private final RandomGenerator random;
    private final Tags tags;
    private final boolean countsFluids;
    /**
     * Whether a step counts fluids or seeks beds. For indexes of things that aren't there it takes what the last chunk of anybody had at that place
     * (DataPaletteImpl.MATCHING_INDEXES), so its answer says nothing.
     */
    private final boolean remembers;
    /** Before 1.21.5 the length of what is in a section was there twice, and the heightmaps were a tag */
    private final boolean hasLengths;
    private final boolean hasNames;
    private final boolean isTrusting;
    private final MappingData data;
    private final int sections, blockBits, biomes, biomeEntries, maxBiomeBits;
    /** Few different ones, so that the answers of Java can be compressed */
    private final long[] cells = new long[6];

    Chunks(final RandomGenerator random, final Tags tags, final MappingData data, final ProtocolVersion client, final ProtocolVersion server, final int sections, final int biomes) {
        this.random = random;
        this.tags = tags;
        this.data = data;
        this.sections = sections;
        this.blockBits = MathUtil.ceilLog2(data.getBlockStateMappings().size());
        this.biomes = biomes;
        final boolean isForEachBlock = server.newerThanOrEqualTo(ProtocolVersion.v26_4);
        final boolean seeksBeds = client.olderThan(ProtocolVersion.v26_2) && server.newerThanOrEqualTo(ProtocolVersion.v26_2);
        this.remembers = seeksBeds || client.newerThanOrEqualTo(ProtocolVersion.v26_1) && server.olderThan(ProtocolVersion.v26_1);
        this.countsFluids = server.newerThanOrEqualTo(ProtocolVersion.v26_1);
        this.hasLengths = server.olderThan(ProtocolVersion.v1_21_5);
        this.hasNames = server.olderThan(ProtocolVersion.v1_20_2);
        this.isTrusting = server.olderThan(ProtocolVersion.v1_20);
        this.biomeEntries = isForEachBlock ? BLOCKS : 64;
        this.maxBiomeBits = isForEachBlock ? 8 : 3;
    }

    void chunk(final ByteBuf packet) {
        packet.writeInt(coordinate());
        packet.writeInt(coordinate());
        final int heightmaps = hasLengths ? 0 : random.nextInt(3);
        if (hasLengths) tag().write(packet, new CompoundTag());
        else Types.VAR_INT.writePrimitive(packet, heightmaps);
        for (int i = 0; i < heightmaps; i++) {
            Types.VAR_INT.writePrimitive(packet, random.nextInt(6));
            Types.VAR_INT.writePrimitive(packet, 37);
            for (int cell = 0; cell < 37; cell++) packet.writeLong(cell % 7);
        }
        final ByteBuf inside = Unpooled.buffer();
        for (int i = 0; i < sections; i++) {
            inside.writeShort(random.nextInt(BLOCKS));
            if (countsFluids) inside.writeShort(random.nextInt(4) == 0 ? random.nextInt(BLOCKS) : 0);
            palette(inside, BLOCKS, 4, 8, blockBits, data.getBlockStateMappings().size(), 10);
            palette(inside, biomeEntries, 1, maxBiomeBits, MathUtil.ceilLog2(biomes), biomes, 4);
        }
        withLength(packet, inside);
        final int blockEntities = random.nextInt(6);
        Types.VAR_INT.writePrimitive(packet, blockEntities);
        final var types = data.getBlockEntityMappings();
        for (int i = 0; i < blockEntities; i++) {
            int type = random.nextInt(types.size() + 1);
            for (int tries = 0; tries < 20 && !isSeen(types.identifier(type)); tries++) type = random.nextInt(types.size());
            packet.writeByte(random.nextInt(256));
            packet.writeShort(random.nextInt(-64, 320));
            Types.VAR_INT.writePrimitive(packet, type);
            final String name = types.identifier(type);
            tag().write(packet, name == null || random.nextInt(8) == 0 ? null : tags.blockEntity(name));
        }
        // The light, which no step since 1.18 reads
        if (isTrusting) packet.writeBoolean(random.nextBoolean());
        for (int i = 0; i < 6; i++) packet.writeByte(0);
    }

    /** Before 1.20.2 the tag around everything had a name */
    private Type<CompoundTag> tag() {
        return hasNames ? Types.NAMED_COMPOUND_TAG : Types.TRUSTED_COMPOUND_TAG;
    }

    void biomes(final ByteBuf packet) {
        final int chunks = random.nextInt(4);
        Types.VAR_INT.writePrimitive(packet, chunks);
        for (int i = 0; i < chunks; i++) {
            packet.writeInt(coordinate()); // Z
            packet.writeInt(coordinate());
            final ByteBuf inside = Unpooled.buffer();
            for (int section = 0; section < sections; section++) palette(inside, biomeEntries, 1, maxBiomeBits, MathUtil.ceilLog2(biomes), biomes, 4);
            withLength(packet, inside);
        }
    }

    /** Blocks that show a text or an item */
    private static boolean isSeen(final String name) {
        return name != null && (name.endsWith("sign") || name.endsWith("shelf") || name.endsWith("campfire") || name.endsWith("vault") || name.endsWith("beacon"));
    }

    private int coordinate() {
        return switch (random.nextInt(8)) {
            case 0 -> random.nextInt();
            case 1 -> Integer.MAX_VALUE >> random.nextInt(4); // Where the blocks of a chunk are at the end of all numbers
            case 2, 3, 4 -> random.nextInt(2); // The same chunk again
            default -> random.nextInt(-40, 40);
        };
    }

    private void withLength(final ByteBuf packet, final ByteBuf inside) {
        // Bytes that nobody asks for are left out
        if (random.nextInt(8) == 0) inside.writeByte(1);
        Types.VAR_INT.writePrimitive(packet, inside.readableBytes());
        packet.writeBytes(inside);
    }

    /** One in {@code rarity} has different things in it */
    private void palette(final ByteBuf output, final int entries, final int minBits, final int maxBits, final int globalBits, final int ids, final int rarity) {
        if (random.nextInt(rarity) != 0) {
            output.writeByte(0);
            Types.VAR_INT.writePrimitive(output, random.nextInt(Math.max(ids, 1)));
            if (hasLengths) Types.VAR_INT.writePrimitive(output, 0);
            return;
        }
        int bits;
        if (random.nextInt(5) == 0) {
            output.writeByte(random.nextInt(4) == 0 ? random.nextInt(maxBits + 1, 256) : Math.max(globalBits, maxBits + 1));
            bits = globalBits;
        } else {
            bits = random.nextInt(random.nextInt(4) == 0 ? 1 : minBits, random.nextInt(4) == 0 ? maxBits + 1 : Math.min(maxBits, 5) + 1);
            output.writeByte(bits);
            bits = Math.max(bits, minBits);
            // Mostly as many as there can be indexes, so that there is something for each
            final int size = !remembers && random.nextInt(8) == 0 ? random.nextInt(1 << bits) : random.nextInt(8) == 0 ? (1 << bits) + 3 : 1 << bits;
            Types.VAR_INT.writePrimitive(output, size);
            final int first = random.nextInt(Math.max(ids, 1));
            for (int i = 0; i < size; i++) {
                // Neighbours, as ids near each other are those that become one
                final int id = random.nextInt(3) == 0 ? random.nextInt(Math.max(ids, 1)) : (first + i) % Math.max(ids, 1);
                Types.VAR_INT.writePrimitive(output, id);
            }
        }
        if (bits == 0) {
            if (hasLengths) Types.VAR_INT.writePrimitive(output, 0);
            return;
        }
        for (int i = 0; i < cells.length; i++) cells[i] = random.nextInt(3) == 0 ? 0 : random.nextLong();
        final int perCell = 64 / bits;
        if (hasLengths) Types.VAR_INT.writePrimitive(output, (entries + perCell - 1) / perCell);
        for (int i = 0; i < (entries + perCell - 1) / perCell; i++) output.writeLong(cells[random.nextInt(cells.length)]);
    }
}
