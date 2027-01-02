import com.viaversion.viaversion.api.data.MappingData;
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
    /** So many names of recipes there are, or numbers of what shows them */
    private static final int RECIPES = 8;
    /** Packets that begin with the id of an entity */
    static final Set<String> ABOUT_ENTITY = Set.of("SET_ENTITY_DATA", "TELEPORT_ENTITY", "ENTITY_POSITION_SYNC", "MOVE_ENTITY_POS",
        "MOVE_ENTITY_POS_ROT", "MOVE_ENTITY_ROT", "ROTATE_HEAD", "SET_PASSENGERS", "SET_EQUIPMENT", "SET_ENTITY_MOTION", "UPDATE_MOB_EFFECT",
        "REMOVE_MOB_EFFECT", "UPDATE_ATTRIBUTES", "ANIMATE", "HURT_ANIMATION", "DAMAGE_EVENT", "TAKE_ITEM_ENTITY", "SET_ENTITY_LINK", "SET_CAMERA",
        "REMOVE_ENTITIES", "ENTITY_EVENT", "ADD_ENTITY_MOTION");
    /** The number of its menu, in which a step changes something. The first two are the same since 1.14, the last since 1.20.3. */
    private static final int BREWING_STAND = 11;
    private static final int ENCHANTMENT_TABLE = 13;
    private static final int SMITHING_TABLE = 21;
    /** The event of a jukebox that begins to play */
    private static final int PLAYS_RECORD = 1010;
    private static final int BREAKS_BLOCK = 2001;
    /** Block entities in which steps change something */
    private static final Set<String> WITH_CONTENT = Set.of("sign", "hanging_sign", "shelf", "campfire", "vault", "decorated_pot", "skull", "banner");
    private static final List<String> HOSTS = List.of("beacon", "localhost", "localhost", "localhost", "localhost?a=b", "localhost?a=b\0FML2\0", "localhost\0FML", "a///b?c", "a///b?c///d\0e", "?");
    private static final List<String> VISIBILITY = List.of("always", "never", "hideForOtherTeams", "hideForOwnTeam", "a");
    private static final List<String> COLLISION = List.of("always", "never", "pushOtherTeams", "pushOwnTeam", "a");
    private static final List<String> BACKGROUNDS = List.of("minecraft:textures/block/stone.png", "textures/a.png", "a:textures/b", "a", "textures/.png", "a:b:c");
    /** With data that has changed */
    private static final List<String> PARTICLES = List.of("entity_effect", "entity_effect", "entity_effect", "dust_color_transition", "dust", "block", "item", "vibration", "sculk_charge", "shriek");
    private final RandomGenerator random;
    private final List<Dictionary> dictionaries;
    private final Tags tags;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final MappingData data;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final Items items;

    Meant(final RandomGenerator random, final List<Dictionary> dictionaries, final Tags tags, final Protocol<?, ?, ?, ?> ofServer, final MappingData data, final ProtocolVersion client, final ProtocolVersion server, final Items items) {
        this.random = random;
        this.dictionaries = dictionaries;
        this.tags = tags;
        this.ofServer = ofServer;
        this.data = data;
        this.client = client;
        this.server = server;
        this.items = items;
    }

    /** Nothing half of the time, and where nothing is known about a packet */
    byte[] beginning(final String packet) {
        return random.nextBoolean() && !packet.equals("PLAYER_ROTATION") ? new byte[0] : always(packet);
    }

    byte[] always(final String packet) {
        final ByteBuf made = Unpooled.buffer();
        if (ABOUT_ENTITY.contains(packet)) {
            if (packet.equals("REMOVE_ENTITIES")) number(made, 1);
            // The only ones that aren't of variable length
            if (packet.equals("ENTITY_EVENT") || packet.equals("SET_ENTITY_LINK")) made.writeInt(entity());
            else number(made, entity());
            if (packet.equals("ANIMATE")) made.writeByte(random.nextInt(7));
            if (packet.equals("ENTITY_EVENT")) made.writeByte(any(29, 30, 2, 33, 36, 37, 44, 57, random.nextInt(100)));
            if (packet.equals("UPDATE_MOB_EFFECT")) number(made, any(8, random.nextInt(40)));
            if (packet.equals("SET_EQUIPMENT")) equipment(made);
        } else {
            switch (packet) {
                case "LOGIN" -> {
                    made.writeInt(any(0, 7, 101, 102, 103)); // Id 0 is a special one in some steps
                    made.writeBoolean(random.nextBoolean());
                    number(made, 0, 20, 10, 10);
                    made.writeZero(3);
                    world(made);
                }
                case "RESPAWN" -> world(made);
                case "INTERACT" -> number(made, entity(), random.nextInt(3));
                case "SPECTATE_ENTITY" -> number(made, any(0, entity(), entity() + 1));
                case "DEBUG_ENTITY_VALUE" -> {
                    number(made, entity(), any(5, 5, random.nextInt(8)));
                    made.writeBoolean(true);
                }
                case "PLAYER_ACTION" -> {
                    number(made, any(0, 0, 0, 1, 1, random.nextInt(9)));
                    Around1_14.position(client, made, random.nextInt(100), random.nextInt(100), random.nextInt(100));
                    made.writeByte(random.nextInt(6));
                }
                case "CLIENT_COMMAND", "DEBUG_SUBSCRIPTION_REQUEST" -> number(made, random.nextInt(9));
                case "PLAYER_INFO_UPDATE" -> {
                    // A client before 1.21.2 has no order in its list, and one before 1.21.4 no hats
                    final int known = server.olderThan(ProtocolVersion.v1_21_2) ? 0x40 : server.olderThan(ProtocolVersion.v1_21_4) ? 0x80 : 0x100;
                    final int actions = random.nextInt(known) | (random.nextBoolean() ? 32 : 0);
                    made.writeByte(actions);
                    number(made, 1);
                    if (random.nextInt(3) == 0) break;
                    Types.UUID.write(made, new UUID(1, 101));
                    if ((actions & 1) != 0) {
                        Types.STRING.write(made, "name");
                        number(made, 0);
                    }
                    if ((actions & 2) != 0) made.writeBoolean(false); // Without a key
                    if ((actions & 4) != 0) number(made, random.nextInt(4));
                    if ((actions & 8) != 0) made.writeBoolean(true);
                    if ((actions & 16) != 0) number(made, random.nextInt(100));
                    if ((actions & 32) != 0) {
                        made.writeBoolean(true);
                        text(made);
                    }
                }
                case "MERCHANT_OFFERS" -> {
                    if (server.newerThanOrEqualTo(ProtocolVersion.v1_20_5)) break;
                    final int count = random.nextInt(1, 4);
                    number(made, 1, count);
                    for (int i = 0; i < count; i++) {
                        for (int one = 0; items != null && one < 3; one++) {
                            // Whether there is a second one to pay with was said before it
                            if (one == 2 && server.olderThan(ProtocolVersion.v1_19)) {
                                final boolean isThere = random.nextBoolean();
                                made.writeBoolean(isThere);
                                if (!isThere) continue;
                            }
                            items.write(made, false);
                        }
                        made.writeBoolean(random.nextBoolean());
                        made.writeZero(4 * 6);
                    }
                }
                case "UPDATE_RECIPES" -> recipes(made);
                case "RECIPE" -> {
                    if (!isBeforeDisplays()) break;
                    final int state = random.nextInt(3);
                    number(made, state);
                    for (int i = 0; i < 8; i++) made.writeBoolean(random.nextBoolean());
                    for (int list = 0; list < (state == 0 ? 2 : 1); list++) {
                        final int count = random.nextInt(4);
                        number(made, count);
                        for (int i = 0; i < count; i++) Types.STRING.write(made, recipe());
                    }
                }
                case "RECIPE_BOOK_ADD" -> {
                    final int count = random.nextInt(1, 4);
                    number(made, count);
                    for (int i = 0; i < count; i++) {
                        number(made, random.nextInt(RECIPES));
                        recipeDisplay(made);
                        number(made, random.nextInt(3), random.nextInt(13));
                        final int ingredients = random.nextInt(-1, 4);
                        made.writeBoolean(ingredients >= 0);
                        if (ingredients >= 0) number(made, ingredients);
                        for (int one = 0; one < ingredients; one++) number(made, 3, item(), item());
                        made.writeByte(random.nextInt(4));
                    }
                    made.writeBoolean(random.nextInt(3) == 0);
                }
                case "PLACE_GHOST_RECIPE" -> {
                    if (isBeforeDisplays()) {
                        made.writeByte(random.nextInt(4));
                        Types.STRING.write(made, recipe());
                    } else {
                        number(made, random.nextInt(4));
                        recipeDisplay(made);
                    }
                }
                case "PLACE_RECIPE", "RECIPE_BOOK_SEEN_RECIPE" -> {
                    final boolean isPlacing = packet.equals("PLACE_RECIPE");
                    if (client.olderThan(ProtocolVersion.v1_21_2)) {
                        if (isPlacing) made.writeByte(random.nextInt(4));
                        Types.STRING.write(made, (random.nextBoolean() ? "minecraft:" : "") + random.nextInt(RECIPES));
                    } else {
                        if (isPlacing) number(made, random.nextInt(4));
                        number(made, random.nextInt(RECIPES));
                    }
                    if (isPlacing) made.writeBoolean(random.nextBoolean());
                }
                case "SWING", "PUNCH" -> number(made, random.nextInt(2));
                case "CONTAINER_SET_DATA" -> {
                    number(made, random.nextInt(1, 3));
                    made.writeShort(random.nextInt(8));
                    made.writeShort(random.nextInt(-1, 8));
                }
                case "OPEN_SCREEN" -> number(made, random.nextInt(1, 3), any(BREWING_STAND, ENCHANTMENT_TABLE, SMITHING_TABLE, random.nextInt(24)));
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
                    if (server.newerThanOrEqualTo(ProtocolVersion.v1_20)) made.writeBoolean(true); // Not read by older clients
                }
                case "LEVEL_PARTICLES" -> particles(made);
                case "CONTAINER_SET_SLOT" -> { // The one that the mouse holds, and the ones of the player
                    final int container = any(-2, -1, 0, 1);
                    if (server.olderThan(ProtocolVersion.v1_21_2)) made.writeByte(container);
                    else number(made, container);
                    number(made, random.nextInt(100));
                    made.writeShort(random.nextInt(-1, 47));
                }
                case "EXPLODE" -> {
                    if (server.newerThanOrEqualTo(ProtocolVersion.v1_21_2)) break;
                    for (int i = 0; i < 3; i++) made.writeDouble(random.nextInt(-100, 100) / 4.0);
                    made.writeFloat(random.nextInt(5));
                    final int blocks = random.nextInt(4);
                    number(made, blocks);
                    for (int i = 0; i < blocks * 3; i++) made.writeByte(random.nextInt(-3, 4));
                    final boolean isPushed = random.nextBoolean();
                    for (int i = 0; i < 3; i++) made.writeFloat(isPushed ? random.nextInt(-3, 4) / 4F : 0);
                    number(made, random.nextInt(4));
                }
                case "PLAYER_ROTATION" -> { // With what isn't a number the sine has bits that Java doesn't promise
                    made.writeFloat(random.nextFloat(-720, 720));
                    made.writeFloat(random.nextFloat(-90, 90));
                }
                case "GAME_EVENT" -> made.writeByte(any(13, random.nextInt(14)));
                case "PLAYER_INPUT" -> made.writeByte(random.nextInt(0x80));
                case "SET_PLAYER_TEAM" -> team(made);
                case "PLAYER_CHAT" -> chat(made);
                case "SET_TIME" -> time(made);
                case "UPDATE_TAGS" -> tags(made);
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
                    if (random.nextInt(3) == 0) {
                        made.writeInt(PLAYS_RECORD);
                        Around1_14.position(server, made, 1, 2, 3);
                        made.writeInt(random.nextInt(4) == 0 ? random.nextInt(1500) : server.olderThan(ProtocolVersion.v1_21) ? record() : random.nextInt(20));
                        break;
                    }
                    if (random.nextInt(3) == 0) {
                        made.writeInt(BREAKS_BLOCK);
                        Around1_14.position(server, made, 1, 2, 3);
                        made.writeInt(random.nextInt(24000));
                        break;
                    }
                    final var events = dictionaries.getFirst().numbers().stream().filter(it -> it >= 1000 && it < 4000).toList();
                    if (!events.isEmpty()) made.writeInt(events.get(random.nextInt(events.size())));
                }
                case "BLOCK_UPDATE" -> {
                    Around1_14.position(server, made, random.nextInt(-100, 100), random.nextInt(-60, 300), random.nextInt(-100, 100));
                    number(made, state());
                }
                case "SECTION_BLOCKS_UPDATE" -> {
                    made.writeLong(random.nextLong());
                    if (server.olderThan(ProtocolVersion.v1_20)) made.writeBoolean(random.nextBoolean());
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

    /** Before 1.20.5 the kind of a world was sent by its name */
    private void world(final ByteBuf packet) {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_20_5)) number(packet, random.nextInt(20) == 0 ? 3 : random.nextInt(3));
        else Types.STRING.write(packet, List.of("minecraft:overworld", "overworld", "minecraft:the_nether", "test:flat").get(random.nextInt(4)));
        Types.STRING.write(packet, random.nextBoolean() ? "minecraft:overworld" : "a");
        packet.writeLong(random.nextLong());
        packet.writeByte(random.nextInt(4));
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
        return random.nextBoolean() ? random.nextInt(1900, 2200) : random.nextBoolean() ? random.nextInt(4200, 5700) : random.nextInt(30000);
    }

    private int item() {
        return random.nextInt(1, 1300);
    }

    /** An item that a jukebox plays */
    private int record() {
        final var names = data == null ? null : data.getFullItemMappings();
        if (names == null) return item();
        final int[] records = java.util.stream.IntStream.range(0, names.size()).filter(it -> names.identifier(it) != null && names.identifier(it).contains("music_disc_")).toArray();
        return records.length == 0 ? item() : any(records);
    }

    /** With names instead of what they show */
    private boolean isBeforeDisplays() {
        return server.olderThan(ProtocolVersion.v1_21_2);
    }

    private String recipe() {
        final int id = random.nextInt(RECIPES);
        return id % 2 == 0 ? "minecraft:r" + id : "test:r" + id;
    }

    private void items(final ByteBuf packet, final int count) {
        for (int i = 0; i < count; i++) {
            if (items != null && server.olderThan(ProtocolVersion.v1_20_5)) items.write(packet, false);
            else number(packet, random.nextInt(1, 3), item(), 0, 0);
        }
    }

    private String recipeType(final int id) {
        // The same since 1.20, but only the step to 1.20.5 has the names
        final var names = com.viaversion.viaversion.protocols.v1_20_3to1_20_5.Protocol1_20_3To1_20_5.MAPPINGS.getRecipeSerializerMappings();
        final String name = names.identifier(id);
        return name == null ? "a" : name;
    }

    private void ingredient(final ByteBuf packet) {
        final int count = random.nextInt(4);
        number(packet, count);
        items(packet, count);
    }

    /** As they are from 1.20.5 to 1.21 */
    private void recipes(final ByteBuf packet) {
        if (!isBeforeDisplays()) return;
        final boolean hasNames = server.olderThan(ProtocolVersion.v1_20_5);
        final int count = random.nextInt(1, 12);
        number(packet, count);
        for (int i = 0; i < count; i++) {
            // The last one has been gone since 1.20, but the steps still know its name
            final int type = random.nextInt(hasNames ? 24 : 23);
            if (hasNames) Types.STRING.write(packet, type == 23 ? "smithing" : recipeType(type));
            Types.STRING.write(packet, recipe());
            if (!hasNames) number(packet, type);
            final int width = random.nextInt(1, 4);
            final int height = random.nextInt(1, 4);
            final boolean isSizeFirst = server.olderThan(ProtocolVersion.v1_20_3);
            if (type == 0 && isSizeFirst) number(packet, width, height);
            if (type < 2 || type >= 15 && type < 20) Types.STRING.write(packet, random.nextInt(3) == 0 ? "group" : "");
            if ((type < 19 || type == 22) && server.newerThanOrEqualTo(ProtocolVersion.v1_19_3)) number(packet, random.nextInt(3)); // Its place in the book
            if (type == 0 && !isSizeFirst) number(packet, width, height);
            if (type == 1) number(packet, width);
            final int ingredients = type == 0 ? width * height : type == 1 ? width : type >= 15 && type < 20 ? 1 : type == 20 || type == 21 ? 3 : type == 23 ? 2 : 0;
            for (int one = 0; one < ingredients; one++) ingredient(packet);
            if (type < 2 || type >= 15 && type < 21 || type == 23) items(packet, 1);
            if (type == 0 && server.newerThanOrEqualTo(ProtocolVersion.v1_19_4)) packet.writeBoolean(random.nextBoolean());
            if (type >= 15 && type < 19) {
                packet.writeFloat(random.nextInt(3));
                number(packet, random.nextInt(300));
            }
        }
    }

    /** As they are since 1.21.2 */
    private void recipeDisplay(final ByteBuf packet) {
        final int type = random.nextInt(5);
        number(packet, type);
        final int[] size = {random.nextInt(1, 4), random.nextInt(1, 4)};
        if (type == 1) number(packet, size);
        if (type < 2) number(packet, type == 1 ? size[0] * size[1] : size[0]);
        final int parts = switch (type) {
            case 0 -> size[0] + 2;
            case 1 -> size[0] * size[1] + 2;
            case 2 -> 4;
            case 3 -> 3;
            default -> 5;
        };
        for (int i = 0; i < parts; i++) slotDisplay(packet, 0);
        if (type != 2) return;
        number(packet, random.nextInt(300));
        packet.writeFloat(random.nextInt(3));
    }

    private void slotDisplay(final ByteBuf packet, final int depth) {
        final int type = random.nextInt(depth > 1 ? 5 : 8);
        number(packet, type);
        switch (type) {
            case 2 -> number(packet, item());
            case 3 -> items(packet, 1);
            case 4 -> Types.STRING.write(packet, "minecraft:" + List.of("planks", "logs", "a").get(random.nextInt(3)));
            case 5 -> {
                for (int i = 0; i < 3; i++) slotDisplay(packet, depth + 1);
            }
            case 6 -> {
                for (int i = 0; i < 2; i++) slotDisplay(packet, depth + 1);
            }
            case 7 -> {
                final int count = random.nextInt(3);
                number(packet, count);
                for (int i = 0; i < count; i++) slotDisplay(packet, depth + 1);
            }
            default -> {
            }
        }
    }

    private static void number(final ByteBuf packet, final int... numbers) {
        for (final int number : numbers) Types.VAR_INT.writePrimitive(packet, number);
    }

    private void text(final ByteBuf packet) {
        if (server.olderThan(ProtocolVersion.v1_20_3)) Types.STRING.write(packet, tags.json());
        else Types.TRUSTED_TAG.write(packet, tags.text(2, false));
    }

    /** The id of one of those with data that has changed */
    void particle(final ByteBuf packet) {
        final var names = data == null ? null : data.getParticleMappings();
        if (names == null) return;
        final String name = PARTICLES.get(random.nextInt(PARTICLES.size()));
        number(packet, Math.max(0, names.id(name)));
        if (!name.equals("vibration") || server.newerThanOrEqualTo(ProtocolVersion.v1_19)) return;
        packet.writeLong(random.nextInt());
        Types.STRING.write(packet, random.nextBoolean() ? "minecraft:entity" : "block");
    }

    /** With three speeds and a kind of randomness, as it is since 26.3. Some are sent one by one to a client without that. */
    private void particles(final ByteBuf packet) {
        if (Around1_14.isBefore1_13(server)) return;
        if (server.olderThan(ProtocolVersion.v1_20_5)) {
            final var names = data.getParticleMappings();
            final int id = random.nextBoolean() ? random.nextInt(names.size()) : names.id(PARTICLES.get(random.nextInt(PARTICLES.size())));
            if (server.olderThan(ProtocolVersion.v1_19)) packet.writeInt(id);
            else number(packet, id);
            packet.writeBoolean(false);
            for (int i = 0; i < 3; i++) packet.writeDouble(random.nextInt(100));
            for (int i = 0; i < 3; i++) packet.writeFloat(random.nextInt(5) / 4F);
            packet.writeFloat(random.nextInt(2)); // The speed, and how many: both say whether the others are a color
            packet.writeInt(random.nextInt(2));
            if (id != names.id("vibration")) return;
            if (server.olderThan(ProtocolVersion.v1_19)) packet.writeLong(random.nextInt());
            if (server.olderThan(ProtocolVersion.v1_20_3)) Types.STRING.write(packet, List.of("block", "minecraft:block", "entity", "minecraft:entity", "a").get(random.nextInt(5)));
            else number(packet, random.nextInt(3));
            return;
        }
        if (!isSince26_3()) return;
        number(packet, data.getParticleMappings().id("flame"), 0, 1);
        for (int i = 0; i < 3; i++) packet.writeDouble(random.nextInt(100));
        for (int i = 0; i < 3; i++) packet.writeFloat(random.nextInt(4));
        final boolean isSame = random.nextBoolean();
        for (int i = 0; i < 3; i++) packet.writeFloat(isSame ? 2 : random.nextInt(4));
        number(packet, any(0, 1, 2, 3, 3, 100), any(0, 0, 1, 2));
    }

    private boolean isSince26_3() {
        final var particles = data == null ? null : data.getParticleMappings();
        return particles != null && particles.id("orange_poplar_leaves") != -1;
    }

    /** Of a saddle, which is data of the entity in older versions */
    void equipment(final ByteBuf packet) {
        final var names = data == null ? null : data.getFullItemMappings();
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
        team(packet, "team", new String[0]);
    }

    void team(final ByteBuf packet, final String name, final String[] entries) {
        Types.STRING.write(packet, name);
        final int action = random.nextInt(5);
        packet.writeByte(action);
        if (action == 0 || action == 2) about(packet);
        if (action != 1 && action != 2 && (entries.length > 0 || action == 0)) Types.STRING_ARRAY.write(packet, entries);
    }

    private void about(final ByteBuf packet) {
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
        if (server.olderThan(ProtocolVersion.v26_1)) {
            packet.writeLong(random.nextInt(-50000, 50000)); // Below 0 while the sun stands still, before 1.21.2
            return;
        }
        final int count = random.nextInt(3);
        number(packet, count);
        for (int i = 0; i < count; i++) {
            number(packet, i);
            Types.VAR_LONG.writePrimitive(packet, random.nextInt(100000));
            packet.writeFloat(0);
            packet.writeFloat(random.nextInt(2));
        }
    }

    private void tags(final ByteBuf packet) {
        number(packet, 3);
        Types.STRING.write(packet, "minecraft:block");
        number(packet, 2);
        for (final String name : new String[]{"minecraft:planks", "test:all"}) {
            Types.STRING.write(packet, name);
            number(packet, 2, random.nextInt(900), random.nextInt(900));
        }
        Types.STRING.write(packet, "minecraft:fluid");
        number(packet, 2);
        for (final String name : new String[]{"minecraft:water", "test:all"}) {
            Types.STRING.write(packet, name);
            number(packet, 3, random.nextInt(5), random.nextInt(5), random.nextInt(8));
        }
        Types.STRING.write(packet, "minecraft:item");
        number(packet, 3);
        for (final String name : new String[]{"minecraft:planks", "logs", "test:all"}) {
            Types.STRING.write(packet, name);
            number(packet, 3, item(), item(), item());
        }
    }

    private void blockEntity(final ByteBuf packet) {
        final var types = data == null ? null : data.getBlockEntityMappings();
        if (types == null) return;
        int id = random.nextInt(types.size());
        for (int tries = 0; tries < 8 && (types.identifier(id) == null || !WITH_CONTENT.contains(Key.stripMinecraftNamespace(types.identifier(id)))); tries++) id = random.nextInt(types.size());
        packet.writeLong(random.nextLong());
        number(packet, id);
        final String type = types.identifier(id);
        (server.olderThan(ProtocolVersion.v1_20_2) ? Types.NAMED_COMPOUND_TAG : Types.TRUSTED_COMPOUND_TAG).write(packet, tags.blockEntity(type != null ? type : List.of("skull", "banner", "sign", "chest").get(random.nextInt(4))));
    }
}
