import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.entities.EntityType;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_14;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_15;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_16;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_16_2;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonElement;
import com.viaversion.viaversion.libs.gson.JsonParser;
import com.viaversion.viabackwards.protocol.v1_16to1_15_2.Protocol1_16To1_15_2;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import com.viaversion.viaversion.protocols.v1_13_2to1_14.Protocol1_13_2To1_14;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** What the steps from 1.15.2 to 1.16 and back only do for few packets: ids of players, attributes, texts, worlds and entities that are new in 1.16. */
final class Around1_16 {
    private static final String LONG_NAME = "a:0123456789012345678901234567890123456789";
    private static final String ID = "00000001-0000-0002-0000-000300000004";

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final int player;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_16(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server, final int player) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
        this.player = player;
    }

    /** Whether one of both is before 1.16. Servers since 1.19 say all of it in other ways. */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return (client.olderThan(ProtocolVersion.v1_16) || server.olderThan(ProtocolVersion.v1_16)) && server.olderThan(ProtocolVersion.v1_19) && server.newerThanOrEqualTo(ProtocolVersion.v1_13);
    }

    private boolean isOld() {
        return server.olderThan(ProtocolVersion.v1_16);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        final int kind = random.nextInt(14);
        // Around1_14 has menus and entities as they were before it
        if (Around1_14.isBefore(server) && Set.of(7, 9, 10, 12).contains(kind)) return List.of();
        switch (kind) {
            case 0 -> blockEntity();
            case 1 -> equipment();
            case 2, 3 -> items();
            case 4 -> chat();
            case 5 -> attributes();
            case 6 -> channel();
            case 7 -> menu();
            case 8 -> recipes();
            case 9 -> spawn();
            case 10 -> data();
            case 11 -> commands();
            case 12 -> health();
            default -> {
                switch (random.nextInt(3)) {
                    case 0 -> interact();
                    case 1 -> sound();
                    default -> world();
                }
            }
        }
        return List.copyOf(all);
    }

    private ByteBuf toClient(final String name) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name).getId());
        all.add(new Around1_19_3.Said(Direction.CLIENTBOUND, packet));
        return packet;
    }

    private ByteBuf toServer(final String name) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name).getId());
        all.add(new Around1_19_3.Said(Direction.SERVERBOUND, packet));
        return packet;
    }

    private String any(final String... all) {
        return all[random.nextInt(all.length)];
    }

    private static CompoundTag tag(final String text) {
        return SNBT.deserializeCompoundTag(text);
    }

    private String text() {
        return any("{\"text\":\"a\",\"color\":\"" + color() + "\",\"extra\":[{\"text\":\"b\",\"color\":\"" + color() + "\"}]}",
            "{\"score\":{\"name\":\"a\",\"objective\":\"b\",\"value\":\"c\"}}", "{\"score\":{\"name\":\"a\",\"objective\":\"b\"},\"extra\":[\"d\"]}", "{\"score\":{\"value\":1},\"text\":\"a\"}", "{\"score\":1}",
            "{\"text\":\"a\",\"clickEvent\":{\"action\":\"" + any("copy_to_clipboard", "open_url") + "\",\"value\":\"b\"}}", "{\"text\":\"a\",\"clickEvent\":{\"value\":\"b\"}}", "{\"text\":\"a\",\"clickEvent\":[]}",
            "{\"text\":\"a\",\"hoverEvent\":{\"action\":\"show_text\",\"" + any("contents", "value") + "\":{\"text\":\"b\",\"color\":\"" + color() + "\"}}}",
            "{\"text\":\"a\",\"hoverEvent\":{\"action\":\"show_item\",\"contents\":" + any("\"minecraft:stone\"", "{\"id\":\"minecraft:stone\",\"count\":2,\"tag\":\"{a:1b}\"}", "{\"id\":\"minecraft:stone\",\"tag\":\"{\"}") + "}}",
            "{\"text\":\"a\",\"hoverEvent\":{\"action\":\"show_entity\",\"contents\":{\"type\":\"minecraft:zombified_piglin\",\"id\":\"" + ID + "\",\"name\":{\"text\":\"c\"}}}}",
            "{\"text\":\"a\",\"hoverEvent\":{\"action\":\"show_entity\",\"contents\":{\"type\":\"minecraft:pig\"}}}",
            "{\"translate\":\"" + any("block.minecraft.banner", "entity.minecraft.zombie_pigman", "key.swapHands", "attribute.name.generic.armorToughness", "block.minecraft.soul_soil") + "\",\"with\":[{\"translate\":\"biome.minecraft.nether\"}]}");
    }

    private String color() {
        return any("red", "#", "#12", "#ffffff", "#00aa01", "#-1", "#+80", "#80000000", "#gg", "#aa5500", "#5a5a5a", "#fedcba", "#123456", "#C0FFEE");
    }

    private JsonElement json() {
        return JsonParser.parseString(text());
    }

    /** With names and ids of before 1.16 or of since then, now and then those of the other side */
    private void blockEntity() {
        final boolean isOld = random.nextInt(10) == 0 ? !isOld() : isOld();
        final var packet = toClient("BLOCK_ENTITY_DATA");
        Around1_14.position(server, packet, 1, 2, 3);
        final int kind = random.nextInt(4);
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_18)) {
            all.clear();
            return;
        }
        packet.writeByte(new int[]{5, 4, 9, 1}[kind]);
        final String uuid = isOld ? "\"" + any(ID, "1-2-3-4-5", ID, "x") + "\"" : any("[I;1,2,-3,4]", "[I;1,2,3,4]", "[I;1,2]", "1");
        final String prefix = random.nextInt(4) == 0 ? "" : "minecraft:";
        final String inside = switch (kind) {
            case 0 -> prefix + "conduit\"," + (isOld ? "target_uuid" : "Target") + ":" + uuid;
            case 1 -> prefix + "skull\"," + (isOld ? "Owner" : "SkullOwner") + any(":1b", ":{Name:\"a\",Id:" + uuid + ",Properties:{textures:[{Value:\"x\"}]}}", ":{Id:" + uuid + ",Name:\"b\"}", ":{Name:\"c\"}");
            case 2 -> prefix + "sign\",Text1:" + quoted(text()) + ",Text2:" + quoted(any("a", "\"b\"", "{", "null", "[]")) + (random.nextBoolean() ? "" : ",Text4:" + quoted(text()));
            default -> prefix + "mob_spawner\"" + any("", ",SpawnData:{}", ",SpawnData:{id:\"minecraft:pig\"}", ",SpawnData:{id:\"minecraft:zombie_pigman\"}");
        };
        Types.NAMED_COMPOUND_TAG.write(packet, tag("{x:1,id:\"" + inside + ",z:3}"));
    }

    private static String quoted(final String text) {
        return "\"" + text.replace("\\", "\\\\").replace("\"", "\\\"") + "\"";
    }

    /** One that the steps around 1.16 look into: heads, written books, new enchantments and attributes */
    private Item item(final ProtocolVersion of) {
        if (random.nextInt(6) == 0) return null;
        final boolean isOld = random.nextInt(10) == 0 ? of.newerThanOrEqualTo(ProtocolVersion.v1_16) : of.olderThan(ProtocolVersion.v1_16);
        final int[] heads = {before(771, of), 838, 839, 954};
        final int[] books = {before(759, of), 826, 827, 942};
        final String uuid = isOld ? "\"" + any(ID, "1-2-3-4-5") + "\"" : any("[I;1,2,-3,4]", "[I;1,2,3,4]");
        final String modifier = "{AttributeName:\"" + any("generic.maxHealth", "minecraft:generic.max_health", "generic.max_health", "a", "zombie.spawnReinforcements") + "\",Name:\"" + any("generic.attackSpeed", "generic.attack_speed", "b c") + "\","
            + any("UUIDLeast:1L,UUIDMost:-2L", "UUID:[I;1,-2,3,4]", "UUID:[I;1,2]", "UUIDLeast:3L") + ",Amount:1d}";
        final String enchantments = "[{id:\"minecraft:" + any("soul_speed", "sharpness") + "\",lvl:" + any("1s", "3s", "12") + "},{id:\"" + any("soul_speed", "minecraft:mending") + "\"},{lvl:1s}]";
        return switch (random.nextInt(5)) {
            case 0 -> new DataItem(heads[random.nextInt(heads.length)], (byte) 1, tag("{SkullOwner:" + any("\"a\"", "{Id:" + uuid + ",Name:\"b\"}", "{Id:" + uuid + "}", "{Name:\"c\"}") + "}"));
            case 1 -> new DataItem(books[random.nextInt(books.length)], (byte) 1, tag("{pages:[" + quoted(text()) + "," + quoted(any("a", "{", "{\"text\":\"b\"}", "")) + "],title:\"a\"}"));
            case 2 -> new DataItem(random.nextInt(700), (byte) 2, tag("{" + any("Enchantments", "StoredEnchantments") + ":" + enchantments + any("", ",display:{Lore:[" + quoted(text()) + "," + quoted(any("a", "\"b\"", "{")) + "]}", ",display:{Name:" + quoted(text()) + "}") + "}"));
            case 3 -> new DataItem(random.nextInt(700), (byte) 2, tag("{AttributeModifiers:[" + modifier + "," + modifier + "]}"));
            default -> new DataItem(random.nextInt(960), (byte) 3, null);
        };
    }

    /** The number of an item of 1.15 in another version */
    private static int before(final int id, final ProtocolVersion of) {
        if (Around1_14.isBefore(of)) {
            for (int i = 0; i < 1000; i++) if (Protocol1_13_2To1_14.MAPPINGS.getNewItemId(i) == id) return i;
            throw new IllegalStateException();
        }
        if (of.olderThan(ProtocolVersion.v1_16)) return id;
        for (int i = id; i < 1000; i++) if (Protocol1_16To1_15_2.MAPPINGS.getNewItemId(i) == id) return i;
        throw new IllegalStateException();
    }

    private void items() {
        if (random.nextInt(3) == 0 && client.newerThanOrEqualTo(ProtocolVersion.v1_13) && client.olderThan(ProtocolVersion.v1_20_2)) {
            final var put = toServer("SET_CREATIVE_MODE_SLOT");
            put.writeShort(1);
            Around1_14.item(client).write(put, item(client));
            return;
        }
        final var set = toClient("CONTAINER_SET_SLOT");
        set.writeByte(0);
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_17_1)) Types.VAR_INT.writePrimitive(set, 1);
        set.writeShort(2);
        Around1_14.item(server).write(set, item(server));
    }

    private void equipment() {
        if (isOld()) {
            final var packet = toClient("SET_EQUIPPED_ITEM");
            Types.VAR_INT.writePrimitive(packet, 5);
            Types.VAR_INT.writePrimitive(packet, random.nextInt(6));
            Around1_14.item(server).write(packet, item(server));
            return;
        }
        final var packet = toClient("SET_EQUIPMENT");
        Types.VAR_INT.writePrimitive(packet, 5);
        for (int more = random.nextInt(4); more >= 0; more--) {
            packet.writeByte(random.nextInt(6) | (more > 0 ? 128 : 0));
            Types.ITEM1_13_2.write(packet, item(server));
        }
    }

    private void chat() {
        final var chat = toClient("CHAT");
        Types.COMPONENT.write(chat, json());
        chat.writeByte(random.nextInt(3));
        if (!isOld()) Types.UUID.write(chat, new UUID(0, random.nextInt(2)));
    }

    /** Those of the player are said again in the next world */
    private void attributes() {
        for (int i = random.nextInt(1, 3); i > 0; i--) {
            final var packet = toClient("UPDATE_ATTRIBUTES");
            Types.VAR_INT.writePrimitive(packet, random.nextInt(4) == 0 ? 5 : player);
            final int count = random.nextInt(4);
            if (server.newerThanOrEqualTo(ProtocolVersion.v1_17)) Types.VAR_INT.writePrimitive(packet, count);
            else packet.writeInt(count);
            for (int j = 0; j < count; j++) {
                Types.STRING.write(packet, any("generic.maxHealth", "generic.movementSpeed", "minecraft:generic.max_health", "generic.attack_speed", "zombie.spawnReinforcements", "a:b", "a", "A b"));
                packet.writeDouble(j);
                final int modifiers = random.nextInt(3);
                Types.VAR_INT.writePrimitive(packet, modifiers);
                for (int k = 0; k < modifiers; k++) packet.writeLong(k).writeLong(random.nextInt(3)).writeDouble(2).writeByte(random.nextInt(3));
            }
        }
        if (random.nextBoolean()) world();
    }

    private void world() {
        final var packet = toClient("RESPAWN");
        if (isOld()) {
            packet.writeInt(random.nextInt(-1, 2));
            if (server.newerThanOrEqualTo(ProtocolVersion.v1_15)) packet.writeLong(5);
            if (Around1_14.isBefore(server)) packet.writeByte(2);
            packet.writeByte(1);
            Types.STRING.write(packet, any("default", "flat"));
            return;
        }
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_16_2)) {
            all.removeLast();
            return;
        }
        Types.STRING.write(packet, any("minecraft:overworld", "the_nether", "minecraft:the_end", "a"));
        Types.STRING.write(packet, any("minecraft:overworld", "a"));
        packet.writeLong(6).writeByte(random.nextInt(4)).writeByte(-1);
        for (int i = 0; i < 3; i++) packet.writeBoolean(random.nextBoolean());
    }

    private void channel() {
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) return;
        final var packet = toServer("CUSTOM_PAYLOAD");
        Types.STRING.write(packet, any("minecraft:register", "register", "minecraft:unregister", LONG_NAME, "a:b"));
        packet.writeBytes(any("a:b", "a:b\0" + LONG_NAME + "\0c:d", LONG_NAME, "", "\0\0", "a:b\0\0", "\0a:b", "\u00e4:\ud83d\ude00").getBytes(StandardCharsets.UTF_8));
        if (random.nextInt(5) == 0) packet.writeByte(0xc3).writeByte('a').writeByte(0xff);
    }

    private void menu() {
        if (random.nextBoolean()) {
            toClient("CONTAINER_SET_DATA").writeByte(1).writeShort(random.nextInt(3, 8)).writeShort(random.nextInt(9, 14));
            return;
        }
        final var packet = toClient("OPEN_SCREEN");
        Types.VAR_INT.writePrimitive(packet, 1);
        Types.VAR_INT.writePrimitive(packet, random.nextInt(18, 24));
        Types.COMPONENT.write(packet, json());
        if (random.nextBoolean() && client.olderThan(ProtocolVersion.v1_20_2)) {
            Types.VAR_INT.writePrimitive(toServer("SWING"), 0);
            if (random.nextBoolean()) toServer("CONTAINER_CLOSE").writeByte(1);
            else toClient("CONTAINER_CLOSE").writeByte(1);
            Types.VAR_INT.writePrimitive(toServer("SWING"), 0);
        }
    }

    private void recipes() {
        if (isOld()) return;
        final var packet = toClient("UPDATE_RECIPES");
        final int count = random.nextInt(4);
        Types.VAR_INT.writePrimitive(packet, count);
        for (int i = 0; i < count; i++) {
            final boolean isSmithing = random.nextBoolean();
            Types.STRING.write(packet, isSmithing ? any("minecraft:smithing", "smithing") : "minecraft:stonecutting");
            Types.STRING.write(packet, "a:" + i);
            if (!isSmithing) Types.STRING.write(packet, "group");
            for (int j = isSmithing ? 2 : 1; j > 0; j--) {
                final Item[] ingredients = new Item[random.nextInt(3)];
                for (int k = 0; k < ingredients.length; k++) ingredients[k] = item(server);
                Types.ITEM1_13_2_ARRAY.write(packet, ingredients);
            }
            Types.ITEM1_13_2.write(packet, item(server));
        }
    }

    private int id(final EntityType of1_14, final EntityType of1_15, final EntityType of1_16, final EntityType of1_16_2) {
        return (server.olderThan(ProtocolVersion.v1_15) ? of1_14 : isOld() ? of1_15 : server.olderThan(ProtocolVersion.v1_16_2) ? of1_16 : of1_16_2).getId();
    }

    private void spawn() {
        if (isOld() && random.nextBoolean()) {
            final var lightning = toClient("ADD_GLOBAL_ENTITY");
            Types.VAR_INT.writePrimitive(lightning, 105);
            lightning.writeByte(random.nextInt(4) == 0 ? 2 : 1).writeDouble(1).writeDouble(2).writeDouble(3);
            return;
        }
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_17)) return;
        final var packet = toClient("ADD_ENTITY");
        Types.VAR_INT.writePrimitive(packet, 106);
        Types.UUID.write(packet, new UUID(1, 2));
        Types.VAR_INT.writePrimitive(packet, switch (random.nextInt(4)) {
            case 0 -> isOld() ? id(EntityTypes1_14.ARROW, EntityTypes1_15.ARROW, null, null) : id(null, null, EntityTypes1_16.LIGHTNING_BOLT, EntityTypes1_16_2.LIGHTNING_BOLT);
            case 1 -> id(EntityTypes1_14.FALLING_BLOCK, EntityTypes1_15.FALLING_BLOCK, EntityTypes1_16.FALLING_BLOCK, EntityTypes1_16_2.FALLING_BLOCK);
            case 2 -> id(EntityTypes1_14.PIG, EntityTypes1_15.PIG, EntityTypes1_16.HOGLIN, EntityTypes1_16_2.HOGLIN);
            default -> random.nextInt(105);
        });
        packet.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(4).writeByte(5).writeInt(random.nextInt(20_000)).writeShort(1).writeShort(2).writeShort(3);
    }

    /** Entities whose data is another one in 1.16 */
    private void data() {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_17)) return;
        final int kind = random.nextInt(isOld() ? 3 : 7);
        final int type = switch (kind) {
            case 0 -> id(EntityTypes1_14.WOLF, EntityTypes1_15.WOLF, EntityTypes1_16.WOLF, EntityTypes1_16_2.WOLF);
            case 1 -> id(EntityTypes1_14.ARROW, EntityTypes1_15.ARROW, EntityTypes1_16.ARROW, EntityTypes1_16_2.ARROW);
            case 2 -> id(EntityTypes1_14.FISHING_BOBBER, EntityTypes1_15.FISHING_BOBBER, EntityTypes1_16.FISHING_BOBBER, EntityTypes1_16_2.FISHING_BOBBER);
            case 3 -> id(null, null, EntityTypes1_16.STRIDER, EntityTypes1_16_2.STRIDER);
            case 4 -> id(null, null, EntityTypes1_16.PIGLIN, EntityTypes1_16_2.PIGLIN);
            case 5 -> id(null, null, EntityTypes1_16.HOGLIN, EntityTypes1_16_2.HOGLIN);
            default -> id(null, null, EntityTypes1_16.ZOGLIN, EntityTypes1_16_2.ZOGLIN);
        };
        final boolean isThing = kind == 1 || kind == 2;
        final var spawn = toClient(isThing ? "ADD_ENTITY" : "ADD_MOB");
        Types.VAR_INT.writePrimitive(spawn, 107);
        Types.UUID.write(spawn, new UUID(1, 2));
        Types.VAR_INT.writePrimitive(spawn, type);
        spawn.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(4).writeByte(5);
        if (isThing) spawn.writeInt(1);
        else spawn.writeByte(6);
        spawn.writeShort(1).writeShort(2).writeShort(3);
        if (!isThing && server.olderThan(ProtocolVersion.v1_15)) spawn.writeByte(255);
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var packet = toClient("SET_ENTITY_DATA");
            Types.VAR_INT.writePrimitive(packet, 107);
            for (int j = random.nextInt(1, 4); j > 0; j--) {
                if (isThing) {
                    packet.writeByte(random.nextInt(7, 10));
                    Types.VAR_INT.writePrimitive(packet, 1);
                    Types.VAR_INT.writePrimitive(packet, random.nextInt(3));
                    continue;
                }
                final int index = random.nextInt(15, 21);
                packet.writeByte(index);
                final int kindOfData = kind == 0 ? (index == 16 ? 0 : 1) : random.nextInt(4) == 0 ? 1 : 7;
                Types.VAR_INT.writePrimitive(packet, kindOfData);
                packet.writeByte(random.nextInt(kindOfData == 7 ? 2 : 8));
            }
            packet.writeByte(255);
        }
    }

    /** Whether something is dead is in its data, and until 1.14.4 only there. Bees are new in 1.15, and so is how fast they fly. */
    private void health() {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_17)) return;
        final int id = random.nextInt(4) == 0 ? player : 108;
        if (id != player) {
            final var spawn = toClient("ADD_MOB");
            Types.VAR_INT.writePrimitive(spawn, id);
            Types.UUID.write(spawn, new UUID(1, 2));
            Types.VAR_INT.writePrimitive(spawn, id(EntityTypes1_14.PIG, EntityTypes1_15.BEE, EntityTypes1_16.BEE, EntityTypes1_16_2.BEE));
            spawn.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(4).writeByte(5).writeByte(6).writeShort(1).writeShort(2).writeShort(3);
            if (server.olderThan(ProtocolVersion.v1_15)) spawn.writeByte(255);
        }
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            final var packet = toClient("SET_ENTITY_DATA");
            Types.VAR_INT.writePrimitive(packet, id);
            packet.writeByte(random.nextInt(6) == 0 ? 7 : 8);
            Types.VAR_INT.writePrimitive(packet, 2);
            packet.writeFloat(random.nextInt(-1, 3)).writeByte(255);
        }
        final var packet = toClient("UPDATE_ATTRIBUTES");
        Types.VAR_INT.writePrimitive(packet, id);
        packet.writeInt(2);
        for (int i = 0; i < 2; i++) {
            Types.STRING.write(packet, (isOld() ? "" : "minecraft:") + "generic." + (random.nextBoolean() ? isOld() ? "flyingSpeed" : "flying_speed" : "armor"));
            packet.writeDouble(1);
            Types.VAR_INT.writePrimitive(packet, 1);
            packet.writeLong(1).writeLong(2).writeDouble(2).writeByte(1);
        }
    }

    private void commands() {
        final var packet = toClient("COMMANDS");
        Types.VAR_INT.writePrimitive(packet, 2);
        packet.writeByte(0);
        Types.VAR_INT.writePrimitive(packet, 1);
        Types.VAR_INT.writePrimitive(packet, 1);
        packet.writeByte(6);
        Types.VAR_INT.writePrimitive(packet, 0);
        Types.STRING.write(packet, "a");
        Types.STRING.write(packet, any("minecraft:uuid", "minecraft:block_pos", "minecraft:game_profile"));
        Types.VAR_INT.writePrimitive(packet, 0);
    }

    private void interact() {
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) return;
        if (random.nextBoolean()) {
            final var sneak = toServer("PLAYER_COMMAND");
            Types.VAR_INT.writePrimitive(sneak, player);
            Types.VAR_INT.writePrimitive(sneak, random.nextInt(3));
            Types.VAR_INT.writePrimitive(sneak, 0);
        }
        final var packet = toServer("INTERACT");
        Types.VAR_INT.writePrimitive(packet, 5);
        final int action = random.nextInt(3);
        Types.VAR_INT.writePrimitive(packet, action);
        if (action == 2) packet.writeFloat(1).writeFloat(2).writeFloat(3);
        if (action != 1) Types.VAR_INT.writePrimitive(packet, random.nextInt(2));
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_16)) packet.writeBoolean(random.nextBoolean());
    }

    private void sound() {
        final var packet = toClient("CUSTOM_SOUND");
        Types.STRING.write(packet, any("a:b", "minecraft:entity.pig.ambient", "entity.zombie_pigman.angry", "minecraft:music_disc.pigstep", "block.nether_ore.break", "minecraft:entity.piglin.angry", "minecraft:entity.parrot.imitate.zombie_pigman"));
        Types.VAR_INT.writePrimitive(packet, 1);
        packet.writeInt(1).writeInt(2).writeInt(3).writeFloat(1).writeFloat(1);
    }

    /** What is shown in the list of servers */
    static String status(final RandomGenerator random, final ProtocolVersion server) {
        final var around = new Around1_16(random, null, null, server, server, 0);
        final String player = "{\"name\":" + quoted(around.any("a", "a\\nb", "\\n", "a\\n\\nb\\n", "\\nc")).replace("\\\\n", "\\n") + ",\"id\":\"" + ID + "\"}";
        return "{\"version\":{\"name\":\"1\",\"protocol\":" + server.getVersion() + "}" + around.any("", ",\"description\":" + around.text(), ",\"description\":\"a\"")
            + around.any("", ",\"players\":{\"max\":1,\"online\":2}", ",\"players\":{\"max\":1,\"online\":2,\"sample\":[" + player + "," + player + "]}", ",\"players\":{\"sample\":[" + player + ",{\"name\":\"d\"}]}",
            ",\"players\":{\"sample\":[{\"name\":\"d\\ne\"}]}", ",\"players\":1", ",\"players\":{\"sample\":{}}", ",\"players\":{\"sample\":[1]}") + "}";
    }
}
