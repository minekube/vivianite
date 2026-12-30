import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.util.Key;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.util.BitSet;
import java.util.List;
import java.util.Set;
import java.util.UUID;
import java.util.random.RandomGenerator;

/**
 * How packets begin that are about something: an entity that was spawned, an event that a step replaces, a chat message with a
 * filter. Random bytes would hardly ever be that. The rest of the packet is made up, and what doesn't fit to a version isn't kept.
 */
final class Meant {
    /** So many entities can be spawned in a session, their ids are 101 and more */
    static final int ENTITIES = 3;
    /** Packets that begin with the id of an entity */
    static final Set<String> ABOUT_ENTITY = Set.of("SET_ENTITY_DATA", "TELEPORT_ENTITY", "ENTITY_POSITION_SYNC", "MOVE_ENTITY_POS",
        "MOVE_ENTITY_POS_ROT", "MOVE_ENTITY_ROT", "ROTATE_HEAD", "SET_PASSENGERS", "SET_EQUIPMENT", "SET_ENTITY_MOTION", "UPDATE_MOB_EFFECT",
        "REMOVE_MOB_EFFECT", "UPDATE_ATTRIBUTES", "ANIMATE", "HURT_ANIMATION", "DAMAGE_EVENT", "TAKE_ITEM_ENTITY", "SET_ENTITY_LINK", "SET_CAMERA",
        "REMOVE_ENTITIES", "ENTITY_EVENT", "ADD_ENTITY_MOTION");
    /** The number of its menu since 1.14, in which a step changes something */
    private static final int BREWING_STAND = 11;
    /** Block entities in which steps change something */
    private static final Set<String> WITH_CONTENT = Set.of("sign", "hanging_sign", "shelf", "campfire", "vault", "decorated_pot");
    private static final List<String> HOSTS = List.of("localhost", "localhost", "localhost", "localhost?a=b", "localhost?a=b\0FML2\0", "localhost\0FML", "a///b?c", "a///b?c///d\0e", "?");
    private static final List<String> VISIBILITY = List.of("always", "never", "hideForOtherTeams", "hideForOwnTeam", "a");
    private static final List<String> COLLISION = List.of("always", "never", "pushOtherTeams", "pushOwnTeam", "a");
    private static final List<String> BACKGROUNDS = List.of("minecraft:textures/block/stone.png", "textures/a.png", "a:textures/b", "a", "textures/.png", "a:b:c");
    private final RandomGenerator random;
    private final List<Dictionary> dictionaries;
    private final Tags tags;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final ProtocolVersion server;
    private final Items items;

    Meant(final RandomGenerator random, final List<Dictionary> dictionaries, final Tags tags, final Protocol<?, ?, ?, ?> ofServer, final ProtocolVersion server, final Items items) {
        this.random = random;
        this.dictionaries = dictionaries;
        this.tags = tags;
        this.ofServer = ofServer;
        this.server = server;
        this.items = items;
    }

    /** Nothing half of the time, and where nothing is known about a packet */
    byte[] beginning(final String packet) {
        return random.nextBoolean() ? new byte[0] : always(packet);
    }

    byte[] always(final String packet) {
        final ByteBuf made = Unpooled.buffer();
        if (ABOUT_ENTITY.contains(packet)) {
            if (packet.equals("REMOVE_ENTITIES")) number(made, 1);
            // The only ones that aren't of variable length
            if (packet.equals("ENTITY_EVENT") || packet.equals("SET_ENTITY_LINK")) made.writeInt(entity());
            else number(made, entity());
            if (packet.equals("ANIMATE")) made.writeByte(random.nextInt(7));
            if (packet.equals("ENTITY_EVENT")) made.writeByte(any(29, 30, random.nextInt(100)));
            if (packet.equals("UPDATE_MOB_EFFECT")) number(made, any(8, random.nextInt(40)));
            if (packet.equals("SET_EQUIPMENT")) equipment(made);
        } else {
            switch (packet) {
                case "LOGIN" -> made.writeInt(any(0, 7, 101, 102, 103)); // Id 0 is a special one in some steps
                case "INTERACT" -> number(made, entity(), random.nextInt(3));
                case "SPECTATE_ENTITY" -> number(made, any(0, entity(), entity() + 1));
                case "DEBUG_ENTITY_VALUE" -> {
                    number(made, entity(), any(5, 5, random.nextInt(8)));
                    made.writeBoolean(true);
                }
                case "PLAYER_ACTION" -> {
                    number(made, any(0, 0, 0, 1, 1, random.nextInt(9)));
                    Types.BLOCK_POSITION1_14.write(made, new BlockPosition(random.nextInt(100), random.nextInt(100), random.nextInt(100)));
                    made.writeByte(random.nextInt(6));
                }
                case "CLIENT_COMMAND", "DEBUG_SUBSCRIPTION_REQUEST" -> number(made, random.nextInt(9));
                case "PLAYER_INFO_UPDATE" -> {
                    made.writeByte(random.nextInt(0x100));
                    number(made, 1);
                }
                case "SWING", "PUNCH" -> number(made, random.nextInt(2));
                case "CONTAINER_SET_DATA" -> {
                    number(made, random.nextInt(1, 3));
                    made.writeShort(random.nextInt(5));
                }
                case "OPEN_SCREEN" -> number(made, random.nextInt(1, 3), random.nextBoolean() ? BREWING_STAND : random.nextInt(24));
                case "OPEN_SIGN_EDITOR" -> {
                    made.writeLong(random.nextLong());
                    number(made, random.nextInt(4));
                }
                case "MAP_ITEM_DATA" -> {
                    number(made, random.nextInt(100), random.nextInt(4), random.nextInt(2), 1, 1, random.nextInt(45));
                    made.writeZero(3); // Where it is
                    made.writeBoolean(false);
                }
                case "UPDATE_ADVANCEMENTS" -> {
                    number(made, random.nextInt(2), 1);
                    Types.STRING.write(made, "a");
                    Types.OPTIONAL_STRING.write(made, random.nextBoolean() ? "b" : null);
                    made.writeBoolean(true);
                    text(made);
                    text(made);
                    // The rest is seldom right on its own
                    if (items == null || random.nextBoolean() || server.newerThanOrEqualTo(ProtocolVersion.v26_1)) break;
                    items.write(made, false);
                    number(made, random.nextInt(3));
                    final boolean hasBackground = random.nextBoolean();
                    made.writeInt(hasBackground ? 1 : 0);
                    if (hasBackground) Types.STRING.write(made, BACKGROUNDS.get(random.nextInt(BACKGROUNDS.size())));
                    made.writeFloat(1);
                    made.writeFloat(2);
                    number(made, 0);
                    made.writeBoolean(false);
                    number(made, 0, 0);
                    made.writeBoolean(true); // Not read by older clients
                }
                case "LEVEL_PARTICLES" -> particles(made);
                case "PLAYER_INPUT" -> made.writeByte(random.nextInt(0x80));
                case "SET_PLAYER_TEAM" -> team(made);
                case "PLAYER_CHAT" -> chat(made);
                case "SET_TIME" -> time(made);
                case "UPDATE_TAGS" -> fluids(made);
                case "SOUND", "SOUND_ENTITY" -> {
                    if (random.nextInt(3) == 0) {
                        number(made, random.nextInt(1, 1900));
                    } else {
                        number(made, 0);
                        Types.STRING.write(made, tags.soundName());
                        made.writeBoolean(false);
                    }
                    number(made, any(10, random.nextInt(11), random.nextInt(11))); // The last one is new in 1.21.6
                }
                case "LEVEL_EVENT" -> {
                    final var events = dictionaries.getFirst().numbers().stream().filter(it -> it >= 1000 && it < 4000).toList();
                    if (!events.isEmpty()) made.writeInt(events.get(random.nextInt(events.size())));
                }
                case "BLOCK_UPDATE" -> {
                    Types.BLOCK_POSITION1_14.write(made, new BlockPosition(random.nextInt(-100, 100), random.nextInt(-60, 300), random.nextInt(-100, 100)));
                    number(made, state());
                }
                case "SECTION_BLOCKS_UPDATE" -> {
                    made.writeLong(random.nextLong());
                    number(made, 2);
                    for (int i = 0; i < 2; i++) Types.VAR_LONG.writePrimitive(made, (long) state() << 12 | random.nextInt(4096));
                }
                case "BLOCK_ENTITY_DATA" -> blockEntity(made);
                case "CUSTOM_CLICK_ACTION" -> {
                    final var ids = dictionaries.getFirst().words().stream().filter(it -> it.startsWith("viabackwards:")).toList();
                    if (!ids.isEmpty()) Types.STRING.write(made, ids.get(random.nextInt(ids.size())));
                }
                default -> {
                }
            }
        }
        return ByteBufUtil.getBytes(made);
    }

    String host() {
        return HOSTS.get(random.nextInt(HOSTS.size()));
    }

    private int any(final int... numbers) {
        return numbers[random.nextInt(numbers.length)];
    }

    private int entity() {
        return 101 + random.nextInt(ENTITIES);
    }

    /** Of a block, half of them beds, for which some steps add something */
    private int state() {
        return random.nextBoolean() ? random.nextInt(1900, 2200) : random.nextInt(30000);
    }

    private static void number(final ByteBuf packet, final int... numbers) {
        for (final int number : numbers) Types.VAR_INT.writePrimitive(packet, number);
    }

    private void text(final ByteBuf packet) {
        Types.TRUSTED_TAG.write(packet, tags.text(2, false));
    }

    /** With three speeds and a kind of randomness, as it is since 26.3. Some are sent one by one to a client without that. */
    private void particles(final ByteBuf packet) {
        if (!isSince26_3()) return;
        number(packet, ofServer.getMappingData().getParticleMappings().id("flame"), 0, 1);
        for (int i = 0; i < 3; i++) packet.writeDouble(random.nextInt(100));
        for (int i = 0; i < 3; i++) packet.writeFloat(random.nextInt(4));
        final boolean isSame = random.nextBoolean();
        for (int i = 0; i < 3; i++) packet.writeFloat(isSame ? 2 : random.nextInt(4));
        number(packet, any(0, 1, 2, 3, 3, 100), any(0, 0, 1, 2));
    }

    private boolean isSince26_3() {
        final var particles = ofServer.getMappingData() == null ? null : ofServer.getMappingData().getParticleMappings();
        return particles != null && particles.id("orange_poplar_leaves") != -1;
    }

    /** Of a saddle, which is data of the entity in older versions */
    private void equipment(final ByteBuf packet) {
        final var names = ofServer.getMappingData() == null ? null : ofServer.getMappingData().getFullItemMappings();
        if (names == null || random.nextInt(3) == 0) return;
        final boolean isMore = random.nextBoolean();
        packet.writeByte(isMore ? 7 | 0x80 : 7);
        if (random.nextInt(3) == 0) number(packet, 0);
        else number(packet, 1, names.id("saddle"), 0, 0);
        if (!isMore) return;
        packet.writeByte(random.nextInt(8));
        number(packet, 0);
    }

    private void team(final ByteBuf packet) {
        Types.STRING.write(packet, "team");
        final int action = random.nextInt(5);
        packet.writeByte(action);
        if (action != 0 && action != 2) return;
        text(packet);
        packet.writeByte(random.nextInt(4));
        if (server.olderThan(ProtocolVersion.v1_21_5)) {
            Types.STRING.write(packet, VISIBILITY.get(random.nextInt(VISIBILITY.size())));
            Types.STRING.write(packet, COLLISION.get(random.nextInt(COLLISION.size())));
            number(packet, random.nextInt(16));
        } else {
            number(packet, random.nextInt(4), random.nextInt(4), random.nextInt(16));
        }
        text(packet);
        text(packet);
        if (action == 0) number(packet, 0);
    }

    private void chat(final ByteBuf packet) {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_21_5)) number(packet, random.nextInt(100));
        Types.UUID.write(packet, new UUID(1, 101));
        number(packet, random.nextInt(100));
        final boolean isSigned = random.nextBoolean();
        packet.writeBoolean(isSigned);
        if (isSigned) packet.writeZero(256);
        Types.STRING.write(packet, "message");
        packet.writeLong(random.nextLong());
        packet.writeLong(random.nextLong());
        final int seen = random.nextInt(3);
        number(packet, seen);
        for (int i = 0; i < seen; i++) {
            final int id = random.nextInt(3);
            number(packet, id);
            if (id == 0) packet.writeZero(256);
        }
        final boolean isUnsigned = random.nextBoolean();
        packet.writeBoolean(isUnsigned);
        if (isUnsigned) text(packet);
        final int filter = random.nextInt(3);
        number(packet, filter);
        if (filter == 2 && isSince26_3()) {
            Types.BIT_SET.write(packet, BitSet.valueOf(new long[]{random.nextLong()}));
        } else if (filter == 2) {
            number(packet, 1);
            packet.writeLong(random.nextLong());
        }
        number(packet, random.nextInt(1, 4));
        text(packet);
        packet.writeBoolean(false);
    }

    /** With clocks, as it is since 26.1 */
    private void time(final ByteBuf packet) {
        packet.writeLong(random.nextInt(100000));
        final int count = random.nextInt(3);
        number(packet, count);
        for (int i = 0; i < count; i++) {
            number(packet, i);
            Types.VAR_LONG.writePrimitive(packet, random.nextInt(100000));
            packet.writeFloat(0);
            packet.writeFloat(random.nextInt(2));
        }
    }

    private void fluids(final ByteBuf packet) {
        number(packet, 1);
        Types.STRING.write(packet, "minecraft:fluid");
        number(packet, 2);
        for (final String name : new String[]{"minecraft:water", "test:all"}) {
            Types.STRING.write(packet, name);
            number(packet, 3, random.nextInt(5), random.nextInt(5), random.nextInt(8));
        }
    }

    private void blockEntity(final ByteBuf packet) {
        final var types = ofServer.getMappingData() == null ? null : ofServer.getMappingData().getBlockEntityMappings();
        if (types == null) return;
        int id = random.nextInt(types.size());
        for (int tries = 0; tries < 8 && (types.identifier(id) == null || !WITH_CONTENT.contains(Key.stripMinecraftNamespace(types.identifier(id)))); tries++) id = random.nextInt(types.size());
        packet.writeLong(random.nextLong());
        number(packet, id);
        final String type = types.identifier(id);
        Types.TRUSTED_COMPOUND_TAG.write(packet, tags.blockEntity(type == null ? "" : type));
    }
}
