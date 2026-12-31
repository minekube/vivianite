import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v1_15_2to1_16.data.DimensionRegistries1_16;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.util.List;
import java.util.random.RandomGenerator;

/** Packets around the configuration, a phase that only clients and servers since 1.20.2 have. */
final class Around1_20_2 {
    /** What a server of the game says that is said in the configuration too, and some that has to wait for its end */
    static final List<String> TO_CLIENT = List.of("CUSTOM_PAYLOAD", "KEEP_ALIVE", "PING", "UPDATE_ENABLED_FEATURES", "UPDATE_TAGS", "UPDATE_TAGS", "SYSTEM_CHAT", "RESOURCE_PACK",
        "RESOURCE_PACK", "SET_HEALTH", "DISCONNECT");
    /** The same from a client of the game */
    static final List<String> TO_SERVER = List.of("CUSTOM_PAYLOAD", "CUSTOM_PAYLOAD", "KEEP_ALIVE", "PONG", "CLIENT_INFORMATION", "CLIENT_INFORMATION", "RESOURCE_PACK", "SWING");
    private static final List<String> CHANNELS = List.of("minecraft:brand", "brand", "minecraft:brand", "debug/game_test_add_marker", "minecraft:debug/game_test_clear", "a:b", "A b");
    private final RandomGenerator random;
    private final Before1_20_5 before;
    private final ProtocolVersion server;
    /** What the last world came with */
    private CompoundTag registries;

    Around1_20_2(final RandomGenerator random, final Before1_20_5 before, final ProtocolVersion server) {
        this.random = random;
        this.server = server;
        this.before = before;
    }

    /** Whether one of both has no configuration */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.olderThan(ProtocolVersion.v1_20_2) || server.olderThan(ProtocolVersion.v1_20_2);
    }

    /** A world, with all registries. Often they are those of the last one. */
    byte[] login(final boolean isAgain) {
        if (!isAgain || random.nextBoolean()) registries = before.registries();
        final ByteBuf made = Unpooled.buffer();
        if (server.olderThan(ProtocolVersion.v1_16)) return login1_15();
        final boolean isBefore1_16_2 = server.olderThan(ProtocolVersion.v1_16_2);
        made.writeInt(random.nextInt(4) == 0 ? 0 : 7);
        if (!isBefore1_16_2) made.writeBoolean(random.nextBoolean());
        made.writeByte(random.nextInt(4) | (isBefore1_16_2 ? random.nextInt(2) * 8 : 0)).writeByte(random.nextInt(-1, 4));
        Types.STRING_ARRAY.write(made, new String[]{"minecraft:overworld", "a"});
        Types.NAMED_COMPOUND_TAG.write(made, isBefore1_16_2 ? DimensionRegistries1_16.getDimensionsTag() : registries);
        dimension(made);
        Types.STRING.write(made, random.nextBoolean() ? "minecraft:overworld" : "a");
        made.writeLong(random.nextLong());
        made.writeByte(20).writeByte(10).writeByte(10);
        for (int i = 0; i < 4; i++) made.writeBoolean(random.nextBoolean());
        if (server.olderThan(ProtocolVersion.v1_19)) return ByteBufUtil.getBytes(made);
        final boolean hasDied = random.nextInt(4) == 0;
        made.writeBoolean(hasDied);
        if (hasDied) {
            Types.STRING.write(made, "a");
            Types.BLOCK_POSITION1_14.write(made, new BlockPosition(1, 2, 3));
        }
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_20)) made.writeByte(random.nextInt(3));
        return ByteBufUtil.getBytes(made);
    }

    /** Until 1.15.2 a world is one of three */
    private byte[] login1_15() {
        final ByteBuf made = Unpooled.buffer();
        made.writeInt(random.nextInt(4) == 0 ? 0 : 7);
        made.writeByte(random.nextInt(4) | random.nextInt(2) * 8);
        environment(made);
        if (Around1_14.isBefore(server)) made.writeByte(random.nextInt(4));
        made.writeByte(20);
        Types.STRING.write(made, levelType());
        if (!Around1_14.isBefore(server)) made.writeByte(10);
        made.writeBoolean(random.nextBoolean());
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_15)) made.writeBoolean(random.nextBoolean());
        return ByteBufUtil.getBytes(made);
    }

    private void environment(final ByteBuf packet) {
        packet.writeInt(random.nextInt(12) == 0 ? 2 : random.nextInt(-1, 2));
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_15)) packet.writeLong(random.nextLong());
    }

    private String levelType() {
        return List.of("default", "flat", "largeBiomes").get(random.nextInt(3));
    }

    /** Its name, or before 1.19 all that is known about it, which can be another one than in the registry */
    private void dimension(final ByteBuf packet) {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_19)) {
            Types.STRING.write(packet, List.of("minecraft:overworld", "overworld", "minecraft:the_nether", "test:flat").get(random.nextInt(4)));
            return;
        }
        if (server.olderThan(ProtocolVersion.v1_16_2)) {
            Types.STRING.write(packet, random.nextInt(40) == 0 ? "test:flat" : List.of("minecraft:overworld", "minecraft:overworld_caves", "minecraft:the_nether", "minecraft:the_end").get(random.nextInt(4)));
            return;
        }
        CompoundTag registry = registries.getCompoundTag("dimension_type");
        if (registry == null) registry = registries.getCompoundTag("minecraft:dimension_type");
        final var all = registry.getListTag("value", CompoundTag.class);
        final CompoundTag dimension = all.get(random.nextInt(all.size())).getCompoundTag("element").copy();
        if (random.nextInt(4) != 0) dimension.putString("effects", List.of("minecraft:overworld", "the_nether", "minecraft:the_end", "a").get(random.nextInt(4)));
        if (random.nextInt(3) == 0) {
            final var names = List.copyOf(dimension.keySet());
            dimension.remove(names.get(random.nextInt(names.size())));
            if (random.nextBoolean()) dimension.putInt("a", 1);
        }
        Types.NAMED_COMPOUND_TAG.write(packet, dimension);
    }

    /** Another world of those that the last one came with */
    byte[] respawn() {
        final ByteBuf made = Unpooled.buffer();
        if (server.olderThan(ProtocolVersion.v1_16)) {
            environment(made);
            if (Around1_14.isBefore(server)) made.writeByte(random.nextInt(4));
            made.writeByte(random.nextInt(4));
            Types.STRING.write(made, levelType());
            return ByteBufUtil.getBytes(made);
        }
        dimension(made);
        Types.STRING.write(made, random.nextBoolean() ? "minecraft:overworld" : "a");
        made.writeLong(random.nextLong());
        made.writeByte(random.nextInt(4));
        return ByteBufUtil.getBytes(made);
    }

    /** What is read of these, or nothing */
    byte[] beginning(final String packet) {
        final ByteBuf made = Unpooled.buffer();
        switch (packet) {
            case "CUSTOM_PAYLOAD" -> {
                final String channel = CHANNELS.get(random.nextInt(CHANNELS.size()));
                Types.STRING.write(made, channel);
                if (channel.endsWith("brand") && random.nextInt(8) != 0) Types.STRING.write(made, "vanilla" + random.nextInt(3));
            }
            // Those that wait aren't read, so nobody asks for what is in them
            case "KEEP_ALIVE" -> made.writeLong(random.nextLong());
            case "PONG" -> made.writeInt(random.nextInt());
            case "CLIENT_INFORMATION" -> {
                Types.STRING.write(made, "de_de");
                made.writeByte(random.nextInt(-128, 128)).writeByte(random.nextInt(3)).writeByte(random.nextInt(2)).writeByte(random.nextInt(256));
                made.writeByte(random.nextInt(2)).writeByte(random.nextInt(2)).writeByte(random.nextInt(2));
            }
            default -> {
            }
        }
        return ByteBufUtil.getBytes(made);
    }
}
