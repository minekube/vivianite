import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.entities.EntityType;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_9;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_10;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_11;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_12;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_13;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_14;
import com.viaversion.viaversion.api.minecraft.entities.ObjectType;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonParser;
import com.viaversion.viaversion.protocols.v1_13_2to1_14.Protocol1_13_2To1_14;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;
import java.util.stream.Stream;

/** How things were written before 1.14, and packets that the steps around 1.14 change */
final class Around1_14 {
    private static final List<String> MENUS = List.of("minecraft:container", "minecraft:crafting_table", "minecraft:furnace", "minecraft:dropper", "minecraft:dispenser", "minecraft:enchanting_table", "minecraft:brewing_stand",
        "minecraft:villager", "minecraft:beacon", "minecraft:anvil", "minecraft:hopper", "minecraft:shulker_box", "EntityHorse", "a");
    private static final List<String> TITLES = List.of("{\"translate\":\"block.minecraft.beacon.name\"}", "{\"translate\":\"block.minecraft.beacon\"}", "{\"translate\":\"a.name\"}", "{\"text\":\"a\"}", "\"b\"",
        "{\"text\":\"\",\"extra\":[{\"translate\":\"block.a.name\",\"with\":[{\"translate\":\"block.name\"}]}]}");
    private static final List<String> RECIPES = List.of("crafting_shapeless", "crafting_shaped", "smelting", "crafting_special_banneraddpattern", "crafting_special_repairitem", "crafting_special_mapcloning", "blasting", "smoking", "campfire_cooking", "stonecutting");
    private static final List<String> SOUNDS = List.of("item.book.page_turn", "minecraft:entity.parrot.imitate.panda", "block.bamboo.break", "minecraft:block.bamboo.fall", "entity.parrot.imitate.enderman", "a:b");
    private static final List<String> SHOWN = List.of("\"{id:\\\"minecraft:stone\\\",Count:1b}\"", "\"{id:\\\"a\\\",tag:{display:{Lore:[\\\"\\u00a7cred\\\",\\\"b\\\"]}}}\"", "[{\"text\":\"{tag:{display:{Name:\\\"a\\\",Lore:[]}}}\"}]", "{\"text\":\"{\"}", "\"{tag:{display:{Lore:[1,2]}}}\"", "\"[1]\"");
    /** Titles that 1.13 has to get as old text */
    private static final List<String> FORMATTED = List.of("{\"translate\":\"container.chest\"}", "{\"translate\":\"container.chest\",\"color\":\"red\"}", "{\"text\":\"a\",\"bold\":true,\"extra\":[{\"text\":\"b\",\"color\":\"blue\"},\"c\"]}", "\"a\"",
        "[\"a\",{\"text\":\"b\",\"italic\":true}]", "{\"text\":\"\"}", "{\"translate\":\"entity.minecraft.pig\",\"with\":[\"a\"]}", "{\"keybind\":\"key.jump\"}", "{\"a\":1}", "null");
    private static final int ME = 109, OTHER = 110;

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final int player;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_14(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server, final int player) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
        this.player = player;
    }

    /** Whether the step between them is there, and the server is near it */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return (isBefore(client) != isBefore(server) || isBefore(client)) && server.olderThan(ProtocolVersion.v1_15) && server.newerThanOrEqualTo(ProtocolVersion.v1_13);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        if (isBefore(client) && isBefore(server) && random.nextInt(3) != 0) {
            around1_13();
            return List.copyOf(all);
        }
        switch (random.nextInt(12)) {
            case 0 -> menu();
            case 1 -> trades();
            case 2 -> recipes();
            case 3, 4 -> data();
            case 5 -> player();
            case 6 -> commands();
            case 7 -> {
                final var sound = toClient("CUSTOM_SOUND");
                Types.STRING.write(sound, any(SOUNDS));
                number(sound, 1);
                sound.writeInt(1).writeInt(2).writeInt(3).writeFloat(1).writeFloat(1);
            }
            case 8 -> armor();
            case 9 -> {
                final var chat = toClient("CHAT");
                Types.COMPONENT.write(chat, JsonParser.parseString("{\"text\":\"a\",\"hoverEvent\":{\"action\":\"show_item\",\"value\":" + any(SHOWN) + "}}"));
                chat.writeByte(0);
            }
            case 10 -> creative();
            default -> {
                if (random.nextBoolean()) book();
                else event();
            }
        }
        return List.copyOf(all);
    }

    /** What the versions from 1.13 to 1.13.2 do in different ways */
    private void around1_13() {
        switch (random.nextInt(9)) {
            case 0 -> {
                if (isBefore1_13(client)) return;
                final var asks = toServer("COMMAND_SUGGESTION");
                number(asks, 1);
                Types.STRING.write(asks, any(List.of("/a", "a", "/", "", "//a b")));
                final var answer = toClient("COMMAND_SUGGESTIONS");
                final int count = random.nextInt(3);
                number(answer, 1, random.nextInt(-1, 5), 2, count);
                for (int i = 0; i < count; i++) {
                    Types.STRING.write(answer, "b");
                    Types.OPTIONAL_COMPONENT.write(answer, random.nextBoolean() ? null : JsonParser.parseString(any(TITLES)));
                }
            }
            case 1 -> {
                if (isBefore1_13(client)) return;
                final var book = toServer("EDIT_BOOK");
                item(client).write(book, item());
                book.writeBoolean(random.nextBoolean());
                if (client.newerThan(ProtocolVersion.v1_13)) number(book, random.nextInt(2));
            }
            case 2 -> {
                final var boss = toClient("BOSS_EVENT");
                Types.UUID.write(boss, new UUID(1, random.nextInt(2)));
                final int action = random.nextInt(6);
                number(boss, action);
                if (action == 0 || action == 3) Types.COMPONENT.write(boss, JsonParser.parseString(any(TITLES)));
                if (action == 0 || action == 2) boss.writeFloat(1);
                if (action == 0 || action == 4) number(boss, 1, 2);
                if (action == 0 || action == 5) boss.writeByte(random.nextInt(random.nextInt(4) == 0 ? 256 : 8));
            }
            case 3 -> {
                final var event = toClient("LEVEL_EVENT");
                final int kind = any(List.of(2000, 2000, 1010, 2001, 1));
                event.writeInt(kind);
                position(server, event, random.nextInt(-9, 9), random.nextInt(256), 3);
                event.writeInt(random.nextInt(kind == 2000 ? 10 : kind == 1010 ? 800 : 8600)).writeBoolean(false);
            }
            case 4 -> {
                final var menu = toClient("OPEN_SCREEN").writeByte(1);
                Types.STRING.write(menu, "minecraft:chest");
                Types.COMPONENT.write(menu, JsonParser.parseString(any(FORMATTED)));
                menu.writeByte(27);
            }
            case 5 -> {
                final var commands = toClient("COMMANDS");
                number(commands, 2);
                commands.writeByte(0);
                number(commands, 1, 1);
                commands.writeByte(6);
                number(commands, 0);
                Types.STRING.write(commands, "a");
                Types.STRING.write(commands, any(List.of("minecraft:dimension", "minecraft:column_pos", "minecraft:vec2", "minecraft:block_pos")));
                number(commands, 0);
            }
            case 6 -> particles();
            case 7 -> {
                final var advancements = toClient("UPDATE_ADVANCEMENTS").writeBoolean(random.nextBoolean());
                final int count = random.nextInt(3);
                number(advancements, count);
                for (int i = 0; i < count; i++) {
                    Types.STRING.write(advancements, "a:" + i);
                    Types.OPTIONAL_STRING.write(advancements, i == 0 ? null : "a:0");
                    final boolean isShown = random.nextBoolean();
                    advancements.writeBoolean(isShown);
                    if (isShown) {
                        Types.COMPONENT.write(advancements, JsonParser.parseString(any(TITLES)));
                        Types.COMPONENT.write(advancements, JsonParser.parseString(any(TITLES)));
                        write(advancements, item());
                        number(advancements, 1);
                        final int flags = random.nextInt(8);
                        advancements.writeInt(flags);
                        if ((flags & 1) != 0) Types.STRING.write(advancements, "minecraft:a.png");
                        advancements.writeFloat(1).writeFloat(2);
                    }
                    Types.STRING_ARRAY.write(advancements, new String[] {"c"});
                    number(advancements, 1);
                    Types.STRING_ARRAY.write(advancements, new String[] {"c"});
                }
                number(advancements, 0, 0);
            }
            default -> things();
        }
    }

    private void particles() {
        final int kind = any(List.of(27, 27, 3, 20, 11, 1));
        final var packet = toClient("LEVEL_PARTICLES");
        packet.writeInt(kind).writeBoolean(false);
        for (int i = 0; i < 7; i++) packet.writeFloat(i);
        packet.writeInt(4);
        particle(packet, kind);
    }

    private void particle(final ByteBuf packet, final int kind) {
        if (kind == 27) write(packet, item());
        if (kind == 3 || kind == 20) number(packet, random.nextInt(8600));
        if (kind == 11) packet.writeFloat(1).writeFloat(0).writeFloat(0).writeFloat(1);
    }

    /** Data of things that shoot or carry a block, and an item and a particle as data */
    private void things() {
        final var kind = any(List.of(EntityTypes1_13.EntityType.ARROW, EntityTypes1_13.EntityType.SPECTRAL_ARROW, EntityTypes1_13.EntityType.TRIDENT, EntityTypes1_13.EntityType.MINECART,
            EntityTypes1_13.EntityType.FALLING_BLOCK, EntityTypes1_13.EntityType.AREA_EFFECT_CLOUD, EntityTypes1_13.EntityType.ITEM));
        spawn(OTHER, kind.getId());
        final var data = toClient("SET_ENTITY_DATA");
        number(data, OTHER);
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            switch (random.nextInt(6)) {
                case 0 -> {
                    data.writeByte(7);
                    number(data, 12);
                    data.writeBoolean(false);
                }
                case 1 -> {
                    data.writeByte(8);
                    number(data, 1, random.nextInt(4));
                }
                case 2 -> {
                    data.writeByte(9);
                    number(data, any(List.of(1, 13)), random.nextInt(8600));
                }
                case 3 -> {
                    final int particle = any(List.of(27, 27, 3, 20, 11, 1));
                    data.writeByte(9);
                    number(data, 15, particle);
                    particle(data, particle);
                }
                case 4 -> {
                    data.writeByte(6);
                    number(data, 6);
                    write(data, item());
                }
                default -> {
                    data.writeByte(2);
                    number(data, 5);
                    Types.OPTIONAL_COMPONENT.write(data, random.nextBoolean() ? null : JsonParser.parseString(any(TITLES)));
                }
            }
        }
        data.writeByte(255);
    }

    private static void number(final ByteBuf packet, final int... numbers) {
        for (final int it : numbers) Types.VAR_INT.writePrimitive(packet, it);
    }

    private <T> T any(final List<T> all) {
        return all.get(random.nextInt(all.size()));
    }

    private ByteBuf toClient(final String name) {
        final ByteBuf packet = Unpooled.buffer();
        number(packet, ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name).getId());
        all.add(new Around1_19_3.Said(Direction.CLIENTBOUND, packet));
        return packet;
    }

    private ByteBuf toServer(final String name) {
        final ByteBuf packet = Unpooled.buffer();
        number(packet, ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name).getId());
        all.add(new Around1_19_3.Said(Direction.SERVERBOUND, packet));
        return packet;
    }

    /** Until 1.13.1 the id of an item was a short, and -1 none. Until 1.12.2 a number of its kind or of its damage followed. */
    static Type<Item> item(final ProtocolVersion of) {
        return isBefore1_13(of) ? Types.ITEM1_8 : of.olderThan(ProtocolVersion.v1_13_2) ? Types.ITEM1_13 : Types.ITEM1_13_2;
    }

    private Item item() {
        if (random.nextInt(5) == 0) return null;
        final var tag = random.nextBoolean() ? null : SNBT.deserializeCompoundTag("{display:{Name:'{\"text\":\"a\"}',Lore:[" + (isBefore(server) ? "\"\u00a7cred\",\"b\"" : "'{\"text\":\"c\",\"color\":\"red\"}','\"d\"','{'") + "]}}");
        return new DataItem(random.nextInt(880), (byte) 2, tag);
    }

    private void write(final ByteBuf packet, final Item item) {
        item(server).write(packet, item);
    }

    private void menu() {
        if (isBefore(server)) {
            final var packet = toClient("OPEN_SCREEN");
            packet.writeByte(1);
            final String kind = any(MENUS);
            Types.STRING.write(packet, kind);
            Types.COMPONENT.write(packet, JsonParser.parseString(any(TITLES)));
            packet.writeByte(any(List.of(0, 9, 27, 54, 63)));
            if (kind.equals("EntityHorse")) packet.writeInt(OTHER);
            return;
        }
        if (random.nextInt(8) == 0) {
            final var packet = toClient("HORSE_SCREEN_OPEN");
            packet.writeByte(1);
            number(packet, 17);
            packet.writeInt(OTHER);
            return;
        }
        final var packet = toClient("OPEN_SCREEN");
        number(packet, 1, random.nextInt(-1, 24));
        Types.COMPONENT.write(packet, JsonParser.parseString(any(TITLES)));
    }

    private void trades() {
        final ByteBuf packet;
        if (isBefore(server)) {
            packet = toClient("CUSTOM_PAYLOAD");
            Types.STRING.write(packet, "minecraft:trader_list");
            packet.writeInt(3);
        } else {
            packet = toClient("MERCHANT_OFFERS");
            number(packet, 3);
        }
        final int count = random.nextInt(4);
        packet.writeByte(count);
        for (int i = 0; i < count; i++) {
            write(packet, item());
            write(packet, item());
            final boolean hasSecond = random.nextBoolean();
            packet.writeBoolean(hasSecond);
            if (hasSecond) write(packet, item());
            packet.writeBoolean(random.nextBoolean()).writeInt(1).writeInt(2);
            if (!isBefore(server)) packet.writeInt(3).writeInt(4).writeFloat(5);
        }
        if (!isBefore(server)) {
            number(packet, 1, 2);
            packet.writeBoolean(true);
            if (server.newerThanOrEqualTo(ProtocolVersion.v1_14_3)) packet.writeBoolean(true);
        }
        if (client.olderThan(ProtocolVersion.v1_20_2) && !isBefore1_13(client) && random.nextBoolean()) number(toServer("SELECT_TRADE"), 1);
    }

    private void ingredients(final ByteBuf packet, final int count) {
        for (int i = 0; i < count; i++) {
            final int items = random.nextInt(3);
            number(packet, items);
            for (int j = 0; j < items; j++) write(packet, item());
        }
    }

    private void recipes() {
        final var packet = toClient("UPDATE_RECIPES");
        final int count = random.nextInt(1, 5);
        number(packet, count);
        for (int i = 0; i < count; i++) {
            final String kind = RECIPES.get(random.nextInt(isBefore(server) ? 6 : 10));
            if (isBefore(server)) {
                Types.STRING.write(packet, "a:" + i);
                Types.STRING.write(packet, kind);
            } else {
                Types.STRING.write(packet, "minecraft:" + kind);
                Types.STRING.write(packet, "a:" + i);
            }
            if (kind.startsWith("crafting_special")) continue;
            if (kind.equals("crafting_shaped")) number(packet, 2, 1);
            Types.STRING.write(packet, "group");
            if (kind.equals("crafting_shapeless")) number(packet, 2);
            ingredients(packet, kind.startsWith("crafting") ? 2 : 1);
            write(packet, item());
            if (kind.equals("crafting_shaped") || kind.equals("crafting_shapeless") || kind.equals("stonecutting")) continue;
            packet.writeFloat(1);
            number(packet, 200);
        }
    }

    private void spawn(final int id, final int type) {
        final boolean isThing = isBefore(server) && isObject(server, type) || !isBefore(server) && (type == EntityTypes1_14.FIREWORK_ROCKET.getId() || type == EntityTypes1_14.ARROW.getId() || type == EntityTypes1_14.CHEST_MINECART.getId() || type == EntityTypes1_14.TNT_MINECART.getId() || type == EntityTypes1_14.EXPERIENCE_ORB.getId());
        final var packet = toClient(isThing ? "ADD_ENTITY" : "ADD_MOB");
        number(packet, id);
        Types.UUID.write(packet, new UUID(1, id));
        if (isThing && isBefore(server)) {
            object(server, random, packet, type);
            return;
        }
        number(packet, type);
        packet.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(4).writeByte(5);
        if (isThing) packet.writeInt(random.nextInt(3));
        else packet.writeByte(6);
        packet.writeShort(1).writeShort(2).writeShort(3);
        if (isThing) return;
        if (random.nextInt(4) == 0) value(packet, EntityData.any(this));
        packet.writeByte(255);
    }

    /** Where something is in the data of an entity, of what type it is there, and up to which number it goes */
    private record EntityData(int type, int index, int kind, int below) {
        private static final List<EntityData> OLD = List.of(of(EntityTypes1_13.EntityType.HORSE, 16, 1, 5), of(EntityTypes1_13.EntityType.VILLAGER, 13, 1, 8), of(EntityTypes1_13.EntityType.ZOMBIE_VILLAGER, 17, 1, 8), of(EntityTypes1_13.EntityType.ZOMBIE_VILLAGER, 16, 1, 8), of(EntityTypes1_13.EntityType.ZOMBIE, 14, 7, 2), of(EntityTypes1_13.EntityType.ZOMBIE, 15, 7, 2), of(EntityTypes1_13.EntityType.ZOMBIE, 11, 0, 8),
            of(EntityTypes1_13.EntityType.SKELETON, 12, 7, 2), of(EntityTypes1_13.EntityType.SKELETON, 11, 0, 8), of(EntityTypes1_13.EntityType.VINDICATOR, 12, 0, 3), of(EntityTypes1_13.EntityType.EVOKER, 13, 0, 3), of(EntityTypes1_13.EntityType.OCELOT, 15, 1, 4), of(EntityTypes1_13.EntityType.OCELOT, 13, 0, 4), of(EntityTypes1_13.EntityType.FIREWORK_ROCKET, 7, 1, 3), of(EntityTypes1_13.EntityType.CHEST_MINECART, 9, 1, 9000), of(EntityTypes1_13.EntityType.PIG, 7, 2, 0));
        private static final List<EntityData> NEW = List.of(of(EntityTypes1_14.CAT, 15, 1, 12), of(EntityTypes1_14.CAT, 17, 1, 12), of(EntityTypes1_14.CAT, 18, 1, 12), of(EntityTypes1_14.CAT, 19, 7, 2), of(EntityTypes1_14.CAT, 20, 7, 2), of(EntityTypes1_14.OCELOT, 13, 0, 4), of(EntityTypes1_14.OCELOT, 15, 7, 2), of(EntityTypes1_14.VILLAGER, 15, 16, 16), of(EntityTypes1_14.VILLAGER, 16, 16, 16), of(EntityTypes1_14.ZOMBIE_VILLAGER, 18, 16, 16),
            of(EntityTypes1_14.ZOMBIE, 13, 0, 8), of(EntityTypes1_14.SKELETON, 13, 0, 8), of(EntityTypes1_14.PIG, 12, 10, 2), of(EntityTypes1_14.PIG, 6, 18, 7), of(EntityTypes1_14.FIREWORK_ROCKET, 8, 17, 3), of(EntityTypes1_14.PILLAGER, 15, 7, 2), of(EntityTypes1_14.PANDA, 17, 1, 3), of(EntityTypes1_14.PANDA, 18, 0, 8), of(EntityTypes1_14.PANDA, 19, 0, 8), of(EntityTypes1_14.FOX, 17, 1, 8), of(EntityTypes1_14.CHEST_MINECART, 10, 1, 9000), of(EntityTypes1_14.TNT_MINECART, 13, 1, 9000), of(EntityTypes1_14.ARROW, 9, 0, 9), of(EntityTypes1_14.EXPERIENCE_ORB, 1, 1, 3));

        private static EntityData of(final EntityType type, final int index, final int kind, final int below) {
            return new EntityData(type.getId(), index, kind, below);
        }

        static EntityData any(final Around1_14 around) {
            return around.any(isBefore(around.server) ? OLD : NEW);
        }
    }

    private void value(final ByteBuf packet, final EntityData of) {
        packet.writeByte(of.index);
        number(packet, of.kind);
        switch (of.kind) {
            case 0, 7 -> packet.writeByte(random.nextInt(of.below));
            case 1, 17, 18 -> number(packet, random.nextInt(of.below));
            case 2 -> packet.writeFloat(any(List.of(Float.NaN, 1F, 0F)));
            case 10 -> {
                final boolean isThere = random.nextInt(4) != 0;
                packet.writeBoolean(isThere);
                if (isThere) position(server, packet, 1, 2, 3);
            }
            default -> number(packet, random.nextInt(7), random.nextInt(of.below), 1);
        }
    }

    private void data() {
        final var first = EntityData.any(this);
        spawn(OTHER, first.type);
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var packet = toClient("SET_ENTITY_DATA");
            number(packet, random.nextInt(8) == 0 ? player : OTHER);
            value(packet, first);
            final var same = (isBefore(server) ? EntityData.OLD : EntityData.NEW).stream().filter(it -> it.type == first.type).toList();
            if (random.nextBoolean()) value(packet, any(same));
            packet.writeByte(255);
        }
    }

    /** What another player does: how it stands follows from it since 1.14 */
    private void player() {
        final var spawn = toClient("ADD_PLAYER");
        number(spawn, ME);
        Types.UUID.write(spawn, new UUID(1, ME));
        spawn.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(4).writeByte(5).writeByte(255);
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            final int id = random.nextInt(5) == 0 ? player : ME;
            switch (random.nextInt(5)) {
                case 0 -> toClient("ENTITY_EVENT").writeInt(id).writeByte(random.nextInt(4) == 0 ? 2 : 3);
                case 1 -> {
                    if (!isBefore(server)) {
                        final var data = toClient("SET_ENTITY_DATA");
                        number(data, id);
                        value(data, new EntityData(0, 12, 10, 2));
                        data.writeByte(255);
                        break;
                    }
                    final var sleep = toClient("PLAYER_SLEEP");
                    number(sleep, id);
                    position(server, sleep, 1, 2, 3);
                }
                case 2 -> {
                    final var data = toClient("SET_ENTITY_DATA");
                    number(data, id);
                    data.writeByte(isBefore(server) ? 6 : 7).writeByte(0).writeByte(random.nextInt(8)).writeByte(255);
                }
                default -> {
                    final var data = toClient("SET_ENTITY_DATA");
                    number(data, id);
                    data.writeByte(0).writeByte(0).writeByte(any(List.of(0, 0, 2, 0x10, 0x80, 0x92))).writeByte(255);
                }
            }
            if (random.nextInt(4) == 0) toClient("ANIMATE").writeByte(id).writeByte(random.nextInt(4));
        }
    }

    private void commands() {
        final var packet = toClient("COMMANDS");
        number(packet, 2);
        packet.writeByte(0);
        number(packet, 1, 1);
        packet.writeByte(6);
        number(packet, 0);
        Types.STRING.write(packet, "a");
        Types.STRING.write(packet, any(List.of("minecraft:nbt", "minecraft:nbt_compound_tag", "minecraft:nbt_tag", "minecraft:time", "minecraft:block_pos")));
        number(packet, 0);
    }

    /** The client gives back an item with the lines that the step has kept, or with ones of its own */
    private void creative() {
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) return;
        final String kept = any(List.of("VV|Protocol1_13_2To1_14|Lore", "VB|Protocol1_14To1_13_2|Lore", "a"));
        final var packet = toServer("SET_CREATIVE_MODE_SLOT");
        packet.writeShort(1);
        item(client).write(packet, new DataItem(random.nextInt(700), (byte) 1, SNBT.deserializeCompoundTag("{display:{Lore:" + any(List.of("['{\"text\":\"c\",\"color\":\"red\"}','{']", "[\"\u00a7cred\"]", "[]", "1")) + ",\"" + kept + "\":" + any(List.of("[\"x\"]", "[]", "1b")) + "}}")));
    }

    /** Of a horse, which was data of it before */
    private void armor() {
        spawn(OTHER, isBefore(server) ? EntityTypes1_13.EntityType.HORSE.getId() : EntityTypes1_14.HORSE.getId());
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var packet = toClient("SET_EQUIPPED_ITEM");
            number(packet, OTHER, random.nextInt(6));
            write(packet, random.nextInt(3) == 0 ? item() : new DataItem(random.nextInt(720, 850), (byte) 1, null));
        }
    }

    private void book() {
        if (isBefore(server)) {
            final var packet = toClient("CUSTOM_PAYLOAD");
            Types.STRING.write(packet, "minecraft:book_open");
            number(packet, random.nextInt(2));
        } else {
            number(toClient("OPEN_BOOK"), random.nextInt(2));
        }
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_16_2) || isBefore1_13(client)) return;
        final var update = toServer("RECIPE_BOOK_UPDATE");
        final int kind = random.nextInt(3);
        number(update, kind);
        if (kind == 0) Types.STRING.write(update, "minecraft:stone");
        else if (kind == 1) for (int i = 0; i < (isBefore(client) ? 4 : 8); i++) update.writeBoolean(random.nextBoolean());
    }

    private void event() {
        final var packet = toClient("LEVEL_EVENT");
        packet.writeInt(random.nextInt(3) == 0 ? 1010 : 2001);
        position(server, packet, 1, 2, 3);
        packet.writeInt(random.nextInt(isBefore(server) ? 8500 : 11000)).writeBoolean(random.nextBoolean());
    }

    static boolean isBefore(final ProtocolVersion version) {
        return version.olderThan(ProtocolVersion.v1_14);
    }

    static void position(final ProtocolVersion of, final ByteBuf packet, final int x, final int y, final int z) {
        (isBefore(of) ? Types.BLOCK_POSITION1_8 : Types.BLOCK_POSITION1_14).write(packet, new BlockPosition(x, y, z));
    }

    static boolean isBefore1_13(final ProtocolVersion version) {
        return version.olderThan(ProtocolVersion.v1_13);
    }

    static List<Integer> entityTypes(final ProtocolVersion of) {
        return Stream.<EntityType>of(entities(of)).filter(it -> !it.isAbstractType() && it.getId() >= 0).map(EntityType::getId).sorted().toList();
    }

    private static EntityType[] entities(final ProtocolVersion of) {
        if (of.olderThan(ProtocolVersion.v1_10)) return EntityTypes1_9.EntityType.values();
        if (of.olderThan(ProtocolVersion.v1_11)) return EntityTypes1_10.EntityType.values();
        if (of.olderThan(ProtocolVersion.v1_12)) return EntityTypes1_11.EntityType.values();
        return isBefore1_13(of) ? EntityTypes1_12.EntityType.values() : EntityTypes1_13.EntityType.values();
    }

    private static ObjectType[] objects(final ProtocolVersion of) {
        if (of.olderThan(ProtocolVersion.v1_10)) return EntityTypes1_9.ObjectType.values();
        if (of.olderThan(ProtocolVersion.v1_11)) return EntityTypes1_10.ObjectType.values();
        if (of.olderThan(ProtocolVersion.v1_12)) return EntityTypes1_11.ObjectType.values();
        return isBefore1_13(of) ? EntityTypes1_12.ObjectType.values() : EntityTypes1_13.ObjectType.values();
    }

    private static ObjectType object(final ProtocolVersion of, final int type) {
        for (final ObjectType it : objects(of)) if (it.getType().getId() == type) return it;
        return null;
    }

    /** Things had numbers of their own, and data that said which of them it is */
    static boolean isObject(final ProtocolVersion of, final int type) {
        return object(of, type) != null;
    }

    /** All of a thing after its unique id */
    static void object(final ProtocolVersion of, final RandomGenerator random, final ByteBuf packet, final int type) {
        final var object = object(of, type);
        packet.writeByte(object.getId());
        packet.writeDouble(random.nextInt(9)).writeDouble(2).writeDouble(3).writeByte(random.nextInt(256)).writeByte(random.nextInt(256));
        packet.writeInt(object.getId() == 10 ? object.getData() : random.nextInt(random.nextBoolean() ? 8 : 9000)).writeShort(random.nextInt(5)).writeShort(2).writeShort(3);
    }
}
