import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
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
        made.writeInt(random.nextInt(4) == 0 ? 0 : 7);
        made.writeBoolean(random.nextBoolean());
        made.writeByte(random.nextInt(4)).writeByte(random.nextInt(-1, 4));
        Types.STRING_ARRAY.write(made, new String[]{"minecraft:overworld", "a"});
        Types.NAMED_COMPOUND_TAG.write(made, registries);
        Types.STRING.write(made, List.of("minecraft:overworld", "overworld", "minecraft:the_nether", "test:flat").get(random.nextInt(4)));
        Types.STRING.write(made, random.nextBoolean() ? "minecraft:overworld" : "a");
        made.writeLong(random.nextLong());
        made.writeByte(20).writeByte(10).writeByte(10);
        for (int i = 0; i < 4; i++) made.writeBoolean(random.nextBoolean());
        final boolean hasDied = random.nextInt(4) == 0;
        made.writeBoolean(hasDied);
        if (hasDied) {
            Types.STRING.write(made, "a");
            Types.BLOCK_POSITION1_14.write(made, new BlockPosition(1, 2, 3));
        }
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_20)) made.writeByte(random.nextInt(3));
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
