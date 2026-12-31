import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.data.MappingData;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.util.MathUtil;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.List;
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
     * Whether a step counts fluids, or seeks beds or blocks that don't fill their place. For indexes of things that aren't there it takes what the last chunk of anybody had at that place
     * (DataPaletteImpl.MATCHING_INDEXES), so its answer says nothing.
     */
    private final boolean remembers;
    /** Before 1.21.5 the length of what is in a section was there twice, and the heightmaps were a tag */
    private final boolean hasLengths;
    private final boolean hasNames;
    private final boolean isTrusting;
    private final boolean hasLight;
    /** Since 1.18 a section can say that it is the same everywhere */
    private final boolean canBeSingle;
    private final boolean isBefore1_17, isBefore1_16_2, isBefore1_16, hasFlatBiomes, isBefore1_14;
    /** Until 1.13.2 each section had its light, and that from the sky only where there is one */
    boolean hasSky;
    /** The client reads from the masks how many parts there are */
    private final boolean countsLight;
    private final MappingData data;
    private final int sections, states, blockBits, biomes, biomeEntries, maxBiomeBits;
    /** Until 1.12.2 a block was its number and 4 bits of data, and a biome one byte */
    private final boolean isBefore1_13;
    /** They were packets of their own */
    private final boolean hasBlockEntities;
    /** Few different ones, so that the answers of Java can be compressed */
    private final long[] cells = new long[6];

    Chunks(final RandomGenerator random, final Tags tags, final MappingData data, final ProtocolVersion client, final ProtocolVersion server, final int sections, final int biomes) {
        this.random = random;
        this.tags = tags;
        this.data = data;
        this.sections = sections;
        this.hasBlockEntities = server.newerThanOrEqualTo(ProtocolVersion.v1_9_3);
        this.isBefore1_13 = server.olderThan(ProtocolVersion.v1_13);
        this.states = isBefore1_13 ? 256 << 4 : data.getBlockStateMappings().size();
        this.blockBits = MathUtil.ceilLog2(states);
        this.biomes = biomes;
        final boolean isForEachBlock = server.newerThanOrEqualTo(ProtocolVersion.v26_4);
        final boolean seeksBeds = client.olderThan(ProtocolVersion.v26_2) && server.newerThanOrEqualTo(ProtocolVersion.v26_2);
        this.remembers = seeksBeds || Around1_14.isBefore1_13(client) || Around1_14.isBefore1_13(server) || Around1_14.isBefore(client) && !Around1_14.isBefore(server) || client.newerThanOrEqualTo(ProtocolVersion.v26_1) && server.olderThan(ProtocolVersion.v26_1);
        this.countsFluids = server.newerThanOrEqualTo(ProtocolVersion.v26_1);
        this.hasLengths = server.olderThan(ProtocolVersion.v1_21_5);
        this.hasNames = server.olderThan(ProtocolVersion.v1_20_2);
        this.hasLight = client.olderThan(ProtocolVersion.v1_18);
        this.canBeSingle = server.newerThanOrEqualTo(ProtocolVersion.v1_18);
        this.isBefore1_17 = server.olderThan(ProtocolVersion.v1_17);
        this.isBefore1_16_2 = server.olderThan(ProtocolVersion.v1_16_2);
        this.isBefore1_16 = server.olderThan(ProtocolVersion.v1_16);
        this.hasFlatBiomes = server.olderThan(ProtocolVersion.v1_15);
        this.isBefore1_14 = Around1_14.isBefore(server);
        this.countsLight = client.olderThan(ProtocolVersion.v1_17);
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
            palette(inside, BLOCKS, 4, 8, blockBits, states, 10);
            palette(inside, biomeEntries, 1, maxBiomeBits, MathUtil.ceilLog2(biomes), biomes, 4);
        }
        withLength(packet, inside);
        final int blockEntities = random.nextInt(6);
        Types.VAR_INT.writePrimitive(packet, blockEntities);
        final var types = data.getBlockEntityMappings();
        for (int i = 0; i < blockEntities; i++) {
            final int size = types == null ? OLD.size() : types.size();
            int type = random.nextInt(size + 1);
            for (int tries = 0; tries < 20 && !isSeen(name(type)); tries++) type = random.nextInt(size);
            packet.writeByte(random.nextInt(256));
            packet.writeShort(random.nextInt(-64, 320));
            Types.VAR_INT.writePrimitive(packet, type);
            final String name = name(type);
            tag().write(packet, name == null || random.nextInt(8) == 0 ? null : name.endsWith("spawner") ? spawner() : tags.blockEntity(name));
        }
        if (isTrusting) packet.writeBoolean(random.nextBoolean());
        // The light, which only the step to 1.17.1 reads
        if (hasLight) lightParts(packet);
        else for (int i = 0; i < 6; i++) packet.writeByte(0);
    }

    /** The same until 1.17.1: only sections with something in them, all biomes behind each other, and block entities that say themselves what they are */
    void chunk1_17(final ByteBuf packet, final int x, final int z) {
        packet.writeInt(x);
        packet.writeInt(z);
        final long mask = random.nextInt(6) == 0 ? random.nextLong() : random.nextInt(1 << Math.min(sections, 20));
        final boolean isWhole = !isBefore1_17 || random.nextInt(4) != 0;
        if (isBefore1_17) {
            packet.writeBoolean(isWhole);
            if (isBefore1_16_2 && !isBefore1_16) packet.writeBoolean(random.nextBoolean());
            Types.VAR_INT.writePrimitive(packet, (int) mask);
        } else {
            Types.LONG_ARRAY_PRIMITIVE.write(packet, random.nextInt(10) == 0 ? new long[]{mask, 0} : new long[]{mask});
        }
        if (!isBefore1_14) tag().write(packet, random.nextInt(60) == 0 ? null : heights());
        if (isWhole && !hasFlatBiomes) biomes1_17(packet);
        final ByteBuf inside = Unpooled.buffer();
        for (int i = 0; i < sections; i++) {
            if ((mask >> i & 1) == 0) continue;
            if (!isBefore1_14) inside.writeShort(random.nextInt(BLOCKS));
            palette(inside, BLOCKS, 4, 8, isBefore1_13 ? 13 : isBefore1_16 ? 14 : 15, states, 4);
            for (int kind = 0; isBefore1_14 && kind < (hasSky ? 2 : 1); kind++) {
                final byte[] light = new byte[2048];
                if (random.nextInt(3) != 0) java.util.Arrays.fill(light, (byte) random.nextInt(256));
                if (random.nextBoolean()) light[random.nextInt(light.length)] = 7;
                inside.writeBytes(light);
            }
        }
        if (isWhole && hasFlatBiomes) {
            for (int i = 0; i < 256; i++) {
                if (isBefore1_13) inside.writeByte(random.nextInt(256));
                else inside.writeInt(random.nextInt(100));
            }
        }
        withLength(packet, inside);
        if (hasBlockEntities) blockEntities1_17(packet);
    }

    void chunk1_8(final ByteBuf packet, final int x, final int z) {
        final boolean isWhole = random.nextInt(4) != 0;
        final int mask = random.nextInt(8) == 0 ? 0 : random.nextInt(1 << 16) & random.nextInt(1 << 16);
        packet.writeInt(x).writeInt(z).writeBoolean(isWhole).writeShort(mask);
        final ByteBuf inside = Unpooled.buffer();
        inside1_8(inside, mask, isWhole, hasSky);
        // A server can also send something that is no chunk
        if (random.nextInt(8) == 0) inside.writerIndex(random.nextInt(inside.writerIndex() + 1));
        withLength(packet, inside);
    }

    /** Many whole ones at once */
    void chunks1_8(final ByteBuf packet, final int x, final int z) {
        final boolean hasSky = random.nextInt(8) == 0 ? random.nextBoolean() : this.hasSky;
        final int[] masks = new int[random.nextInt(5)];
        packet.writeBoolean(hasSky);
        Types.VAR_INT.writePrimitive(packet, masks.length);
        for (int i = 0; i < masks.length; i++) {
            masks[i] = random.nextInt(5) == 0 ? 0 : random.nextInt(1 << 16) & random.nextInt(1 << 16) & random.nextInt(1 << 16);
            packet.writeInt(x + i).writeInt(z).writeShort(masks[i]);
        }
        for (final int mask : masks) inside1_8(packet, mask, true, hasSky);
    }

    private void inside1_8(final ByteBuf inside, final int mask, final boolean isWhole, final boolean hasSky) {
        final int count = Integer.bitCount(mask);
        for (int i = 0; i < count; i++) {
            final int usual = random.nextInt(4096), kinds = random.nextInt(1, random.nextInt(6) == 0 ? 400 : 12);
            for (int j = 0; j < BLOCKS; j++) inside.writeShortLE(random.nextInt(4) == 0 ? (usual + random.nextInt(kinds)) & 0xFFF : usual);
        }
        for (int i = 0; i < count * (hasSky ? 2 : 1); i++) {
            final byte[] light = new byte[2048];
            java.util.Arrays.fill(light, (byte) random.nextInt(256));
            inside.writeBytes(light);
        }
        for (int i = 0; isWhole && i < 256; i++) inside.writeByte(random.nextInt(256));
    }

    private CompoundTag heights() {
        final var tag = new CompoundTag();
        if (random.nextInt(3) == 0) tag.putString("a", "b");
        for (final String name : List.of("MOTION_BLOCKING", "WORLD_SURFACE")) {
            if (random.nextInt(4) == 0) continue;
            final long[] heights = new long[random.nextInt(8) == 0 ? random.nextInt(60) : 37];
            final long some = random.nextLong();
            for (int i = 0; i < heights.length; i++) heights[i] = i % 5 == 0 ? some : i;
            tag.put(name, new com.viaversion.nbt.tag.LongArrayTag(heights));
        }
        return tag;
    }

    private void biomes1_17(final ByteBuf packet) {
        if (isBefore1_16_2) {
            final int biome = random.nextInt(100);
            for (int i = 0; i < 1024; i++) packet.writeInt(random.nextInt(64) != 0 ? biome : random.nextInt(-1, 180));
            return;
        }
        final int missing = random.nextInt(40) == 0 ? 1 : 0;
        Types.VAR_INT.writePrimitive(packet, sections * 64 - missing);
        final int biome = random.nextInt(Math.max(biomes, 1));
        for (int i = missing; i < sections * 64; i++) Types.VAR_INT.writePrimitive(packet, random.nextInt(64) != 0 ? biome : random.nextInt(-1, Math.max(biomes, 1)));
    }

    private void blockEntities1_17(final ByteBuf packet) {
        final int blockEntities = random.nextInt(6);
        Types.VAR_INT.writePrimitive(packet, blockEntities);
        for (int i = 0; i < blockEntities; i++) {
            final String name = List.of("sign", "mob_spawner", "skull", "minecraft:mob_spawner", "minecraft:campfire", "a:b", "sculk_sensor", "beehive").get(random.nextInt(8));
            final CompoundTag tag = name.endsWith("spawner") ? spawner() : tags.blockEntity(name);
            for (final String key : List.of("x", "y", "z")) {
                if (random.nextInt(30) != 0) tag.put(key, random.nextInt(8) == 0 ? new com.viaversion.nbt.tag.DoubleTag(random.nextInt()) : new com.viaversion.nbt.tag.IntTag(random.nextInt(-100, 400)));
            }
            if (random.nextInt(30) != 0) tag.putString("id", name);
            tag().write(packet, random.nextInt(60) == 0 ? null : tag);
        }
    }

    /** The step from 1.18 to 1.17.1 has no names of block entities in its data */
    private static final List<String> OLD = com.viaversion.viaversion.protocols.v1_17_1to1_18.data.BlockEntities1_18.blockEntityIds().object2IntEntrySet().stream()
        .sorted(java.util.Comparator.comparingInt(it -> it.getIntValue())).map(it -> it.getKey()).toList();

    private String name(final int type) {
        if (data.getBlockEntityMappings() != null) return data.getBlockEntityMappings().identifier(type);
        return type < OLD.size() ? OLD.get(type) : null;
    }

    private CompoundTag spawner() {
        final CompoundTag entity = new CompoundTag();
        entity.putString("id", "minecraft:pig");
        final CompoundTag inside = new CompoundTag();
        inside.put("entity", entity);
        final CompoundTag tag = new CompoundTag();
        if (random.nextInt(6) != 0) tag.put("SpawnData", random.nextBoolean() ? entity : inside);
        else tag.putString("SpawnData", "a");
        return tag;
    }

    /** Until 1.16.1 the changed blocks of a whole chunk came together */
    void blocks1_16_1(final ByteBuf packet, final int x, final int z) {
        packet.writeInt(x).writeInt(z);
        final int count = random.nextInt(8);
        Types.VAR_INT.writePrimitive(packet, count);
        for (int i = 0; i < count; i++) {
            packet.writeShort(random.nextInt());
            Types.VAR_INT.writePrimitive(packet, random.nextInt(states));
        }
    }

    /** Which sections have light from the sky and from blocks, which have none, and how much each block has */
    void lightParts(final ByteBuf packet) {
        final long[] masks = new long[4];
        for (int i = 0; i < 4; i++) {
            masks[i] = random.nextInt(4) == 0 ? 0 : countsLight || isBefore1_17 ? random.nextInt(1 << 26) & random.nextInt() & random.nextInt() : random.nextInt(1 << 10);
            if (isBefore1_17) Types.VAR_INT.writePrimitive(packet, (int) masks[i]);
            else Types.LONG_ARRAY_PRIMITIVE.write(packet, masks[i] == 0 ? new long[0] : new long[]{masks[i]});
        }
        for (int kind = 0; kind < 2; kind++) {
            final int parts = isBefore1_17 ? Long.bitCount(masks[kind] & (1 << 18) - 1) : countsLight ? Long.bitCount(masks[kind]) + random.nextInt(3) / 2 : random.nextInt(4);
            if (!isBefore1_17) Types.VAR_INT.writePrimitive(packet, parts);
            for (int i = 0; i < parts; i++) {
                final byte[] light = new byte[random.nextInt(10) == 0 ? random.nextInt(3) : 2048];
                java.util.Arrays.fill(light, (byte) random.nextInt(256));
                if (light.length > 0 && random.nextBoolean()) light[random.nextInt(light.length)] = 7;
                Types.BYTE_ARRAY_PRIMITIVE.write(packet, light);
            }
        }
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
        return name != null && (name.endsWith("sign") || name.endsWith("shelf") || name.endsWith("campfire") || name.endsWith("vault") || name.endsWith("spawner") || name.endsWith("beacon"));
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
        if (random.nextInt(rarity) != 0 && !canBeSingle) {
            output.writeByte(random.nextInt(5));
            Types.VAR_INT.writePrimitive(output, 1);
            Types.VAR_INT.writePrimitive(output, random.nextInt(Math.max(ids, 1)));
            // With another number of cells than there has to be, nobody looks at them
            final int cells = random.nextInt(8) == 0 ? random.nextInt(3) : entries / 16;
            Types.VAR_INT.writePrimitive(output, cells);
            output.writeZero(cells * 8);
            return;
        }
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
            if (isBefore1_13) {
                // There is a palette all the same, and nobody looks at it
                final int size = random.nextInt(4) == 0 ? random.nextInt(4) : 0;
                Types.VAR_INT.writePrimitive(output, size);
                for (int i = 0; i < size; i++) Types.VAR_INT.writePrimitive(output, i);
            }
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
        if (bits == 0 && canBeSingle) {
            if (hasLengths) Types.VAR_INT.writePrimitive(output, 0);
            return;
        }
        for (int i = 0; i < cells.length; i++) cells[i] = random.nextInt(3) == 0 ? 0 : random.nextLong();
        final int perCell = 64 / bits;
        // Until 1.15.2 an index can begin in one of them and end in the next one
        final int longs = isBefore1_16 ? entries * bits / 64 : (entries + perCell - 1) / perCell;
        if (hasLengths) Types.VAR_INT.writePrimitive(output, longs);
        for (int i = 0; i < longs; i++) output.writeLong(cells[random.nextInt(cells.length)]);
    }
}
