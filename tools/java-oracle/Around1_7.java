import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.viarewind.api.type.RewindTypes;
import com.viaversion.viarewind.protocol.v1_8to1_7_6_10.data.EntityDataIndex1_7_6_10;
import com.viaversion.viaversion.api.minecraft.BlockChangeRecord1_8;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.EulerAngle;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_8;
import com.viaversion.viaversion.api.minecraft.entitydata.EntityData;
import com.viaversion.viaversion.api.minecraft.entitydata.types.EntityDataTypes1_8;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/**
 * What a server of 1.8 tells a client of 1.7, and what that says: stands as holograms, spectators, teams and what is in the sidebar, the
 * border of the world, and texts of more than one line. Some of it only shows when packets fit together.
 */
final class Around1_7 {
    private static final List<String> TEXTS = List.of("\"\"", "\"a\"", "{\"text\":\"a\"}", "null", "{\"text\":\"\",\"extra\":[\"b\",{\"text\":\"c\",\"bold\":true}]}", "[\"a\",{\"text\":\"b\",\"color\":\"red\"}]",
        "{\"text\":\"a much longer text than there is place for in this one\",\"color\":\"gold\"}", "\"\u00a7a\u00a7cab\u00a7r\u00a7fc\u00a7fd and more than sixteen\"",
        "{\"translate\":\"gameMode.changed\",\"with\":[\"a\"],\"color\":\"red\"}", "{\"translate\":\"a\",\"with\":[\"b\"]}", "{\"text\":\"\u00a7l\u00a7oabcdefghijklmnopq\",\"color\":\"white\"}");
    private static final List<String> LINES = List.of("\"a\\nb\"", "\"\\n\"", "\"a\\n\\nb\\n\"", "{\"text\":\"a\\nb\",\"color\":\"red\",\"clickEvent\":{\"action\":\"run_command\",\"value\":\"/a\"}}",
        "{\"text\":\"a\",\"bold\":true,\"extra\":[\"b\\nc\",{\"text\":\"d\",\"color\":\"blue\",\"extra\":[\"e\\n\"]},\"f\"]}", "[\"a\\n\",{\"text\":\"b\",\"color\":\"red\"},\"c\\nd\"]",
        "[{\"text\":\"a\",\"color\":\"red\"},\"b\\nc\",{\"text\":\"d\",\"italic\":true}]", "[[\"a\",{\"text\":\"b\"}],\"\\nc\"]", "{\"translate\":\"a\\n\",\"with\":[\"b\\n\"],\"extra\":[\"c\\nd\"]}",
        "{\"translate\":\"a\",\"with\":[\"b\\n\"]}", "{\"text\":\"a\\n\",\"extra\":[]}", "{\"text\":\"a\\nb\",\"extra\":\"c\"}", "{\"text\":1,\"extra\":[2,\"\\n\",true]}", "{\"text\":null,\"extra\":[\"a\\nb\",null]}",
        "{\"bold\":true,\"extra\":[\"a\\nb\"]}", "{\"text\":\"a\",\"font\":\"b\",\"extra\":[{\"score\":{\"name\":\"a\"},\"insertion\":\"x\"},\"\\n\"]}", "{\"text\":[\"a\\nb\"]}", "{\"text\":{\"text\":\"a\\nb\"},\"color\":\"red\"}",
        "{\"text\":\"a\\nb\",\"hoverEvent\":{\"action\":\"show_text\",\"value\":\"c\\nd\"},\"underlined\":true,\"strikethrough\":false,\"obfuscated\":true}");
    private static final List<String> SHOWN = List.of("{id:1s,Count:1b}", "{id:\"minecraft:stone\",Count:1b,tag:{display:{Name:\"a\"}}}", "{id:\"minecraft:barrier\"}", "{id:\"a\"}", "{}", "{id:425s,tag:{a:1}}", "{id:\"banner\",Damage:3s}",
        "{id:\"minecraft:written_book\",tag:{pages:[\"\"a\"\",\"{\"text\":\"b\"}\"]}}", "{id:409,tag:{ench:[{id:8s,lvl:1s}]}}", "{id:\"minecraft:prismarine\",tag:{SkullOwner:{Id:\"1\"}}}", "a", "{id:397,Damage:3s,tag:{SkullOwner:{Name:\"a\"}}}", "{id:1.5d}");
    private static final List<String> WINDOWS = List.of("minecraft:container", "minecraft:chest", "minecraft:crafting_table", "minecraft:furnace", "minecraft:furnace", "minecraft:dispenser", "minecraft:enchanting_table",
        "minecraft:enchanting_table", "minecraft:brewing_stand", "minecraft:villager", "minecraft:beacon", "minecraft:anvil", "minecraft:anvil", "minecraft:hopper", "minecraft:dropper", "EntityHorse", "a");
    private static final List<String> TAGS = List.of("{display:{Name:'a'}}", "{display:{color:1,Lore:['a','b']}}", "{ench:[{id:9s,lvl:1s}]}", "{ench:[{id:8s,lvl:3s}]}", "{ench:[{id:8s,lvl:3s}],display:{Lore:['a']}}", "{StoredEnchantments:[{id:8s,lvl:2s},{id:62s,lvl:1s}]}",
        "{pages:['a','\"b\"','{\"text\":\"c\"}','','null','[\"d\"]']}", "{pages:[]}", "{author:'a',title:'b'}", "{SkullOwner:{Id:'00000000-0000-0001-0000-000000000002',Name:'a'}}", "{SkullOwner:'a'}", "{Unbreakable:1b}", "{HideFlags:3}",
        "{pages:['{a']}", "{CanDestroy:['stone']}", "{BlockEntityTag:{Base:1,Patterns:[{Pattern:'a',Color:2}]}}", "{'VR|Protocol1_8To1_7_6_10|display':{Name:'c'},display:{Name:'d'}}", "{'VR|Protocol1_8To1_7_6_10|id':425s,'VR|Protocol1_8To1_7_6_10|noDisplay':1b}");
    private static final List<Integer> NEW_ITEMS = List.of(166, 165, 168, 169, 179, 180, 181, 183, 409, 410, 416, 425, 427, 431, 387, 386, 397, 26, 52, 43);
    private static final List<String> SCORES = List.of("a", "b", "somebody with a name that is far too long", "somebody with a name that is far too long indeed", "\u00a7asomebody with a name", "0123456789abcdefg");
    private static final List<String> OBJECTIVES = List.of("a", "b", "c", "a", "an objective with a long name");
    private static final List<String> TEAMS = List.of("a", "b", "a", "a team");
    private static final List<Integer> STANDS = List.of(300, 301), SOMEBODY = List.of(1, 2, 3);
    private static final int THING = 310;
    private static final byte MARKER = 0x10, SMALL = 0x01, INVISIBLE = 0x20;

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final int player;
    private final UUID own;
    /** As who the player has logged in */
    private final String name;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_7(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final int player, final UUID own, final String name) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.player = player;
        this.own = own == null ? new UUID(1, 1) : own;
        this.name = name == null ? "nobody" : name;
    }

    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.olderThan(ProtocolVersion.v1_8) && server.equals(ProtocolVersion.v1_8);
    }

    /** One without a direction is a number of ticks */
    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(21)) {
            case 0, 1, 2 -> stands();
            case 3, 4 -> players();
            case 5 -> spectates();
            case 6, 7 -> teams();
            case 8 -> objectives();
            case 9 -> border();
            case 10, 11 -> windows();
            case 12 -> texts();
            case 13 -> payloads();
            case 14 -> asks();
            case 15 -> blocks();
            case 16 -> entities();
            case 17 -> aims();
            case 18 -> framed();
            case 19 -> heads();
            default -> rest();
        }
        return List.copyOf(all);
    }

    /** What the servers of 1.7.6 say, which clients of 1.7.2 read in another way */
    List<Around1_19_3.Said> packetsOf1_7() {
        all.clear();
        for (int i = random.nextInt(2, 9); i > 0; i--) {
            if (random.nextInt(3) == 0) {
                final var packet = toClient("ADD_PLAYER");
                number(packet, 402);
                Types.STRING.write(packet, any(List.of("00000000-0000-0001-0000-000000000002", "00000000000000010000000000000002", "")));
                Types.STRING.write(packet, "a");
                final int properties = random.nextInt(3);
                number(packet, properties);
                for (int j = 0; j < properties * 3; j++) Types.STRING.write(packet, "b");
                place(packet).writeByte(1).writeByte(2).writeShort(0);
                RewindTypes.ENTITY_DATA_LIST1_7.write(packet, List.of());
                continue;
            }
            if (random.nextInt(3) == 0) {
                final var tag = any(List.of("{SkullOwner:{Id:'00000000-0000-0001-0000-000000000002',Name:'a'}}", "{SkullOwner:{Id:'a'}}", "{SkullOwner:'a'}", "{a:1,SkullOwner:{Name:'b'},b:2}",
                    "{'VV|Protocol1_7_6_10To1_7_2_5|SkullOwner':{Name:'a'},SkullOwner:'a'}"));
                final var head = new DataItem(random.nextInt(6) == 0 ? 1 : 397, (byte) 1, (short) 3, random.nextInt(8) == 0 ? null : SNBT.deserializeCompoundTag(tag));
                switch (random.nextInt(4)) {
                    case 0 -> RewindTypes.COMPRESSED_NBT_ITEM.write(toClient("CONTAINER_SET_SLOT").writeByte(0).writeShort(1), head);
                    case 1 -> RewindTypes.COMPRESSED_NBT_ITEM_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(0), new Item[]{null, head, head.copy()});
                    case 2 -> RewindTypes.COMPRESSED_NBT_ITEM.write(toServer("CONTAINER_CLICK").writeByte(0).writeShort(1).writeByte(0).writeShort(1).writeByte(0), head);
                    default -> RewindTypes.COMPRESSED_NBT_ITEM.write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(1), head);
                }
                continue;
            }
            final var packet = toClient("SET_PLAYER_TEAM");
            Types.STRING.write(packet, "a");
            final int mode = random.nextInt(5);
            packet.writeByte(mode);
            if (mode == 0 || mode == 2) {
                for (int j = 0; j < 3; j++) Types.STRING.write(packet, "b");
                packet.writeByte(1);
            }
            if (mode == 1 || mode == 2) continue;
            final int members = random.nextInt(6);
            packet.writeShort(members);
            for (int j = 0; j < members; j++) Types.STRING.write(packet, any(List.of("a", "a", "a name of more than 16", "a name of more th", "a name of more t")));
        }
        return List.copyOf(all);
    }

    // Stands, which are a wither skull with a horse on it in 1.7, or a zombie

    private void stands() {
        for (int i = random.nextInt(2, 10); i > 0; i--) {
            final int id = any(STANDS);
            switch (random.nextInt(17)) {
                case 0, 1 -> {
                    final var packet = toClient("ADD_ENTITY");
                    number(packet, id);
                    place(packet.writeByte(78)).writeByte(random.nextInt()).writeByte(random.nextInt()).writeInt(0);
                }
                case 2 -> {
                    final var packet = toClient("ADD_MOB");
                    number(packet, id);
                    place(packet.writeByte(30)).writeByte(1).writeByte(2).writeByte(3).writeShort(1).writeShort(2).writeShort(3);
                    Types.ENTITY_DATA_LIST1_8.write(packet, ofStand());
                }
                case 3, 4, 5, 6 -> {
                    final var packet = toClient("SET_ENTITY_DATA");
                    number(packet, id);
                    Types.ENTITY_DATA_LIST1_8.write(packet, ofStand());
                }
                case 7 -> {
                    final var packet = toClient("TELEPORT_ENTITY");
                    number(packet, id);
                    place(packet).writeByte(random.nextInt()).writeByte(random.nextInt()).writeBoolean(random.nextBoolean());
                }
                case 8 -> move(id);
                case 9 -> {
                    final var packet = toClient("ROTATE_HEAD");
                    number(packet, id);
                    packet.writeByte(random.nextInt());
                }
                case 10, 11 -> toClient("SET_ENTITY_LINK").writeInt(any(List.of(id, player, THING))).writeInt(any(List.of(-1, id, THING, player, 301))).writeByte(random.nextInt(4) == 0 ? 1 : 0);
                case 12 -> wear(id);
                case 13 -> remove(id);
                case 14 -> {
                    stand();
                    // The ids of what the client sees instead of a stand
                    for (int j = random.nextInt(1, 5); j > 0; j--) interact(random.nextInt(6) == 0 ? id : Integer.MAX_VALUE - 16000 - id);
                }
                case 15 -> interact(id);
                default -> {
                    final var packet = toClient("SET_ENTITY_MOTION");
                    number(packet, id);
                    packet.writeShort(1).writeShort(2).writeShort(3);
                }
            }
        }
    }

    /** The client says where it hits the stand, which 1.7 doesn't know */
    private void aims() {
        final int id = any(STANDS), distance = random.nextInt(1, 6);
        final boolean isAlongX = random.nextBoolean(), isBack = random.nextBoolean();
        final int x = isAlongX ? isBack ? -distance : distance : 0, z = isAlongX ? 0 : isBack ? -distance : distance;
        final var packet = toClient("ADD_ENTITY");
        number(packet, id);
        packet.writeByte(78).writeInt(x * 32).writeInt(64 * 32).writeInt(z * 32).writeByte(0).writeByte(0).writeInt(0);
        final var data = toClient("SET_ENTITY_DATA");
        number(data, id);
        Types.ENTITY_DATA_LIST1_8.write(data, ofStand());
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            final float yaw = (isAlongX ? isBack ? 90 : -90 : isBack ? 180 : 0) + random.nextInt(-5, 6);
            final double y = any(List.of(64D, 64.5, 63D));
            final float pitch = any(List.of(0, 10, 20, -10, 80));
            toServer("MOVE_PLAYER_POS_ROT").writeDouble(0).writeDouble(y).writeDouble(y + 1.62).writeDouble(0).writeFloat(yaw).writeFloat(pitch).writeBoolean(true);
            interact(random.nextBoolean() ? id : Integer.MAX_VALUE - 16000 - id);
        }
    }

    /** Frames of items, on each side of a block, and carts */
    private void framed() {
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var packet = toClient("ADD_ENTITY");
            number(packet, THING);
            final boolean isFrame = random.nextInt(4) > 0;
            place(packet.writeByte(isFrame ? 71 : 10)).writeByte(0).writeByte(any(List.of(-128, -64, 0, 64, 1))).writeInt(1);
            packet.writeShort(1).writeShort(2).writeShort(3);
            final var moved = toClient("TELEPORT_ENTITY");
            number(moved, THING);
            place(moved).writeByte(3).writeByte(any(List.of(-128, 4))).writeBoolean(true);
        }
        // A map lies in its frame in another way than all else
        final var frame = toClient("ADD_ENTITY");
        number(frame, THING);
        place(frame.writeByte(71)).writeByte(0).writeByte(64).writeInt(1);
        frame.writeShort(1).writeShort(2).writeShort(3);
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            final var said = new ArrayList<EntityData>();
            if (random.nextInt(3) > 0) said.add(new EntityData(8, EntityDataTypes1_8.ITEM, new DataItem(any(List.of(358, 358, 1)), (byte) 1, null)));
            if (random.nextInt(3) > 0) said.add(new EntityData(9, EntityDataTypes1_8.BYTE, (byte) random.nextInt(8)));
            final var data = toClient("SET_ENTITY_DATA");
            number(data, THING);
            Types.ENTITY_DATA_LIST1_8.write(data, said);
        }
        // Mobs that 1.7 doesn't know
        final var packet = toClient("ADD_MOB");
        number(packet, THING);
        final var type = any(List.of(EntityTypes1_8.EntityType.ENDERMITE, EntityTypes1_8.EntityType.GUARDIAN, EntityTypes1_8.EntityType.RABBIT));
        place(packet.writeByte(type.getId())).writeByte(1).writeByte(2).writeByte(3).writeShort(1).writeShort(2).writeShort(3);
        Types.ENTITY_DATA_LIST1_8.write(packet, data(type));
        more(THING, type);
    }

    private List<EntityData> ofStand() {
        final var some = new ArrayList<EntityData>();
        if (random.nextBoolean()) some.add(new EntityData(0, EntityDataTypes1_8.BYTE, any(List.of(INVISIBLE, INVISIBLE, (byte) 0, (byte) 0x23))));
        if (random.nextBoolean()) some.add(new EntityData(2, EntityDataTypes1_8.STRING, any(List.of("a", "\u00a7cb", "", "c"))));
        if (random.nextBoolean()) some.add(new EntityData(3, EntityDataTypes1_8.BYTE, (byte) random.nextInt(2)));
        if (random.nextBoolean()) some.add(new EntityData(10, EntityDataTypes1_8.BYTE, any(List.of(MARKER, SMALL, (byte) 0, (byte) 2, (byte) (MARKER | 2), (byte) (MARKER | SMALL)))));
        if (random.nextInt(8) == 0) some.add(new EntityData(11, EntityDataTypes1_8.ROTATIONS, new EulerAngle(1, 2, 3)));
        return some;
    }

    private void move(final int id) {
        final boolean isMoved = random.nextInt(3) > 0, isTurned = random.nextInt(3) > 0;
        final var packet = toClient(isMoved ? isTurned ? "MOVE_ENTITY_POS_ROT" : "MOVE_ENTITY_POS" : isTurned ? "MOVE_ENTITY_ROT" : "MOVE_ENTITY");
        number(packet, id);
        if (isMoved) packet.writeByte(random.nextInt()).writeByte(random.nextInt()).writeByte(random.nextInt());
        if (isTurned) packet.writeByte(random.nextInt()).writeByte(random.nextInt());
        if (isMoved || isTurned) packet.writeBoolean(random.nextBoolean());
    }

    private void interact(final int id) {
        toServer("INTERACT").writeInt(id).writeByte(random.nextInt(2));
    }

    private void remove(final int... ids) {
        Types.VAR_INT_ARRAY_PRIMITIVE.write(toClient("REMOVE_ENTITIES"), ids);
    }

    // Players

    private UUID somebody(final int number) {
        return number == 1 ? own : new UUID(1, number);
    }

    private static int idOf(final int number) {
        return 400 + number;
    }

    private void players() {
        for (int i = random.nextInt(2, 10); i > 0; i--) {
            final int one = any(SOMEBODY);
            switch (random.nextInt(14)) {
                case 0, 1, 2, 3, 4 -> list(any(List.of(0, 0, 1, 2, 3, 4)));
                case 5, 6, 7 -> {
                    final var packet = toClient("ADD_PLAYER");
                    number(packet, idOf(one));
                    Types.UUID.write(packet, somebody(one));
                    place(packet).writeByte(1).writeByte(2).writeShort(random.nextInt(4));
                    Types.ENTITY_DATA_LIST1_8.write(packet, data(EntityTypes1_8.EntityType.PLAYER));
                }
                case 8, 9 -> wear(random.nextInt(4) == 0 ? player : idOf(one));
                case 10 -> remove(random.nextInt(8) == 0 ? new int[300] : new int[]{idOf(one), idOf(2)});
                case 11 -> more(idOf(one), EntityTypes1_8.EntityType.PLAYER);
                case 12 -> move(idOf(one));
                default -> toClient("GAME_EVENT").writeByte(any(List.of(3, 3, 3, 4, 7))).writeFloat(any(List.of(0F, 1F, 2F, 3F, 3F, 3.5F)));
            }
        }
    }

    private void list(final int action) {
        final var packet = toClient("PLAYER_INFO");
        final int count = random.nextInt(4);
        number(packet, action, count);
        for (int i = 0; i < count; i++) {
            final int one = any(SOMEBODY);
            Types.UUID.write(packet, somebody(one));
            switch (action) {
                case 0 -> {
                    Types.STRING.write(packet, one == 1 ? name : any(List.of("Two", "two", "three", "a name as long as this")));
                    final int properties = random.nextInt(3);
                    number(packet, properties);
                    for (int j = 0; j < properties; j++) {
                        Types.STRING.write(packet, any(List.of("textures", "textures", "a")));
                        Types.STRING.write(packet, "value");
                        final boolean isSigned = random.nextBoolean();
                        packet.writeBoolean(isSigned);
                        if (isSigned) Types.STRING.write(packet, "signature");
                    }
                    number(packet, any(List.of(0, 1, 3, 3)), any(List.of(0, 20, 70000)));
                    shown(packet);
                }
                case 1 -> number(packet, any(List.of(0, 1, 3, 3)));
                case 2 -> number(packet, any(List.of(0, 20, 70000)));
                case 3 -> shown(packet);
                default -> {
                }
            }
        }
    }

    private void shown(final ByteBuf packet) {
        final boolean isThere = random.nextBoolean();
        packet.writeBoolean(isThere);
        if (isThere) text(packet);
    }

    private void spectates() {
        toClient("GAME_EVENT").writeByte(3).writeFloat(any(List.of(3F, 3F, 0F)));
        for (int i = random.nextInt(2, 9); i > 0; i--) {
            switch (random.nextInt(11)) {
                case 9, 10 -> toClient("SET_ENTITY_LINK").writeInt(any(List.of(300, player, 9))).writeInt(any(List.of(-1, 402, 402, 300))).writeByte(0);
                case 0, 1 -> number(toClient("SET_CAMERA"), any(List.of(player, 402, 300, 9)));
                case 2 -> stand();
                case 3 -> toServer("PLAYER_COMMAND").writeInt(player).writeByte(random.nextInt(1, 6)).writeInt(0);
                case 4 -> toServer("PLAYER_INPUT").writeFloat(1).writeFloat(-1).writeBoolean(random.nextBoolean()).writeBoolean(random.nextBoolean());
                case 5 -> Types.STRING.write(toServer("CHAT"), any(List.of("/stp two", "/STP Two", "/stp three", "/stp", "/stp ", "/stp  a", "/stp nobody", "a")));
                case 6 -> list(any(List.of(0, 1)));
                case 7 -> Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(0), items(random.nextInt(8) == 0 ? 7 : 45));
                default -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(0).writeShort(random.nextInt(10)), item());
            }
        }
    }

    /** What the player wears, which it gets again when it was a spectator. In Java the step for 1.7.2 has changed the same items by then. */
    private void heads() {
        final var known = toClient("PLAYER_INFO");
        number(known, 0, 1);
        Types.UUID.write(known, own);
        Types.STRING.write(known, name);
        number(known, 0, 0, 0);
        known.writeBoolean(false);
        int mode = 0;
        for (int i = random.nextInt(3, 12); i > 0; i--) {
            final var tag = SNBT.deserializeCompoundTag(any(List.of("{SkullOwner:{Id:'00000000-0000-0001-0000-000000000002',Name:'a'}}", "{SkullOwner:{Name:'b'},a:1}", "{SkullOwner:{Id:'a'}}", "{SkullOwner:'a'}")));
            final var head = new DataItem(random.nextInt(8) == 0 ? 1 : 397, (byte) 1, (short) 3, tag);
            switch (random.nextInt(7)) {
                case 0, 1 -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(0).writeShort(random.nextInt(4) == 0 ? 6 : 5), head);
                case 2 -> {
                    final var items = new Item[45];
                    items[random.nextInt(5, 9)] = head;
                    items[5] = head.copy();
                    Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(0), items);
                }
                case 3 -> {
                    final var worn = toClient("SET_EQUIPPED_ITEM");
                    number(worn, player);
                    Types.ITEM1_8.write(worn.writeShort(3), head);
                }
                case 4 -> toClient("GAME_EVENT").writeByte(3).writeFloat(mode = 3 - mode);
                default -> {
                    for (int j = random.nextInt(1, 3); j > 0; j--) {
                        final var changed = toClient("PLAYER_INFO");
                        number(changed, 1, 1);
                        Types.UUID.write(changed, own);
                        number(changed, mode = 3 - mode);
                    }
                }
            }
        }
    }

    // What is in the sidebar and above heads

    private void teams() {
        for (int i = random.nextInt(2, 10); i > 0; i--) {
            switch (random.nextInt(12)) {
                case 0, 1, 2, 3, 4, 5 -> team(any(List.of(0, 0, 1, 2, 3, 3, 4)));
                case 6 -> display();
                case 7 -> objective(random.nextInt(4));
                case 8 -> list(0);
                case 9 -> score();
                default -> {
                    final var packet = toClient("ADD_PLAYER");
                    number(packet, idOf(2));
                    Types.UUID.write(packet, somebody(2));
                    place(packet).writeByte(1).writeByte(2).writeShort(0);
                    Types.ENTITY_DATA_LIST1_8.write(packet, List.of());
                }
            }
        }
    }

    private void team(final int mode) {
        final var packet = toClient("SET_PLAYER_TEAM");
        Types.STRING.write(packet, any(TEAMS));
        packet.writeByte(mode);
        if (mode == 0 || mode == 2) {
            for (final String it : List.of("team", "\u00a7a", "\u00a7b suffix")) Types.STRING.write(packet, it);
            Types.STRING.write(packet.writeByte(random.nextInt(4)), any(List.of("always", "never", "Never", "hideForOtherTeams", "hideForOwnTeam")));
            packet.writeByte(random.nextInt(-1, 4));
        }
        if (mode == 0 || mode > 2) {
            final var members = new String[random.nextInt(4)];
            for (int i = 0; i < members.length; i++) members[i] = any(List.of(name, "two", "Two", "three", any(SCORES)));
            Types.STRING_ARRAY.write(packet, members);
        }
    }

    private void objective(final int mode) {
        final var packet = toClient("SET_OBJECTIVE");
        Types.STRING.write(packet, any(OBJECTIVES));
        packet.writeByte(mode);
        if (mode == 1 || mode == 3) return;
        Types.STRING.write(packet, any(List.of("a", "a title that is much longer than there is place for")));
        Types.STRING.write(packet, any(List.of("integer", "hearts")));
    }

    private void display() {
        Types.STRING.write(toClient("SET_DISPLAY_OBJECTIVE").writeByte(any(List.of(0, 1, 1, 2, 3, 4, 5, 6, 18, 19))), any(List.of("a", "b", "c", "")));
    }

    private void score() {
        final var packet = toClient("SET_SCORE");
        Types.STRING.write(packet, any(SCORES));
        final int mode = random.nextInt(3);
        Types.STRING.write(packet.writeByte(mode), any(OBJECTIVES));
        if (mode != 1) number(packet, random.nextInt(9));
    }

    private void objectives() {
        if (random.nextBoolean()) {
            // The player is in a team with a color, which has a place of its own
            final var packet = toClient("SET_PLAYER_TEAM");
            Types.STRING.write(packet, "own");
            packet.writeByte(0);
            for (int i = 0; i < 3; i++) Types.STRING.write(packet, "a");
            Types.STRING.write(packet.writeByte(0), "always");
            packet.writeByte(3);
            Types.STRING_ARRAY.write(packet, new String[]{name});
        }
        for (int i = random.nextInt(3, 14); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0, 1, 2 -> objective(any(List.of(0, 0, 0, 1, 2)));
                case 3, 4 -> display();
                case 5 -> team(any(List.of(0, 2, 3)));
                default -> score();
            }
        }
    }

    // The border, which is only there in the ticks

    private void border() {
        for (int i = random.nextInt(2, 9); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0, 1, 2 -> {
                    final var packet = toClient("SET_BORDER");
                    final int action = any(List.of(3, 3, 0, 1, 2, 4, 5));
                    number(packet, action);
                    if (action >= 2 && action < 4) packet.writeDouble(random.nextInt(-9, 9) + 0.25).writeDouble(random.nextInt(-9, 9));
                    if (action == 1 || action == 3) packet.writeDouble(any(List.of(5D, 40D, 21D))).writeDouble(any(List.of(10D, 30.5D, 0D)));
                    if (action == 1 || action == 3) Types.VAR_LONG.writePrimitive(packet, any(List.of(0L, 500L, 100000L, -500L)));
                    if (action == 0) packet.writeDouble(any(List.of(8D, 30D, 1000D)));
                    if (action >= 3) number(packet, 1);
                    if (action == 3) number(packet, 2, 3);
                }
                case 3, 4 -> stand();
                case 5 -> walk();
                default -> tick(any(List.of(1, 2, 20)));
            }
        }
        tick(1);
    }

    /** The server says where the player is */
    private void stand() {
        final var packet = toClient("PLAYER_POSITION");
        for (int i = 0; i < 3; i++) packet.writeDouble(random.nextInt(-20, 20) + 0.5);
        packet.writeFloat(random.nextInt(360)).writeFloat(random.nextInt(-90, 90)).writeByte(random.nextBoolean() ? 0 : random.nextInt(32));
    }

    private void walk() {
        final boolean isMoved = random.nextInt(3) > 0, isTurned = random.nextInt(3) > 0;
        final var packet = toServer(isMoved ? isTurned ? "MOVE_PLAYER_POS_ROT" : "MOVE_PLAYER_POS" : isTurned ? "MOVE_PLAYER_ROT" : "MOVE_PLAYER_STATUS_ONLY");
        if (isMoved) packet.writeDouble(random.nextInt(-20, 20)).writeDouble(4).writeDouble(5.62).writeDouble(random.nextInt(-20, 20));
        if (isTurned) packet.writeFloat(random.nextInt(360)).writeFloat(random.nextInt(-90, 90));
        packet.writeBoolean(random.nextBoolean());
    }

    // Windows

    private Item item() {
        if (random.nextInt(6) == 0) return null;
        final var tag = new com.viaversion.nbt.tag.CompoundTag();
        for (int i = random.nextInt(3); i > 0; i--) tag.putAll(SNBT.deserializeCompoundTag(any(TAGS)));
        final int id = random.nextInt(3) > 0 ? any(NEW_ITEMS) : random.nextInt(1, 432);
        return new DataItem(id, (byte) random.nextInt(1, 65), (short) random.nextInt(8), tag.isEmpty() ? null : tag);
    }

    private Item[] items(final int count) {
        final var items = new Item[count];
        for (int i = 0; i < items.length; i++) if (random.nextInt(i < 9 ? 2 : 9) == 0) items[i] = item();
        return items;
    }

    private void windows() {
        final int window = random.nextInt(1, 3);
        final var open = toClient("OPEN_SCREEN").writeByte(window);
        final String type = any(WINDOWS);
        Types.STRING.write(open, type);
        text(open);
        open.writeByte(any(List.of(0, 4, 5, 27)));
        if (type.equals("EntityHorse")) open.writeInt(THING);
        for (int i = random.nextInt(1, 9); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0 -> Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(window), items(random.nextInt(48)));
                case 1 -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(any(List.of(window, window, 0, -1))).writeShort(random.nextBoolean() ? random.nextInt(4) : random.nextInt(-1, 47)), item());
                case 2, 3, 4 -> toClient("CONTAINER_SET_DATA").writeByte(window).writeShort(random.nextInt(5)).writeShort(any(List.of(0, 1, 100, 200, 1600, 30000)));
                case 5 -> {
                    final var click = toServer("CONTAINER_CLICK").writeByte(any(List.of(window, 0))).writeShort(any(List.of(-999, 0, 1, 2, random.nextInt(47)))).writeByte(random.nextInt(3)).writeShort(1);
                    RewindTypes.COMPRESSED_NBT_ITEM.write(click.writeByte(random.nextInt(7)), item());
                }
                case 6 -> RewindTypes.COMPRESSED_NBT_ITEM.write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(random.nextInt(-1, 45)), item());
                case 7 -> toServer("CONTAINER_CLOSE").writeByte(any(List.of(window, 0)));
                default -> payload("MC|ItemName", any(List.of("a", "", "a name")).getBytes());
            }
        }
        if (random.nextBoolean()) toClient("CONTAINER_CLOSE").writeByte(window);
    }

    private void wear(final int id) {
        final var packet = toClient("SET_EQUIPPED_ITEM");
        number(packet, id);
        Types.ITEM1_8.write(packet.writeShort(random.nextInt(0, 6)), item());
    }

    // Texts

    private void texts() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0, 1, 2 -> {
                    final var packet = toClient("CHAT");
                    Types.STRING.write(packet, any(LINES));
                    packet.writeByte(any(List.of(0, 0, 1, 2)));
                }
                case 3, 4 -> {
                    final var packet = toClient("CHAT");
                    final String hover = "\"hoverEvent\":{\"action\":\"show_item\",\"value\":\"" + any(SHOWN).replace("\\", "\\\\").replace("\"", "\\\"") + "\"}";
                    Types.STRING.write(packet, any(List.of("{\"text\":\"a\"," + hover + "}", "{\"text\":\"a\",\"extra\":[{\"text\":\"b\"," + hover + "}]}", "{\"translate\":\"a\",\"with\":[{\"text\":\"b\"," + hover + "}]}", "[\"a\",{\"text\":\"b\\n\"," + hover + "}]")));
                    packet.writeByte(0);
                }
                case 5 -> {
                    final var packet = toClient("CHAT");
                    text(packet);
                    packet.writeByte(random.nextInt(3));
                }
                case 6 -> {
                    final var packet = toClient("UPDATE_SIGN");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    for (int j = 0; j < 4; j++) text(packet);
                }
                case 7 -> {
                    final var packet = toClient("SET_TITLES");
                    final int action = random.nextInt(5);
                    number(packet, action);
                    if (action < 2) text(packet);
                    if (action == 2) packet.writeInt(1).writeInt(2).writeInt(3);
                }
                default -> {
                    final var packet = toClient("TAB_LIST");
                    text(packet);
                    text(packet);
                }
            }
        }
    }

    private void payloads() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(10)) {
                case 0, 1 -> {
                    final var packet = toClient("CUSTOM_PAYLOAD");
                    Types.STRING.write(packet, "MC|TrList");
                    final int count = random.nextInt(4);
                    packet.writeInt(3).writeByte(count);
                    for (int j = 0; j < count; j++) {
                        Types.ITEM1_8.write(packet, item());
                        Types.ITEM1_8.write(packet, item());
                        final boolean hasSecond = random.nextBoolean();
                        packet.writeBoolean(hasSecond);
                        if (hasSecond) Types.ITEM1_8.write(packet, item());
                        packet.writeBoolean(random.nextBoolean()).writeInt(1).writeInt(2);
                    }
                }
                case 2 -> {
                    final var packet = toClient("CUSTOM_PAYLOAD");
                    Types.STRING.write(packet, any(List.of("MC|Brand", "a", "REGISTER")));
                    Types.STRING.write(packet, "vanilla");
                }
                case 3 -> {
                    final var packet = toClient("RESOURCE_PACK");
                    Types.STRING.write(packet, "http://a/b.zip");
                    Types.STRING.write(packet, "0123456789012345678901234567890123456789");
                }
                case 4 -> payload("MC|TrSel", new byte[]{0, 0, 0, 1});
                case 5 -> {
                    final var body = Unpooled.buffer();
                    final int kind = random.nextInt(3);
                    body.writeByte(kind);
                    for (int j = kind == 0 ? 3 : kind == 1 ? 1 : 0; j > 0; j--) body.writeInt(j);
                    Types.STRING.write(body, "/say a");
                    payload("MC|AdvCdm", bytes(body));
                }
                case 6 -> payload("MC|Beacon", new byte[]{0, 0, 0, 1, 0, 0, 0, 3});
                case 7, 8 -> {
                    final var body = Unpooled.buffer();
                    RewindTypes.COMPRESSED_NBT_ITEM.write(body, random.nextInt(8) == 0 ? item() : new DataItem(any(List.of(386, 387)), (byte) 1, SNBT.deserializeCompoundTag(any(List.of("{pages:['a','\"b\"']}", "{pages:['a \\\\n b'],title:'c',author:'d'}", "{pages:['a'],'VR|Protocol1_8To1_7_6_10|pages':['\"b\"']}", "{}")))));
                    payload(any(List.of("MC|BEdit", "MC|BSign")), bytes(body));
                }
                default -> payload(any(List.of("MC|Brand", "a", "REGISTER")), "vanilla".getBytes());
            }
        }
    }

    private void payload(final String channel, final byte[] body) {
        final var packet = toServer("CUSTOM_PAYLOAD");
        Types.STRING.write(packet, channel);
        packet.writeShort(body.length).writeBytes(body);
    }

    private static byte[] bytes(final ByteBuf body) {
        return io.netty.buffer.ByteBufUtil.getBytes(body);
    }

    // The client

    private void asks() {
        for (int i = random.nextInt(2, 9); i > 0; i--) {
            switch (random.nextInt(12)) {
                case 0 -> walk();
                case 1 -> {
                    final var packet = toServer("PLAYER_ACTION");
                    number(packet, random.nextInt(6));
                    packet.writeInt(1).writeByte(200).writeInt(-3).writeByte(any(List.of(0, 5, 255)));
                }
                case 2, 3 -> {
                    final boolean isAir = random.nextBoolean();
                    final var packet = toServer("USE_ITEM_ON").writeInt(isAir ? -1 : 3).writeByte(isAir ? 255 : 64).writeInt(-1).writeByte(isAir ? 255 : random.nextInt(6));
                    RewindTypes.COMPRESSED_NBT_ITEM.write(packet, item());
                    packet.writeByte(1).writeByte(2).writeByte(3);
                }
                case 4 -> toServer("SWING").writeInt(player).writeByte(any(List.of(1, 1, 3, 104, 105, 2)));
                case 5 -> {
                    toServer("PLAYER_COMMAND").writeInt(player).writeByte(random.nextInt(1, 8)).writeInt(random.nextInt(3));
                    if (random.nextBoolean()) continue;
                    // Flies while it sprints
                    toServer("PLAYER_COMMAND").writeInt(player).writeByte(4).writeInt(0);
                    toClient("PLAYER_ABILITIES").writeByte(6).writeFloat(0.05F).writeFloat(0.1F);
                }
                case 6 -> toServer("PLAYER_ABILITIES").writeByte(random.nextInt(16)).writeFloat(0.05F).writeFloat(0.1F);
                case 7 -> Types.STRING.write(toServer("COMMAND_SUGGESTION"), any(List.of("/stp ", "/stp t", "/STP T", "/stp a b", "/stp two", "a", "/give")));
                case 8 -> {
                    final var packet = toServer("SIGN_UPDATE").writeInt(1).writeShort(64).writeInt(2);
                    for (final String it : List.of("a", "\"b\"", "\u00a7ac", "")) Types.STRING.write(packet, it);
                }
                case 9 -> {
                    final var packet = toServer("CLIENT_INFORMATION");
                    Types.STRING.write(packet, "en_US");
                    packet.writeByte(8).writeByte(random.nextInt(3)).writeBoolean(true).writeByte(random.nextInt(4)).writeBoolean(random.nextBoolean());
                }
                case 10 -> toClient("PLAYER_ABILITIES").writeByte(random.nextInt(16)).writeFloat(0.05F).writeFloat(0.1F);
                default -> interact(any(List.of(402, 300, THING)));
            }
        }
    }

    // The world

    private BlockPosition near() {
        return new BlockPosition(random.nextInt(-1, 2), random.nextInt(63, 65), random.nextInt(0, 2));
    }

    private int block() {
        return any(List.of(0, 165, 166, 168, 169, 178, 179, 180, 181, 182, 183, 188, 193, 197, random.nextInt(200))) << 4 | random.nextInt(16);
    }

    private void blocks() {
        for (int i = random.nextInt(2, 8); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0, 1 -> {
                    final var packet = toClient("BLOCK_UPDATE");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    number(packet, block());
                }
                case 2 -> {
                    final var records = new BlockChangeRecord1_8[random.nextInt(4)];
                    for (int j = 0; j < records.length; j++) records[j] = new BlockChangeRecord1_8(random.nextInt(16), random.nextInt(256), random.nextInt(16), block());
                    Types.BLOCK_CHANGE_ARRAY.write(toClient("CHUNK_BLOCKS_UPDATE").writeInt(1).writeInt(-1), records);
                }
                case 3 -> {
                    final var packet = toClient("BLOCK_EVENT");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    number(packet.writeByte(1).writeByte(2), random.nextInt(200));
                }
                case 4 -> {
                    final var packet = toClient("LEVEL_EVENT").writeInt(any(List.of(2001, 2001, 1003, 2002, 1005, 1006)));
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    packet.writeInt(random.nextInt(20) << 12 | random.nextInt(200)).writeBoolean(random.nextBoolean());
                }
                case 5, 6 -> {
                    final int kind = any(List.of(36, 37, 38, random.nextInt(-1, 43)));
                    final var packet = toClient("LEVEL_PARTICLES").writeInt(kind).writeBoolean(random.nextBoolean());
                    for (int j = 0; j < 7; j++) packet.writeFloat(j);
                    packet.writeInt(random.nextInt(5));
                    final int id = any(List.of(1, 164, 165, 169, 170, 175, 176, 256, 422, 423, 2256, 2268, 1 << 12 | 5));
                    if (kind == 36) number(packet, id, random.nextInt(5));
                    if (kind == 37 || kind == 38) number(packet, id);
                }
                case 7 -> {
                    final var packet = toClient("MAP_ITEM_DATA");
                    number(packet, random.nextInt(3));
                    final int icons = random.nextInt(4), columns = random.nextInt(4), rows = random.nextInt(4);
                    number(packet.writeByte(random.nextInt(5)), icons);
                    for (int j = 0; j < icons; j++) packet.writeByte(random.nextInt()).writeByte(random.nextInt()).writeByte(random.nextInt());
                    packet.writeByte(columns);
                    if (columns == 0) break;
                    final var colors = new byte[columns * rows];
                    for (int j = 0; j < colors.length; j++) colors[j] = (byte) random.nextInt();
                    Types.BYTE_ARRAY_PRIMITIVE.write(packet.writeByte(rows).writeByte(5).writeByte(any(List.of(6, 254))), colors);
                }
                default -> {
                    final var packet = toClient("BLOCK_ENTITY_DATA");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    final boolean isSpawner = random.nextInt(3) == 0;
                    Types.NAMED_COMPOUND_TAG.write(packet.writeByte(isSpawner ? 1 : 4), SNBT.deserializeCompoundTag(isSpawner ? "{EntityId:'" + any(List.of("Guardian", "Endermite", "Rabbit", "ArmorStand", "Pig")) + "'}" : any(List.of("{id:'Skull',SkullType:3b,Owner:{Id:'00000000-0000-0001-0000-000000000002',Name:'a'}}", "{id:'Skull'}", "{id:'Banner',Base:1}", "{}"))));
                }
            }
        }
    }

    private List<EntityData> data(final EntityTypes1_8.EntityType type) {
        final var some = new ArrayList<EntityData>();
        for (final var it : EntityDataIndex1_7_6_10.values()) {
            if (!type.isOrHasParent(it.getClazz()) || random.nextInt(3) != 0) continue;
            some.add(new EntityData(it.getNewIndex(), it.getNewType(), value(it.getNewType())));
        }
        if (random.nextInt(8) == 0) some.add(new EntityData(random.nextInt(32), EntityDataTypes1_8.BYTE, (byte) 1));
        return some;
    }

    private Object value(final EntityDataTypes1_8 type) {
        return switch (type) {
            case BYTE -> any(List.of((byte) 0, (byte) 1, (byte) 16, (byte) 32, (byte) -1, (byte) random.nextInt()));
            case SHORT -> (short) random.nextInt(-3, 400);
            case INT -> any(List.of(0, 1, 3, 4, -1, random.nextInt(8000), random.nextInt()));
            case FLOAT -> any(List.of(0F, 1F, 20F, -1F));
            case STRING -> any(List.of("", "a", "\u00a7ca", "00000000-0000-0001-0000-000000000002"));
            case ITEM -> item();
            case BLOCK_POSITION -> near();
            case ROTATIONS -> new EulerAngle(1, 2, random.nextFloat());
        };
    }

    private void more(final int id, final EntityTypes1_8.EntityType type) {
        final var packet = toClient("SET_ENTITY_DATA");
        number(packet, id);
        Types.ENTITY_DATA_LIST1_8.write(packet, data(type));
    }

    /** A 32nd part of a block is 1 */
    private ByteBuf place(final ByteBuf packet) {
        for (int i = 0; i < 3; i++) packet.writeInt(random.nextInt(4) == 0 ? random.nextInt(-8000, 8000) : random.nextInt(-90, 90));
        return packet;
    }

    private void entities() {
        for (int i = random.nextInt(1, 9); i > 0; i--) {
            switch (random.nextInt(11)) {
                case 0, 1, 2 -> {
                    final var types = EntityTypes1_8.EntityType.values();
                    final var type = types[random.nextInt(types.length)];
                    if (type.getId() < 0) break;
                    final var packet = toClient("ADD_MOB");
                    number(packet, THING);
                    place(packet.writeByte(type.getId())).writeByte(1).writeByte(2).writeByte(3).writeShort(1).writeShort(2).writeShort(3);
                    Types.ENTITY_DATA_LIST1_8.write(packet, data(type));
                    more(THING, type);
                }
                case 3, 4 -> {
                    final var packet = toClient("ADD_ENTITY");
                    final var types = EntityTypes1_8.ObjectType.values();
                    final var type = types[random.nextInt(types.length)];
                    number(packet, THING);
                    final int data = type == EntityTypes1_8.ObjectType.FALLING_BLOCK ? random.nextInt(200) | random.nextInt(16) << 12 : any(List.of(0, 1, 2, 3, 4, 7));
                    place(packet.writeByte(type.getId())).writeByte(random.nextInt()).writeByte(random.nextInt()).writeInt(data);
                    if (data > 0) packet.writeShort(1).writeShort(2).writeShort(3);
                    if (type.getType() != null) more(THING, type.getType());
                }
                case 5 -> {
                    final var packet = toClient("ADD_PAINTING");
                    number(packet, THING);
                    Types.STRING.write(packet, "Kebab");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    packet.writeByte(random.nextInt(4));
                }
                case 6 -> move(any(List.of(THING, 402)));
                case 7 -> {
                    final var packet = toClient(random.nextBoolean() ? "UPDATE_MOB_EFFECT" : "REMOVE_MOB_EFFECT");
                    number(packet, any(List.of(THING, player)));
                    packet.writeByte(any(List.of(1, 23, 24)));
                    number(packet.writeByte(1), 200);
                    packet.writeBoolean(true);
                }
                case 8 -> {
                    final var packet = toClient("UPDATE_ATTRIBUTES");
                    number(packet, player);
                    final int count = random.nextInt(3);
                    packet.writeInt(count);
                    for (int j = 0; j < count; j++) {
                        Types.STRING.write(packet, any(List.of("generic.maxHealth", "a")));
                        number(packet.writeDouble(1), 1);
                        Types.UUID.write(packet, new UUID(3, 2));
                        packet.writeDouble(0.5).writeByte(1);
                    }
                }
                case 9 -> {
                    final var packet = toClient(random.nextBoolean() ? "TELEPORT_ENTITY" : "TELEPORT_ENTITY");
                    number(packet, THING);
                    place(packet).writeByte(3).writeByte(4).writeBoolean(true);
                }
                default -> more(player, EntityTypes1_8.EntityType.PLAYER);
            }
        }
    }

    private void rest() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0 -> number(toClient("SET_COMPRESSION"), random.nextInt(-1, 300));
                case 1 -> {
                    final var packet = toClient("RESPAWN").writeInt(random.nextInt(-1, 2)).writeByte(1).writeByte(any(List.of(0, 3)));
                    Types.STRING.write(packet, "default");
                }
                case 2 -> more(player, EntityTypes1_8.EntityType.PLAYER);
                case 3 -> number(toClient("SET_HEALTH").writeFloat(any(List.of(20F, 0F))), 20);
                case 4 -> number(toClient("SET_EXPERIENCE").writeFloat(0.5F), random.nextInt(9), 70000);
                case 5 -> Types.BLOCK_POSITION1_8.write(toClient("SET_DEFAULT_SPAWN_POSITION"), near());
                case 6 -> Types.BLOCK_POSITION1_8.write(toClient("OPEN_SIGN_EDITOR"), near());
                case 7 -> {
                    final var packet = toClient(random.nextBoolean() ? "PLAYER_SLEEP" : "BLOCK_DESTRUCTION");
                    number(packet, 402);
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    packet.writeByte(3);
                }
                default -> toClient("KEEP_ALIVE").writeByte(random.nextInt(128));
            }
        }
    }

    // How it is written

    private void text(final ByteBuf packet) {
        Types.STRING.write(packet, any(TEXTS));
    }

    private <T> T any(final List<T> some) {
        return some.get(random.nextInt(some.size()));
    }

    private static void number(final ByteBuf packet, final int... numbers) {
        for (final int it : numbers) Types.VAR_INT.writePrimitive(packet, it);
    }

    private void tick(final int count) {
        all.add(new Around1_19_3.Said(null, Unpooled.buffer().writeShort(count)));
    }

    private ByteBuf toClient(final String name) {
        return said(Direction.CLIENTBOUND, ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name).getId());
    }

    private ByteBuf toServer(final String name) {
        return said(Direction.SERVERBOUND, ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name).getId());
    }

    private ByteBuf said(final Direction direction, final int id) {
        final ByteBuf packet = Unpooled.buffer();
        number(packet, id);
        all.add(new Around1_19_3.Said(direction, packet));
        return packet;
    }
}
