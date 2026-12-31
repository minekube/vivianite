import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.EulerAngle;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_9;
import com.viaversion.viaversion.api.minecraft.entitydata.EntityData;
import com.viaversion.viaversion.api.minecraft.entitydata.types.EntityDataTypes1_8;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v1_8to1_9.data.EntityDataIndex1_9;
import com.viaversion.viaversion.protocols.v1_8to1_9.data.SoundEffectMappings1_9;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** Packets of a server of 1.8 for a client of 1.9 or newer, and what it sends */
final class Server1_8 {
    private static final List<String> TEXTS = List.of("\"\"", "", "a", "null", "\"a\"", "{\"text\":\"a\"}", "{\"text\":\"\",\"extra\":[\"b\",{\"text\":\"c\",\"bold\":true}]}", "[\"a\",{\"text\":\"b\",\"color\":\"red\"}]", "{\"translate\":\"gameMode.changed\"}",
        "{\"translate\":\"gameMode.changed\",\"with\":[\"a\"],\"color\":\"red\"}", "{\"translate\":\"a\",\"with\":[\"b\"]}", "{\"text\":\"a\",\"clickEvent\":{\"action\":\"run_command\",\"value\":\"/a\"}}", "{\"text\":\"a\",\"hoverEvent\":{\"action\":\"show_text\",\"value\":\"b\"}}", "{a", "[]", "1", "true", "\u00a7cb");
    private static final List<String> WINDOWS = List.of("minecraft:brewing_stand", "minecraft:brewing_stand", "Minecraft:Brewing_Stand", "minecraft:enchanting_table", "minecraft:enchanting_table", "Minecraft:Enchanting_Table", "minecraft:chest", "EntityHorse");
    private static final List<String> TEAMS = List.of("viaversion", "a", "a", "b");
    private static final List<String> ATTRIBUTES = List.of("generic.maxHealth", "generic.attackSpeed", "generic.attackDamage", "generic.movementSpeed", "generic.knockbackResistance", "generic.followRange", "horse.jumpStrength", "zombie.spawnReinforcements");
    private static final List<Integer> SWORDS = List.of(267, 268, 272, 276, 283);
    /** What a newer client writes in the same way */
    private static final List<String> SAME = List.of("ACCEPT_TELEPORTATION", "SET_CARRIED_ITEM", "SWING", "COMMAND_SUGGESTION");
    private static final int SOMEONE = 409, POTION = 410;

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final int player;
    /** As who the player has logged in */
    private final String name;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Server1_8(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final int player, final String name) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.player = player;
        this.name = name == null ? "nobody" : name;
    }

    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.newerThanOrEqualTo(ProtocolVersion.v1_9) && server.equals(ProtocolVersion.v1_8);
    }

    /** One without a direction is a number of ticks */
    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(17)) {
            case 0, 1 -> bosses();
            case 2 -> blocking();
            case 3, 4 -> windows();
            case 5 -> commandBlocks();
            case 6 -> sounds();
            case 7 -> teams();
            case 8 -> {
                if (client.newerThanOrEqualTo(ProtocolVersion.v1_21_2)) tickEnds();
                else moves();
            }
            case 9, 10, 11 -> entities();
            case 12 -> attributes();
            case 13 -> texts();
            case 14 -> asks();
            case 15 -> completes();
            default -> rest();
        }
        return List.copyOf(all);
    }

    /** A question for the end of a command, and the answer: since 1.13 the client asks with a number */
    private void completes() {
        if (client.olderThan(ProtocolVersion.v1_13)) return;
        final var asks = toServer("COMMAND_SUGGESTION");
        number(asks, 7);
        Types.STRING.write(asks, any(List.of("give", "give a", "", "a b ", "/a")));
        final var answer = toClient("COMMAND_SUGGESTIONS");
        Types.STRING_ARRAY.write(answer, random.nextBoolean() ? new String[] {"/give", "a"} : new String[0]);
    }

    // Entities

    /** What there is for this kind of entity, and now and then something else */
    private List<EntityData> data(final EntityTypes1_9.EntityType type) {
        final var some = new ArrayList<EntityData>();
        for (final EntityDataIndex1_9 it : EntityDataIndex1_9.values()) {
            if (it.getOldType() == null || !type.isOrHasParent(it.getClazz()) || random.nextInt(3) != 0) continue;
            some.add(new EntityData(it.getIndex(), it.getOldType(), value(it.getOldType())));
        }
        if (random.nextInt(8) == 0) some.add(new EntityData(random.nextInt(32), EntityDataTypes1_8.BYTE, (byte) 1));
        return some;
    }

    private Object value(final EntityDataTypes1_8 type) {
        return switch (type) {
            case BYTE -> any(List.of((byte) 0, (byte) 1, (byte) 16, (byte) 32, (byte) 0x51, (byte) -1, (byte) random.nextInt()));
            case SHORT -> (short) random.nextInt(-3, 400);
            case INT -> any(List.of(0, 1, 3, 4, -1, random.nextInt(8000), random.nextInt()));
            case FLOAT -> any(List.of(0F, 1F, 20F, 150F, 199.5F, 400F, -1F, Float.NaN));
            case STRING -> any(List.of("", "a", "\u00a7ca", "00000000-0000-0001-0000-000000000002", "1-1-1-1-1"));
            case ITEM -> item();
            case BLOCK_POSITION -> near();
            case ROTATIONS -> new EulerAngle(1, 2, random.nextFloat());
        };
    }

    private void spawn(final int id, final int type) {
        final var packet = toClient("ADD_MOB");
        number(packet, id);
        place(packet.writeByte(type)).writeByte(1).writeByte(2).writeByte(3).writeShort(1).writeShort(2).writeShort(3);
        final var known = EntityTypes1_9.EntityType.findById(type);
        Types.ENTITY_DATA_LIST1_8.write(packet, known == null ? List.of() : data(known));
    }

    private void someone(final int id) {
        final var packet = toClient("ADD_PLAYER");
        number(packet, id);
        Types.UUID.write(packet, new UUID(1, id));
        place(packet).writeByte(1).writeByte(2).writeShort(any(List.of(0, 1, 267, -1)));
        Types.ENTITY_DATA_LIST1_8.write(packet, data(EntityTypes1_9.EntityType.PLAYER));
    }

    private void more(final int id, final EntityTypes1_9.EntityType type) {
        final var packet = toClient("SET_ENTITY_DATA");
        number(packet, id);
        Types.ENTITY_DATA_LIST1_8.write(packet, data(type));
    }

    /** A 32nd part of a block is 1 */
    private ByteBuf place(final ByteBuf packet) {
        for (int i = 0; i < 3; i++) packet.writeInt(random.nextInt(4) == 0 ? random.nextInt(-8000, 8000) : random.nextInt(-90, 90));
        return packet;
    }

    /** The boss that is near enough is the one whose bar there is */
    private void bosses() {
        for (int i = random.nextInt(2, 9); i > 0; i--) {
            final int id = random.nextInt(420, 423), type = id == 421 ? 63 : 64;
            switch (random.nextInt(8)) {
                case 0, 1 -> spawn(id, type);
                case 2, 3 -> more(id, type == 63 ? EntityTypes1_9.EntityType.ENDER_DRAGON : EntityTypes1_9.EntityType.WITHER);
                case 4 -> {
                    final var packet = toClient("TELEPORT_ENTITY");
                    number(packet, id);
                    place(packet).writeByte(1).writeByte(2).writeBoolean(true);
                }
                case 5 -> {
                    final var packet = toClient(random.nextBoolean() ? "MOVE_ENTITY_POS" : "MOVE_ENTITY_POS");
                    number(packet, id);
                    packet.writeByte(random.nextInt()).writeByte(random.nextInt()).writeByte(random.nextInt()).writeBoolean(true);
                }
                case 6 -> stand();
                default -> {
                    if (random.nextInt(3) == 0) Types.VAR_INT_ARRAY_PRIMITIVE.write(toClient("REMOVE_ENTITIES"), new int[]{id});
                }
            }
        }
    }

    /** The server says where the player is */
    private void stand() {
        final var packet = toClient("PLAYER_POSITION");
        for (int i = 0; i < 3; i++) packet.writeDouble(random.nextInt(3) == 0 ? random.nextInt(-300, 300) : random.nextInt(-4, 5) + 0.5);
        packet.writeFloat(1).writeFloat(2).writeByte(random.nextBoolean() ? 0 : random.nextInt(32));
    }

    private void entities() {
        for (int i = random.nextInt(1, 9); i > 0; i--) {
            switch (random.nextInt(14)) {
                case 0, 1 -> {
                    final var types = EntityTypes1_9.EntityType.values();
                    final var type = types[random.nextInt(types.length)];
                    if (type.getId() < 0) break;
                    spawn(SOMEONE, type.getId());
                    more(SOMEONE, type);
                }
                case 2, 3 -> {
                    someone(SOMEONE);
                    if (random.nextBoolean()) wear(SOMEONE);
                    more(SOMEONE, EntityTypes1_9.EntityType.PLAYER);
                }
                case 4 -> more(player, EntityTypes1_9.EntityType.PLAYER);
                case 5 -> {
                    final var packet = toClient("ADD_ENTITY");
                    number(packet, POTION);
                    final int data = any(List.of(0, 0, 1, 16387, 8193, -1));
                    place(packet.writeByte(any(List.of(73, 73, 60, 60, 1, 10, 70, 71, 76, 78, 90, 0, 127)))).writeByte(1).writeByte(2).writeInt(data);
                    if (data > 0) packet.writeShort(1).writeShort(2).writeShort(3);
                }
                case 6, 7 -> {
                    final var packet = toClient("SET_ENTITY_LINK");
                    packet.writeInt(any(List.of(player, SOMEONE, POTION))).writeInt(any(List.of(-1, -1, SOMEONE, POTION, 420))).writeByte(any(List.of(0, 0, 0, 1)));
                }
                case 8 -> {
                    final var packet = toClient("TELEPORT_ENTITY");
                    number(packet, any(List.of(SOMEONE, SOMEONE, POTION, 7)));
                    place(packet).writeByte(3).writeByte(4).writeBoolean(random.nextBoolean());
                }
                case 9 -> {
                    final var packet = toClient("MOVE_ENTITY_POS_ROT");
                    number(packet, SOMEONE);
                    packet.writeByte(1).writeByte(-2).writeByte(127).writeByte(4).writeByte(5).writeBoolean(random.nextBoolean());
                }
                case 10 -> wear(any(List.of(player, SOMEONE)));
                case 11 -> {
                    final var packet = toClient("UPDATE_MOB_EFFECT");
                    number(packet, SOMEONE);
                    number(packet.writeByte(3).writeByte(1), 200);
                    packet.writeBoolean(random.nextBoolean());
                }
                case 12 -> Types.VAR_INT_ARRAY_PRIMITIVE.write(toClient("REMOVE_ENTITIES"), new int[]{SOMEONE, POTION});
                default -> {
                    final var packet = toClient("ANIMATE");
                    number(packet, SOMEONE);
                    packet.writeByte(random.nextInt(6));
                }
            }
        }
    }

    private void wear(final int id) {
        final var packet = toClient("SET_EQUIPPED_ITEM");
        number(packet, id);
        Types.ITEM1_8.write(packet.writeShort(random.nextInt(-1, 6)), random.nextInt(3) == 0 ? new DataItem(any(SWORDS), (byte) 1, null) : item());
    }

    private void attributes() {
        final var packet = toClient("UPDATE_ATTRIBUTES");
        number(packet, any(List.of(player, player, player, SOMEONE)));
        final int count = random.nextInt(9);
        packet.writeInt(count);
        for (int i = 0; i < count; i++) {
            Types.STRING.write(packet, any(ATTRIBUTES));
            packet.writeDouble(random.nextInt(5));
            final int changes = random.nextInt(3);
            number(packet, changes);
            for (int j = 0; j < changes; j++) {
                Types.UUID.write(packet, new UUID(random.nextLong(), 2));
                packet.writeDouble(0.5).writeByte(random.nextInt(3));
            }
        }
    }

    // The sword

    private void blocking() {
        for (int i = random.nextInt(2, 7); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0, 1, 2 -> number(toServer("USE_ITEM"), random.nextInt(2));
                case 3, 4 -> act(any(List.of(0, 3, 4, 5, 5, 5, 6)));
                case 5 -> toServer("SET_CARRIED_ITEM").writeShort(random.nextInt(9));
                case 6 -> number(toServer("CLIENT_COMMAND"), random.nextInt(3));
                case 7 -> number(toServer("SWING"), random.nextInt(2));
                default -> toClient("SET_CARRIED_ITEM").writeByte(random.nextInt(9));
            }
        }
    }

    private void act(final int status) {
        final var packet = toServer("PLAYER_ACTION");
        number(packet, status);
        Types.BLOCK_POSITION1_8.write(packet, near());
        packet.writeByte(random.nextInt(6));
    }

    private void use(final BlockPosition at) {
        final var packet = toServer("USE_ITEM_ON");
        Types.BLOCK_POSITION1_8.write(packet, at);
        number(packet, any(List.of(0, 1, 2, 3, 4, 5, 255)), any(List.of(0, 0, 0, 1)));
        packet.writeByte(1).writeByte(2).writeByte(3);
    }

    // Windows

    private Item item() {
        return item(false);
    }

    /** The client gives back what it was given */
    private Item item(final boolean isBack) {
        if (random.nextInt(6) == 0) return null;
        final var tag = new CompoundTag();
        for (int i = random.nextInt(3); i > 0; i--) {
            tag.putAll(SNBT.deserializeCompoundTag(any(List.of(
                "{display:{Name:'a'}}", "{display:{color:1}}", "{ench:[{id:9s,lvl:1s}]}", "{pages:['a','\"b\"','{\"text\":\"c\"}','','null','[\"d\"]']}", "{pages:[]}", "{author:'a',title:'b'}", "{EntityTag:{id:'Pig'}}", "{EntityTag:{id:'a'}}",
                "{Unbreakable:1b}", "{resolved:1b}", "{pages:['{a']}", "{Potion:'minecraft:water'}"))));
        }
        if (isBack && random.nextBoolean()) {
            final String own = "'VV|Protocol1_8To1_9";
            return switch (random.nextInt(4)) {
                case 0 -> new DataItem(61, (byte) 1, SNBT.deserializeCompoundTag("{" + own + "|lit_furnace':1b" + any(List.of("", ",a:1", ",display:{Name:'a'}", ",display:{" + own + "':1b}", ",display:{" + own + "':1b," + own + "|custom_name':1b,Name:'a'}")) + "}"));
                case 1 -> new DataItem(383, (byte) 1, SNBT.deserializeCompoundTag(any(List.of("{}", "{a:1,EntityTag:{id:'Pig'}}", "{EntityTag:{id:'Pig',a:1}}", "{EntityTag:{id:'a'}}", "{EntityTag:{}}", "{EntityTag:{id:'Zombie'}}"))));
                case 2 -> new DataItem(any(List.of(373, 438)), (byte) 1, SNBT.deserializeCompoundTag(any(List.of("{}", "{Potion:'minecraft:long_weakness'}", "{Potion:'strong_healing',a:1}", "{Potion:'a'}", "{Potion:1}"))));
                default -> new DataItem(387, (byte) 1, SNBT.deserializeCompoundTag(any(List.of("{pages:['a']," + own + "|pages':['\"b\"']}", "{pages:['\"a\"']," + own + "|pages':[]}", "{a:1,pages:['\"a\"']," + own + "|pages':[]}", "{pages:['{\"text\":\"a\",\"color\":\"red\"}','b']}", "{pages:1," + own + "|pages':1}"))));
            };
        }
        final int id = switch (random.nextInt(7)) {
            case 0 -> 383;
            case 1, 2 -> 373;
            case 3 -> any(List.of(387, 386));
            case 4 -> any(List.of(62, 61, 346, 398));
            case 5 -> any(SWORDS);
            default -> random.nextInt(1, 432);
        };
        final int data = id == 383 ? random.nextInt(48, 121) : id == 373 ? any(List.of(0, 16, 64, 8193, 8225, 8257, 16387, 16419, 32767, random.nextInt(32768))) : random.nextInt(5);
        return new DataItem(id, (byte) random.nextInt(1, 65), (short) data, tag.isEmpty() ? null : tag);
    }

    private Item[] items() {
        final var items = new Item[random.nextInt(48)];
        for (int i = 0; i < items.length; i++) if (random.nextInt(i < 6 ? 2 : 9) == 0) items[i] = item();
        return items;
    }

    private void windows() {
        final int window = random.nextInt(3);
        if (random.nextInt(5) != 0) {
            final var open = toClient("OPEN_SCREEN").writeByte(window);
            final String type = any(WINDOWS);
            Types.STRING.write(open, type);
            text(open);
            open.writeByte(any(List.of(0, 4, 5, 27)));
            if (type.equals("EntityHorse")) open.writeInt(SOMEONE);
        }
        for (int i = random.nextInt(1, 7); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0 -> Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(window), items());
                case 1, 2 -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(any(List.of(window, window, 0, -1))).writeShort(random.nextInt(-1, 47)), item());
                case 3 -> toClient("CONTAINER_SET_DATA").writeByte(window).writeShort(random.nextInt(10)).writeShort(random.nextInt());
                case 4, 5 -> {
                    final var click = toServer("CONTAINER_CLICK").writeByte(any(List.of(window, 0))).writeShort(any(List.of(45, 4, 3, 5, 6, -999, random.nextInt(47)))).writeByte(random.nextInt(3)).writeShort(1);
                    number(click, random.nextInt(7));
                    Types.ITEM1_8.write(click, item(true));
                }
                case 6 -> Types.ITEM1_8.write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(any(List.of(45, 45, -1, 36, 1))), item(true));
                default -> {
                    if (random.nextInt(3) == 0) (random.nextBoolean() ? toClient("CONTAINER_CLOSE") : toServer("CONTAINER_CLOSE")).writeByte(window);
                }
            }
        }
    }

    // Blocks

    private BlockPosition near() {
        return new BlockPosition(random.nextInt(-1, 2), random.nextInt(63, 65), random.nextInt(0, 2));
    }

    private void commandBlocks() {
        for (int i = random.nextInt(2, 7); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0, 1, 2 -> {
                    final var packet = toClient("BLOCK_ENTITY_DATA");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    Types.NAMED_COMPOUND_TAG.write(packet.writeByte(any(List.of(2, 2, 2, 1, 3))), random.nextInt(8) == 0 ? null
                        : SNBT.deserializeCompoundTag(any(List.of("{Command:'a',powered:1b}", "{Command:'b'}", "{EntityId:'Pig',Delay:1s}", "{SpawnData:{a:1},auto:1b}", "{EntityId:1}"))));
                }
                case 3, 4, 5 -> use(near());
                case 6 -> toClient("LEVEL_CHUNK").writeInt(random.nextInt(-1, 1)).writeInt(0).writeBoolean(random.nextInt(4) != 0).writeShort(0).writeByte(0);
                default -> {
                    final var packet = toClient("RESPAWN").writeInt(random.nextInt(-1, 2)).writeByte(1).writeByte(random.nextInt(4));
                    Types.STRING.write(packet, "default");
                }
            }
        }
    }

    /** The client makes the noise of a block that it puts itself. A quarter of a second later it is that of somebody else. */
    private void sounds() {
        for (int i = random.nextInt(2, 8); i > 0; i--) {
            switch (random.nextInt(5)) {
                case 0, 1 -> use(near());
                case 2 -> tick(random.nextInt(1, 7));
                default -> {
                    final var effects = SoundEffectMappings1_9.values();
                    final var packet = toClient("CUSTOM_SOUND");
                    Types.STRING.write(packet, any(List.of("", "", "minecraft:")) + (random.nextInt(4) == 0 ? any(List.of("a", "", "random.pop")) : random.nextBoolean() ? any(List.of("dig.stone", "dig.grass", "step.wood", "dig.glass")) : effects[random.nextInt(effects.length)].getName()));
                    packet.writeInt(random.nextInt(-12, 20)).writeInt(random.nextInt(62, 66) * 8 + 4).writeInt(random.nextInt(-9, 20)).writeFloat(1).writeByte(63);
                }
            }
        }
    }

    // The rest

    private void teams() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            final var packet = toClient("SET_PLAYER_TEAM");
            Types.STRING.write(packet, any(TEAMS));
            final int mode = random.nextInt(5);
            packet.writeByte(mode);
            if (mode == 0 || mode == 2) {
                for (final String it : List.of("a", "\u00a7c", "")) Types.STRING.write(packet, it);
                Types.STRING.write(packet.writeByte(1), any(List.of("always", "never", "")));
                packet.writeByte(random.nextInt(-1, 16));
            }
            if (mode == 0 || mode == 3 || mode == 4) Types.STRING_ARRAY.write(packet, any(List.of(new String[]{name}, new String[]{name}, new String[]{"b", name.toUpperCase(java.util.Locale.ROOT)}, new String[]{"b"}, new String[0])));
        }
    }

    private void moves() {
        if (random.nextInt(8) == 0) dead();
        for (int i = random.nextInt(2, 12); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0, 1 -> tick(random.nextInt(1, random.nextInt(4) == 0 ? 60 : 4));
                case 2 -> toServer("MOVE_PLAYER_POS").writeDouble(1).writeDouble(2).writeDouble(random.nextInt()).writeBoolean(random.nextBoolean());
                case 3 -> toServer("MOVE_PLAYER_POS_ROT").writeDouble(1).writeDouble(2).writeDouble(3).writeFloat(1).writeFloat(2).writeBoolean(random.nextBoolean());
                case 4 -> toServer("MOVE_PLAYER_ROT").writeFloat(1).writeFloat(2).writeBoolean(random.nextBoolean());
                case 5 -> toServer("MOVE_PLAYER_STATUS_ONLY").writeBoolean(random.nextBoolean());
                case 6 -> {
                    stand();
                    if (random.nextInt(4) != 0) number(toServer("ACCEPT_TELEPORTATION"), random.nextInt(4) == 0 ? 1 : 0);
                }
                case 7 -> {
                    final var packet = toClient("SET_HEALTH").writeFloat(any(List.of(0F, 0F, 20F, -1F)));
                    number(packet, 3);
                    packet.writeFloat(1);
                }
                default -> {
                    if (random.nextInt(3) != 0) break;
                    final var packet = toClient("RESPAWN").writeInt(random.nextInt(-1, 2)).writeByte(1).writeByte(random.nextInt(4));
                    Types.STRING.write(packet, "default");
                }
            }
        }
    }

    /** A client that says when its ticks end, and that only says where it is when it moves */
    private void tickEnds() {
        for (int i = random.nextInt(4, 16); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0, 1, 2 -> {
                    for (int j = random.nextInt(8) == 0 ? 24 : 1; j > 0; j--) toServer("CLIENT_TICK_END");
                }
                case 3 -> {
                    if (random.nextInt(3) == 0) toServer("MOVE_PLAYER_STATUS_ONLY").writeByte(random.nextInt(4));
                    else toServer("MOVE_PLAYER_POS").writeDouble(1).writeDouble(2).writeDouble(3).writeByte(random.nextInt(4));
                }
                case 4, 5 -> {
                    // In a boat the client says that it was put somewhere, but not where it is
                    if (random.nextBoolean()) toClient("SET_ENTITY_LINK").writeInt(player).writeInt(random.nextInt(4) == 0 ? -1 : SOMEONE).writeByte(0);
                    for (int j = random.nextInt(20) == 0 ? 66 : 1; j > 0; j--) stand();
                    number(toServer("ACCEPT_TELEPORTATION"), random.nextInt(4));
                    if (random.nextInt(3) == 0) tick(random.nextInt(1, 7));
                    if (random.nextBoolean()) toServer("MOVE_PLAYER_POS_ROT").writeDouble(1).writeDouble(2).writeDouble(3).writeFloat(1).writeFloat(2).writeByte(random.nextInt(4));
                }
                case 6 -> tick(random.nextInt(1, 3));
                default -> {
                    final var packet = toClient("SET_HEALTH").writeFloat(any(List.of(0F, 20F)));
                    number(packet, 3);
                    packet.writeFloat(1);
                }
            }
        }
    }

    /** The server can also be without a sign of life for a second, and the player dead */
    private void dead() {
        final var packet = toClient("SET_HEALTH").writeFloat(0);
        number(packet, 3);
        packet.writeFloat(1);
        for (int i = random.nextInt(18, 26); i > 0; i--) toServer("MOVE_PLAYER_STATUS_ONLY").writeBoolean(true);
        toServer("MOVE_PLAYER_POS").writeDouble(1).writeDouble(2).writeDouble(3).writeBoolean(true);
        toServer("MOVE_PLAYER_POS_ROT").writeDouble(1).writeDouble(2).writeDouble(3).writeFloat(1).writeFloat(2).writeBoolean(false);
        toServer("MOVE_PLAYER_ROT").writeFloat(1).writeFloat(2).writeBoolean(false);
        tick(2);
    }

    private void texts() {
        switch (random.nextInt(6)) {
            case 0, 1 -> {
                final var packet = toClient("CHAT");
                text(packet);
                packet.writeByte(random.nextInt(3));
            }
            case 2 -> {
                final var packet = toClient("SET_TITLES");
                final int action = random.nextInt(5);
                number(packet, action);
                if (action < 2) text(packet);
                if (action == 2) packet.writeInt(1).writeInt(2).writeInt(3);
            }
            case 3 -> {
                final var packet = toClient("TAB_LIST");
                text(packet);
                text(packet);
            }
            case 4 -> {
                final var packet = toClient("UPDATE_SIGN");
                Types.BLOCK_POSITION1_8.write(packet, near());
                for (int i = 0; i < 4; i++) text(packet);
            }
            default -> {
                final var packet = toClient("PLAYER_COMBAT");
                final int event = random.nextInt(3);
                number(packet, event);
                if (event == 1) number(packet, 20);
                if (event == 2) number(packet, player);
                if (event > 0) packet.writeInt(SOMEONE);
                if (event == 2) text(packet);
            }
        }
    }

    /** What the client asks for */
    private void asks() {
        switch (random.nextInt(8)) {
            case 0 -> {
                final var packet = toServer("CLIENT_INFORMATION");
                Types.STRING.write(packet, "de_DE");
                number(packet.writeByte(8), random.nextInt(3));
                number(packet.writeBoolean(true).writeByte(127), random.nextInt(2));
            }
            case 1 -> {
                final var packet = toServer("SIGN_UPDATE");
                Types.BLOCK_POSITION1_8.write(packet, near());
                for (int i = 0; i < 4; i++) Types.STRING.write(packet, any(List.of("a", "", "\"b\"", "c\\\n\u00a7<")));
            }
            case 2 -> {
                final var packet = toServer("PLAYER_COMMAND");
                number(packet, player, random.nextInt(9), 1);
            }
            case 3 -> {
                final var packet = toServer("INTERACT");
                final int type = random.nextInt(3);
                number(packet, SOMEONE, type);
                if (type == 2) packet.writeFloat(1).writeFloat(2).writeFloat(3);
                if (type != 1) number(packet, random.nextInt(2));
            }
            case 4, 5 -> {
                final var packet = toServer("CUSTOM_PAYLOAD");
                final String channel = any(List.of("MC|BSign", "MC|BSign", "MC|BEdit", "MC|AutoCmd", "MC|AdvCmd", "a"));
                Types.STRING.write(packet, channel);
                if (channel.startsWith("MC|B")) Types.ITEM1_8.write(packet, random.nextInt(8) == 0 ? null : new DataItem(387, (byte) 1, SNBT.deserializeCompoundTag(any(List.of("{pages:['a','\"b\"','']}", "{pages:['a','b']}", "{pages:[1]}", "{pages:1}", "{}")))));
                if (channel.equals("MC|AutoCmd")) {
                    Types.STRING.write(packet.writeInt(1).writeInt(2).writeInt(3), "say a");
                    Types.STRING.write(packet.writeBoolean(true), "REDSTONE");
                    packet.writeBoolean(false).writeBoolean(true);
                }
            }
            case 6 -> {
                final var packet = toServer("COMMAND_SUGGESTION");
                Types.STRING.write(packet, "/a");
                final boolean hasPlace = random.nextBoolean();
                packet.writeBoolean(random.nextBoolean()).writeBoolean(hasPlace);
                if (hasPlace) Types.BLOCK_POSITION1_8.write(packet, near());
            }
            default -> number(toServer("SWING"), 1);
        }
    }

    private void rest() {
        switch (random.nextInt(8)) {
            case 0 -> number(toClient("SET_COMPRESSION"), random.nextInt(-1, 300));
            case 1 -> toClient("GAME_EVENT").writeByte(random.nextInt(2, 5)).writeFloat(random.nextInt(-1, 4));
            case 2 -> {
                final var packet = toClient("LEVEL_EVENT").writeInt(random.nextBoolean() ? 2002 : random.nextInt(1000, 1023));
                Types.BLOCK_POSITION1_8.write(packet, near());
                packet.writeInt(any(List.of(0, 8193, 16387, random.nextInt(32768)))).writeBoolean(false);
            }
            case 3 -> {
                final var packet = toClient("PLAYER_INFO");
                final int action = random.nextInt(5), count = random.nextInt(3);
                number(packet, action, count);
                for (int i = 0; i < count; i++) {
                    Types.UUID.write(packet, new UUID(1, i));
                    if (action == 0) {
                        Types.STRING.write(packet, "a");
                        number(packet, 0, 1, 20);
                    } else if (action < 3) {
                        number(packet, 1);
                    }
                    if (action != 0 && action != 3) continue;
                    packet.writeBoolean(i == 0);
                    if (i == 0) text(packet);
                }
            }
            case 4, 5 -> {
                final var packet = toClient("CUSTOM_PAYLOAD");
                final boolean isBook = random.nextInt(4) == 0;
                Types.STRING.write(packet, isBook ? "MC|BOpen" : "MC|TrList");
                if (isBook) break;
                final int count = random.nextInt(4);
                packet.writeInt(3).writeByte(count);
                for (int i = 0; i < count; i++) {
                    Types.ITEM1_8.write(packet, item());
                    Types.ITEM1_8.write(packet, item());
                    final boolean hasSecond = random.nextBoolean();
                    packet.writeBoolean(hasSecond);
                    if (hasSecond) Types.ITEM1_8.write(packet, item());
                    packet.writeBoolean(random.nextBoolean()).writeInt(1).writeInt(2);
                }
            }
            case 6 -> {
                final var packet = toClient("MAP_ITEM_DATA");
                number(packet, 1);
                number(packet.writeByte(2), 0);
                packet.writeByte(0);
            }
            default -> stand();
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
        // Nobody hears it if the client would write it in another way
        final boolean isOfTicks = client.newerThanOrEqualTo(ProtocolVersion.v1_21_2) && (name.startsWith("MOVE_PLAYER") || name.equals("CLIENT_TICK_END"));
        if (!client.equals(ProtocolVersion.v1_9) && !isOfTicks && !SAME.contains(name)) return Unpooled.buffer();
        final var type = ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name);
        return type == null ? Unpooled.buffer() : said(Direction.SERVERBOUND, type.getId());
    }

    private ByteBuf said(final Direction direction, final int id) {
        final ByteBuf packet = Unpooled.buffer();
        number(packet, id);
        all.add(new Around1_19_3.Said(direction, packet));
        return packet;
    }
}
