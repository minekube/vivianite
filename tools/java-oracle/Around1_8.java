import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockChangeRecord1_8;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.chunks.BaseChunk;
import com.viaversion.viaversion.api.minecraft.chunks.ChunkSection;
import com.viaversion.viaversion.api.minecraft.chunks.ChunkSectionImpl;
import com.viaversion.viaversion.api.minecraft.chunks.ChunkSectionLight;
import com.viaversion.viaversion.api.minecraft.chunks.PaletteType;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.chunk.ChunkType1_9_1;
import com.viaversion.viaversion.libs.gson.JsonElement;
import com.viaversion.viaversion.libs.gson.JsonParser;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** Packets for a client of 1.8 on a server of 1.9, and what it sends */
final class Around1_8 {
    private static final List<String> TEXTS = List.of("\"\"", "\"a\"", "{\"text\":\"a\"}", "{\"text\":\"\",\"extra\":[\"b\",{\"text\":\"c\",\"bold\":true}]}", "[\"a\",{\"text\":\"b\",\"color\":\"red\"}]", "{\"translate\":\"tile.stone.name\"}", "[]", "{}", "1", "null",
        "{\"text\":\"\u00a7cb\u00a7r\u00a7r\",\"color\":\"white\"}", "{\"translate\":\"commands.locate.success\",\"with\":[\"a\",\"b\"]}", "{\"text\":\"a\",\"color\":\"#12ab34\"}", "true", "{\"text\":{}}", "{\"extra\":[]}", "{\"translate\":\"a\",\"with\":1}");
    private static final List<String> POTIONS = List.of("minecraft:water", "water", "minecraft:mundane", "minecraft:awkward", "minecraft:thick", "minecraft:night_vision", "minecraft:long_night_vision", "leaping", "minecraft:strong_leaping", "minecraft:swiftness", "minecraft:strong_harming", "minecraft:healing",
        "minecraft:regeneration", "minecraft:strong_poison", "minecraft:luck", "luck", "minecraft:empty", "a", "", "minecraft:long_weakness");
    private static final List<String> SPAWNED = List.of("Pig", "Zombie", "Skeleton", "PigZombie", "EntityHorse", "Shulker", "Villager", "Creeper", "a", "", "minecraft:pig", "Rabbit", "Guardian");
    private static final List<String> WINDOWS = List.of("minecraft:brewing_stand", "minecraft:brewing_stand", "Minecraft:Brewing_Stand", "minecraft:enchanting_table", "minecraft:enchanting_table", "minecraft:chest", "minecraft:furnace", "minecraft:villager", "minecraft:anvil", "minecraft:beacon", "minecraft:dispenser", "minecraft:dropper",
        "minecraft:crafting_table", "minecraft:hopper", "EntityHorse", "minecraft:container", "a");
    private static final List<String> COMMANDS = List.of("say a", "a", "", "IMPULSE CONDITIONAL REDSTONE say a", "REPEAT UNCONDITIONAL ALWAYSACTIVE say b c", "chain conditional alwaysactive a", "CHAIN CONDITIONAL a b", "REPEAT a REDSTONE a", "A CONDITIONAL REDSTONE a", "REPEAT CONDITIONAL", "REPEAT UNCONDITIONAL REDSTONE", "IMPULSE UNCONDITIONAL REDSTONE ");
    private static final List<String> SOUNDS = List.of("block.anvil.land", "entity.player.levelup", "minecraft:entity.pig.ambient", "a", "", "entity.shulker.ambient", "block.brewing_stand.brew", "entity.player.attack.sweep", "music.game");
    private static final List<String> ATTRIBUTES = List.of("generic.maxHealth", "generic.attackSpeed", "generic.attackSpeed", "generic.armor", "generic.movementSpeed", "horse.jumpStrength", "generic.luck", "a", "zombie.spawnReinforcements", "generic.knockbackResistance", "generic.followRange", "generic.attackDamage");
    private static final int BOAT = 408, SOMEONE = 409, POTION = 410, SHULKER = 411, STAND = 412, WOLF = 413;

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final int player;
    private final boolean hasSky;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_8(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final int player, final boolean hasSky) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.player = player;
        this.hasSky = hasSky;
    }

    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.equals(ProtocolVersion.v1_8) && server.equals(ProtocolVersion.v1_9);
    }

    /** One without a direction is a number of ticks */
    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(20)) {
            case 0, 1 -> bossBars();
            case 2, 3, 4 -> hits();
            case 5 -> levitation();
            case 6, 7 -> windows();
            case 8 -> inventory();
            case 9 -> commandBlocks();
            case 10 -> chunk();
            case 11, 12, 16, 17 -> entities();
            case 13 -> teleport();
            case 14 -> asks();
            default -> rest();
        }
        return List.copyOf(all);
    }

    // What the client sees of a boss, and of the time between two hits

    private void bossBars() {
        for (int i = random.nextInt(2, 9); i > 0; i--) {
            switch (random.nextInt(7)) {
                case 0 -> move();
                case 1 -> toClient("RESPAWN").writeInt(random.nextInt(-1, 2)).writeByte(1).writeByte(0).writeByte(1).writeByte('a');
                default -> {
                    final var boss = toClient("BOSS_EVENT");
                    Types.UUID.write(boss, new UUID(random.nextInt(2), random.nextInt(3)));
                    final int action = random.nextInt(3) == 0 ? 0 : random.nextInt(6);
                    number(boss, action);
                    switch (action) {
                        case 0 -> {
                            text(boss);
                            boss.writeFloat(any(List.of(1F, 0.5F, 0F)));
                            number(boss, 1, 2);
                            boss.writeByte(1);
                        }
                        case 2 -> boss.writeFloat(any(List.of(1F, 0.25F, 0F, -1F)));
                        case 3 -> text(boss);
                        case 4 -> number(boss, 1, 2);
                        case 5 -> boss.writeByte(1);
                        default -> {
                        }
                    }
                }
            }
        }
    }

    private void hits() {
        if (random.nextInt(3) == 0) attributes(player);
        for (int i = random.nextInt(2, 10); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0 -> titles();
                case 1 -> dig(random.nextInt(6));
                case 2 -> toServer("SET_CARRIED_ITEM").writeShort(random.nextInt(9));
                case 3 -> move();
                case 4 -> toServer("SWING");
                default -> tick(random.nextInt(random.nextBoolean() ? 3 : 12));
            }
        }
    }

    private void titles() {
        final var titles = toClient("SET_TITLES");
        final int action = random.nextInt(5);
        number(titles, action);
        if (action < 2) text(titles);
        else if (action == 2) titles.writeInt(any(List.of(0, 2, 10, -5))).writeInt(any(List.of(0, 4, 70, -100))).writeInt(any(List.of(0, 3, 20)));
    }

    private void dig(final int status) {
        number(toServer("PLAYER_ACTION"), status);
        Types.BLOCK_POSITION1_8.write(all.getLast().packet(), near());
        all.getLast().packet().writeByte(1);
    }

    private void levitation() {
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            switch (random.nextInt(5)) {
                case 0, 1 -> {
                    final var effect = toClient("UPDATE_MOB_EFFECT");
                    number(effect, any(List.of(player, player, player, SOMEONE)));
                    effect.writeByte(any(List.of(25, 25, 25, 24, 5))).writeByte(random.nextInt(-2, 4));
                    number(effect, 100);
                    effect.writeByte(1);
                }
                case 2 -> {
                    final var effect = toClient("REMOVE_MOB_EFFECT");
                    number(effect, any(List.of(player, player, SOMEONE)));
                    effect.writeByte(any(List.of(25, 25, 24, 5)));
                }
                default -> tick(random.nextInt(4));
            }
        }
    }

    // Windows

    private Item item() {
        final var tag = new CompoundTag();
        for (int i = random.nextInt(4); i > 0; i--) {
            tag.putAll(SNBT.deserializeCompoundTag(any(List.of(
                "{Potion:'" + any(POTIONS) + "'}", "{Potion:'" + any(POTIONS) + "'}", "{Potion:1}", "{EntityTag:{id:'" + any(SPAWNED) + "'}}", "{EntityTag:{}}", "{Unbreakable:1b}", "{Unbreakable:0b}", "{Unbreakable:1b,display:{Lore:['a']}}", "{display:{Name:'a'}}", "{display:{}}",
                "{ench:[{id:9s,lvl:1s},{id:70s,lvl:1s}]}", "{ench:[{id:16s,lvl:3s}],HideFlags:1}", "{StoredEnchantments:[{id:9s,lvl:2s}]}",
                "{AttributeModifiers:[{AttributeName:'generic.armor',Amount:1d},{AttributeName:'generic.maxHealth',Amount:2d},{Amount:1d}]}", "{AttributeModifiers:[]}",
                "{BlockEntityTag:{Patterns:[" + any(List.of("", "{Pattern:'a',Color:1}")) + "],Base:" + random.nextInt(16) + "}}", "{BlockEntityTag:{id:'MobSpawner'}}", "{pages:['\"a\"']}",
                "{'VR|1.9to1.8|noData':1b}", "{'VR|Protocol1_9To1_8|id':443s,'VR|Protocol1_9To1_8|noDisplay':1b,display:{color:1}}", "{'VR|Protocol1_9To1_8|noData':1b,'VR|Protocol1_9To1_8|noDisplay':1b,display:{Name:'a'}}",
                "{'VR|Protocol1_9To1_8|lingering':1b}", "{'VR|Protocol1_9To1_8|noName':1b,display:{Name:'a',Lore:['b']}}", "{'VR|Protocol1_9To1_8|id':443s,display:{color:1}}", "{'VR|Protocol1_9To1_8|id':443s,display:{color:1,Name:'a'}}",
                "{'VR|Protocol1_9To1_8|Unbreakable':1b,display:{Lore:['\u00a79Unbreakable']}}", "{'VR|Protocol1_9To1_8|Unbreakable':1b,display:{Lore:['a','\u00a79Unbreakable']}}",
                "{'VR|Protocol1_9To1_8|Unbreakable':1b,'VR|Protocol1_9To1_8|AttributeModifiers':[{Amount:1d}]}", "{'VR|Protocol1_9To1_8|ench':[{id:9s,lvl:1s}]}"
            ))));
        }
        final int id = switch (random.nextInt(6)) {
            case 0 -> 383;
            case 1, 2 -> any(List.of(373, 438, 441, 373));
            case 3 -> any(List.of(442, 443, 425, 377, 377, 276));
            case 4 -> random.nextInt(426, 450);
            default -> any(List.of(random.nextInt(198, 256), 1, 387, 386));
        };
        final short data = (short) (int) any(List.of(0, 0, 1, 90, 120, 54, 100, 68, 8193, 8194 + random.nextInt(14), 16384, 16385 + random.nextInt(14), 16417, 8225, 8259, random.nextInt(32768)));
        return random.nextInt(8) == 0 ? null : new DataItem(id, (byte) random.nextInt(random.nextInt(6) == 0 ? -1 : 1, 65), data, tag.isEmpty() ? null : tag);
    }

    private void windows() {
        final int window = random.nextInt(1, 4);
        if (random.nextInt(5) != 0) {
            final var open = toClient("OPEN_SCREEN").writeByte(window);
            final String type = any(WINDOWS);
            Types.STRING.write(open, type);
            text(open);
            open.writeByte(any(List.of(0, 2, 5, 17, 27)));
            if (type.equals("EntityHorse")) open.writeInt(SOMEONE);
        }
        for (int i = random.nextInt(1, 8); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 0 -> {
                    final var items = new Item[any(List.of(5, 5, 41, 41, 4, 46))];
                    for (int j = 0; j < items.length; j++) if (random.nextInt(j < 6 ? 2 : 9) == 0) items[j] = item();
                    if (random.nextBoolean() && items.length > 4) items[4] = new DataItem(377, (byte) random.nextInt(1, 64), null);
                    Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(window), items);
                }
                case 1, 2, 3 -> {
                    final int slot = random.nextInt(random.nextBoolean() ? 6 : 47);
                    Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(random.nextInt(3) == 0 ? -2 : window).writeShort(slot), slot == 4 && random.nextBoolean() ? new DataItem(377, (byte) 3, null) : item());
                }
                case 4, 5 -> toClient("CONTAINER_SET_DATA").writeByte(window).writeShort(random.nextInt(11)).writeShort(random.nextInt(-1, 60));
                case 6 -> click(window);
                default -> {
                    if (random.nextInt(3) == 0) (random.nextBoolean() ? toClient("CONTAINER_CLOSE") : toServer("CONTAINER_CLOSE")).writeByte(window);
                }
            }
        }
    }

    private void click(final int window) {
        Types.ITEM1_8.write(toServer("CONTAINER_CLICK").writeByte(window).writeShort(random.nextInt(-1, 45)).writeByte(random.nextInt(3)).writeShort(random.nextInt(100)).writeByte(random.nextInt(7)), item());
    }

    private void inventory() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(5)) {
                case 0 -> {
                    final var items = new Item[any(List.of(46, 46, 45, 3))];
                    for (int j = 0; j < items.length; j++) if (random.nextInt(9) == 0) items[j] = item();
                    Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(0), items);
                }
                case 1 -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(any(List.of(0, -2, -2, -1))).writeShort(random.nextInt(-1, 47)), item());
                case 2 -> {
                    final var worn = toClient("SET_EQUIPPED_ITEM");
                    number(worn, any(List.of(player, SOMEONE, SOMEONE)), random.nextInt(6));
                    Types.ITEM1_8.write(worn, item());
                }
                case 3 -> Types.ITEM1_8.write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(random.nextInt(-1, 45)), item());
                default -> {
                    final var trades = toClient("CUSTOM_PAYLOAD");
                    final boolean isBook = random.nextInt(3) == 0;
                    Types.STRING.write(trades, isBook ? "MC|BOpen" : "MC|TrList");
                    if (isBook) {
                        number(trades, random.nextInt(2));
                        break;
                    }
                    final int count = random.nextInt(4);
                    trades.writeInt(3).writeByte(count);
                    for (int j = 0; j < count; j++) {
                        Types.ITEM1_8.write(trades, item());
                        Types.ITEM1_8.write(trades, item());
                        final boolean hasSecond = random.nextBoolean();
                        trades.writeBoolean(hasSecond);
                        if (hasSecond) Types.ITEM1_8.write(trades, item());
                        trades.writeBoolean(random.nextBoolean()).writeInt(1).writeInt(2);
                    }
                }
            }
        }
    }

    // Blocks

    private BlockPosition near() {
        return new BlockPosition(random.nextInt(-1, 2), random.nextInt(63, 65), random.nextInt(0, 2));
    }

    private int block() {
        return any(List.of(137, 137, 210, 210, 211, 211, random.nextInt(198, 213), 1, 26)) << 4 | random.nextInt(16);
    }

    private CompoundTag commandBlock() {
        return SNBT.deserializeCompoundTag("{" + any(List.of("", "auto:1b", "auto:0b", "auto:1")) + (random.nextInt(8) == 0 ? "" : ",Command:'" + any(COMMANDS) + "'").replaceFirst("^,", random.nextBoolean() ? ",TrackOutput:1b," : ",") + "}");
    }

    private void commandBlocks() {
        final int count = random.nextInt(1, 6);
        for (int i = 0; i < count; i++) {
            final var at = near();
            switch (random.nextInt(6)) {
                case 0, 1 -> {
                    final var packet = toClient("BLOCK_UPDATE");
                    Types.BLOCK_POSITION1_8.write(packet, at);
                    number(packet, block());
                    tile(at);
                }
                case 2 -> {
                    final var records = new BlockChangeRecord1_8[random.nextInt(4)];
                    for (int j = 0; j < records.length; j++) records[j] = new BlockChangeRecord1_8(random.nextInt(2), 64, random.nextInt(2), block());
                    Types.BLOCK_CHANGE_ARRAY.write(toClient("CHUNK_BLOCKS_UPDATE").writeInt(random.nextInt(-1, 1)).writeInt(0), records);
                }
                case 3 -> toClient("FORGET_LEVEL_CHUNK").writeInt(random.nextInt(-1, 1)).writeInt(0);
                case 4 -> edit();
                default -> tile(at);
            }
        }
    }

    private void tile(final BlockPosition at) {
        final var packet = toClient("BLOCK_ENTITY_DATA");
        Types.BLOCK_POSITION1_8.write(packet, at);
        final int action = any(List.of(2, 2, 2, 1, 3));
        packet.writeByte(action);
        Types.NAMED_COMPOUND_TAG.write(packet, action == 2 ? commandBlock() : SNBT.deserializeCompoundTag("{SpawnData:" + any(List.of("{id:'" + any(SPAWNED) + "'}", "{}", "{id:1}", "1")) + "}"));
    }

    private void edit() {
        final var packet = toServer("CUSTOM_PAYLOAD");
        switch (random.nextInt(3)) {
            case 0, 1 -> {
                Types.STRING.write(packet, "MC|AdvCdm");
                final int type = random.nextInt(3) == 0 ? 1 : 0;
                packet.writeByte(type).writeInt(1);
                if (type == 0) packet.writeInt(64).writeInt(1);
                Types.STRING.write(packet, any(COMMANDS));
                packet.writeBoolean(random.nextBoolean());
            }
            default -> {
                Types.STRING.write(packet, any(List.of("MC|BEdit", "MC|BSign")));
                final String pages = any(List.of("", ",pages:[]", ",pages:['\"a\"','{\"text\":\"b\",\"color\":\"red\"}','a']", ",pages:[1,2]", ",pages:['','null','{','{\"extra\":[]}','{\"text\":{}}','\"\"']", ",pages:[" + "'a',".repeat(50 + random.nextInt(2) * 50) + "'b']", ",pages:['" + "a".repeat(5000 + random.nextInt(2) * 100) + "']"));
                Types.ITEM1_8.write(packet, random.nextInt(12) == 0 ? null : new DataItem(any(List.of(386, 387)), (byte) 1, random.nextInt(8) == 0 ? null : SNBT.deserializeCompoundTag("{title:'a'" + pages + "}")));
            }
        }
    }

    private void chunk() {
        final int x = random.nextInt(-1, 1), z = 0;
        final boolean isWhole = random.nextInt(4) != 0;
        final var sections = new ChunkSection[16];
        final var tiles = new ArrayList<CompoundTag>();
        int mask = 0;
        for (int y = 3; y < random.nextInt(3, 6); y++) {
            final var section = sections[y] = new ChunkSectionImpl(true);
            mask |= 1 << y;
            final var blocks = section.palette(PaletteType.BLOCKS);
            blocks.addId(0);
            for (int i = random.nextInt(24); i > 0; i--) {
                final int blockX = random.nextInt(16), blockY = random.nextInt(16), blockZ = random.nextInt(16);
                blocks.setIdAt(blockX, blockY, blockZ, block());
                if (random.nextInt(3) == 0) continue;
                final var tag = commandBlock();
                if (random.nextInt(8) != 0) tag.putString("id", any(List.of("minecraft:command_block", "minecraft:mob_spawner", "minecraft:beacon", "minecraft:skull", "minecraft:flower_pot", "minecraft:banner", "Control", "a")));
                tag.putInt("x", (x << 4) + blockX);
                if (random.nextInt(12) != 0) tag.putInt("y", (y << 4) + blockY);
                tag.putInt("z", (z << 4) + blockZ);
                tiles.add(tag);
            }
            section.getLight().setBlockLight(new byte[ChunkSectionLight.LIGHT_LENGTH]);
            if (hasSky) section.getLight().setSkyLight(new byte[ChunkSectionLight.LIGHT_LENGTH]);
        }
        final int[] biomes = isWhole ? new int[256] : null;
        new ChunkType1_9_1(hasSky).write(toClient("LEVEL_CHUNK"), new BaseChunk(x, z, isWhole, false, mask, sections, biomes, tiles));
    }

    // Entities

    private ByteBuf object(final int id, final int type, final int data) {
        final var packet = toClient("ADD_ENTITY");
        number(packet, id);
        Types.UUID.write(packet, new UUID(1, id));
        return packet.writeByte(type).writeDouble(1.3).writeDouble(-2).writeDouble(3).writeByte(1).writeByte(2).writeInt(data).writeShort(1).writeShort(2).writeShort(3);
    }

    private void mob(final int id, final int type, final Object... data) {
        final var packet = toClient("ADD_MOB");
        number(packet, id);
        Types.UUID.write(packet, new UUID(1, id));
        packet.writeByte(type).writeDouble(1).writeDouble(2).writeDouble(3).writeByte(1).writeByte(2).writeByte(3).writeShort(0).writeShort(0).writeShort(0);
        data(packet, data);
    }

    private void more(final int id, final Object... data) {
        final var packet = toClient("SET_ENTITY_DATA");
        number(packet, id);
        data(packet, data);
    }

    /** Always an index and a value */
    private void data(final ByteBuf packet, final Object... data) {
        for (int i = 0; i < data.length; i += 2) {
            packet.writeByte((Integer) data[i]);
            switch (data[i + 1]) {
                case Byte it -> packet.writeByte(0).writeByte(it);
                case Integer it -> number(packet, 1, it);
                case Float it -> packet.writeByte(2).writeFloat(it);
                case String it -> Types.STRING.write(packet.writeByte(3), it);
                case JsonElement it -> Types.COMPONENT.write(packet.writeByte(4), it);
                case List<?> it -> Types.ITEM1_8.write(packet.writeByte(5), (Item) it.getFirst());
                case Boolean it -> packet.writeByte(6).writeBoolean(it);
                case float[] it -> packet.writeByte(7).writeFloat(it[0]).writeFloat(it[1]).writeFloat(it[2]);
                case UUID it -> Types.OPTIONAL_UUID.write(packet.writeByte(11), it.getLeastSignificantBits() == 0 ? null : it);
                case Short it -> number(packet, 12, it);
                // A place that isn't there
                case Optional<?> it -> packet.writeByte(9).writeBoolean(false);
                default -> throw new IllegalArgumentException();
            }
        }
        packet.writeByte(255);
    }

    private void someone() {
        final var packet = toClient("ADD_PLAYER");
        number(packet, SOMEONE);
        Types.UUID.write(packet, new UUID(1, SOMEONE));
        packet.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(1).writeByte(2);
        data(packet, 0, (byte) random.nextInt(4));
    }

    private void entities() {
        switch (random.nextInt(10)) {
            case 0, 1 -> potion();
            // Another entity takes the id of the player, who then enters again
            case 9 -> {
                mob(player, 95);
                final var login = toClient("LOGIN");
                login.writeInt(player).writeByte(0).writeByte(0).writeByte(1).writeByte(20);
                Types.STRING.write(login, "default");
                login.writeBoolean(false);
                more(player, 10, 1F, 11, 5, 12, (byte) 127);
            }
            case 2 -> {
                mob(SHULKER, 69, random.nextBoolean() ? new Object[]{2, any(List.of("", "a"))} : new Object[]{});
                more(SHULKER, 3, random.nextBoolean(), 11, (byte) 1);
                if (random.nextBoolean()) object(SHULKER + 20, 67, random.nextInt(2));
            }
            case 3 -> {
                object(WOLF + 60, 10, 6);
                more(WOLF + 60, 11, "a", 12, JsonParser.parseString(any(TEXTS)));
                object(STAND, 78, 0);
                more(STAND, 10, (byte) 5, 11, new float[]{1, 2, 3}, 12, new float[]{0, 0, -1}, 16, new float[]{1, 1, 1});
            }
            case 4 -> {
                mob(WOLF, any(List.of(95, 98)), 13, new UUID(1, random.nextInt(2)), 12, (byte) 4, 14, any(List.<Object>of(1F, 3)), 15, true, 16, 3);
                mob(WOLF + 10, 100, 15, any(List.<Object>of(Optional.empty(), new UUID(1, 0), new UUID(1, 2))));
                mob(WOLF + 20, 58, 11, (short) random.nextInt(4000), 12, true, 0, (byte) 1);
            }
            case 5 -> {
                someone();
                for (int i = random.nextInt(1, 4); i > 0; i--) more(any(List.of(SOMEONE, player)), any(List.<Object[]>of(new Object[]{5, (byte) 1}, new Object[]{5, (byte) 0}, new Object[]{0, (byte) 2}, new Object[]{0, (byte) 0, 5, (byte) 1}, new Object[]{12, (byte) 127, 10, 1F, 11, 5, 13, (byte) 1}, new Object[]{5, (byte) 2, 0, (byte) 0})));
            }
            case 6 -> {
                object(WOLF + 40, any(List.of(70, 70, 70, 2, 71, 10, 1, 60, 91, 3, 93)), any(List.of(1, 198, 1 | 3 << 12, 210 | 1 << 12, 0, 2)));
                more(WOLF + 40, any(List.<Object[]>of(new Object[]{5, Arrays.asList(item()), 6, 1}, new Object[]{5, List.of(new DataItem(441, (byte) 1, null)), 6, 1}, new Object[]{10, "a", 11, JsonParser.parseString(any(TEXTS))}, new Object[]{6, 3, 7, 1, 8, 2F})).clone());
            }
            case 7 -> ride();
            default -> attributes(any(List.of(player, SOMEONE)));
        }
    }

    private void potion() {
        object(POTION, 73, any(List.of(1, 1, 1, 0)));
        final int before = all.size();
        for (int i = random.nextInt(4); i > 0; i--) {
            switch (random.nextInt(4)) {
                case 0 -> {
                    final var packet = toClient("SET_ENTITY_MOTION");
                    number(packet, POTION);
                    packet.writeShort(4).writeShort(5).writeShort(6);
                }
                case 1 -> {
                    final var packet = toClient("TELEPORT_ENTITY");
                    number(packet, any(List.of(POTION, BOAT)));
                    packet.writeDouble(4).writeDouble(5).writeDouble(6).writeByte(7).writeByte(8).writeBoolean(true);
                }
                case 2 -> {
                    final var packet = toClient("REMOVE_ENTITIES");
                    Types.VAR_INT_ARRAY_PRIMITIVE.write(packet, new int[]{POTION});
                }
                default -> more(POTION, 0, (byte) 0);
            }
        }
        final var thrown = item();
        if (thrown != null) more(POTION, 5, List.of(thrown));
    }

    private void ride() {
        final boolean isBoat = random.nextInt(4) != 0;
        if (isBoat) object(BOAT, 1, 0);
        else mob(BOAT, 100);
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(8)) {
                case 6 -> toClient("MOVE_VEHICLE").writeDouble(4).writeDouble(5).writeDouble(6).writeFloat(90).writeFloat(-30);
                case 4 -> {
                    final var packet = toClient("TELEPORT_ENTITY");
                    number(packet, BOAT);
                    packet.writeDouble(4).writeDouble(5).writeDouble(6).writeByte(7).writeByte(8).writeBoolean(true);
                }
                case 0, 1 -> {
                    final var packet = toClient("SET_PASSENGERS");
                    number(packet, any(List.of(BOAT, BOAT, BOAT, SOMEONE)));
                    Types.VAR_INT_ARRAY_PRIMITIVE.write(packet, any(List.of(new int[]{player}, new int[]{SOMEONE, player}, new int[]{}, new int[]{SOMEONE})));
                }
                case 2 -> {
                    toServer("PLAYER_INPUT").writeFloat(any(List.of(0F, 1F, -1F))).writeFloat(any(List.of(0F, 0F, 1F))).writeByte(random.nextInt(4));
                    toServer("MOVE_PLAYER_STATUS_ONLY").writeBoolean(random.nextBoolean());
                }
                default -> {
                    final var packet = toClient(any(List.of("REMOVE_ENTITIES", "MOVE_ENTITY_POS", "MOVE_ENTITY_POS_ROT")));
                    if (packet.readableBytes() == 1 && all.getLast().packet().getByte(0) == ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, "REMOVE_ENTITIES").getId()) {
                        Types.VAR_INT_ARRAY_PRIMITIVE.write(packet, new int[]{any(List.of(BOAT, SOMEONE))});
                        break;
                    }
                    number(packet, BOAT);
                    for (int j = 0; j < 3; j++) packet.writeShort(any(List.of(0, 100, 50, -50, 32767, 32767, 32767, -32768, -32768, 20000, -20000, 16256, 16257, -16385)));
                    if (packet.getByte(0) != ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, "MOVE_ENTITY_POS").getId()) packet.writeByte(1).writeByte(2);
                    packet.writeBoolean(true);
                }
            }
        }
    }

    private void attributes(final int entity) {
        final var packet = toClient("UPDATE_ATTRIBUTES");
        number(packet, entity);
        final int count = random.nextInt(4);
        packet.writeInt(count);
        for (int i = 0; i < count; i++) {
            Types.STRING.write(packet, any(ATTRIBUTES));
            packet.writeDouble(any(List.of(4D, 1.6D, 1024D, 0D, 0.3D)));
            final int modifiers = random.nextInt(4);
            number(packet, modifiers);
            for (int j = 0; j < modifiers; j++) {
                Types.UUID.write(packet, new UUID(1, j));
                packet.writeDouble(any(List.of(-2.4D, 0.1D, 1D))).writeByte(random.nextInt(4));
            }
        }
    }

    // The player

    private void move() {
        final int kind = random.nextInt(4);
        final var packet = toServer(List.of("MOVE_PLAYER_STATUS_ONLY", "MOVE_PLAYER_POS", "MOVE_PLAYER_ROT", "MOVE_PLAYER_POS_ROT").get(kind));
        if (kind % 2 == 1) packet.writeDouble(random.nextInt(50) / 4D).writeDouble(64).writeDouble(random.nextInt(-9, 9) / 3D);
        if (kind > 1) packet.writeFloat(random.nextInt(-800, 800)).writeFloat(random.nextInt(-90, 90));
        packet.writeBoolean(random.nextBoolean());
    }

    private void teleport() {
        final double x = random.nextInt(9) / 3D;
        final float yaw = any(List.of(0F, 90F, 720F, -30F));
        for (int i = random.nextInt(1, 3); i > 0; i--) {
            final var packet = toClient("PLAYER_POSITION").writeDouble(x).writeDouble(64).writeDouble(2).writeFloat(yaw).writeFloat(10).writeByte(random.nextBoolean() ? 0 : random.nextInt(32));
            number(packet, random.nextInt(9));
        }
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            if (random.nextInt(4) == 0) move();
            else toServer("MOVE_PLAYER_POS_ROT").writeDouble(x).writeDouble(any(List.of(64D, 64.00000005D, 64.1D))).writeDouble(2).writeFloat(any(List.of(yaw % 360, yaw))).writeFloat(10).writeBoolean(false);
        }
        toServer("SWING");
        move();
    }

    private void asks() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(9)) {
                case 0 -> Types.STRING.write(toServer("CHAT"), any(List.of("/offhand", " /OffHand a", "a", "/off")));
                case 1, 2 -> edit();
                case 3 -> {
                    final var packet = toServer("INTERACT");
                    final int type = random.nextInt(4);
                    number(packet, SOMEONE, type);
                    if (type == 2) packet.writeFloat(1).writeFloat(2).writeFloat(3);
                }
                case 4 -> {
                    final var packet = toServer("USE_ITEM_ON");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    Types.ITEM1_8.write(packet.writeByte(random.nextInt(-1, 6)), item());
                    packet.writeByte(1).writeByte(2).writeByte(-3);
                }
                case 5 -> {
                    move();
                    number(toServer("PLAYER_COMMAND"), player, random.nextInt(8), random.nextInt(100));
                }
                case 6 -> {
                    final var packet = toServer("SIGN_UPDATE");
                    Types.BLOCK_POSITION1_8.write(packet, near());
                    for (int j = 0; j < 4; j++) text(packet);
                }
                case 7 -> {
                    final var packet = toServer("CLIENT_INFORMATION");
                    Types.STRING.write(packet, "a");
                    packet.writeByte(8).writeByte(random.nextInt(3)).writeBoolean(true).writeByte(random.nextInt(256));
                }
                default -> {
                    final var packet = toServer("COMMAND_SUGGESTION");
                    Types.STRING.write(packet, "/a");
                    Types.OPTIONAL_POSITION1_8.write(packet, random.nextBoolean() ? null : near());
                }
            }
        }
    }

    private void rest() {
        switch (random.nextInt(6)) {
            case 0 -> {
                final var sound = toClient("CUSTOM_SOUND");
                Types.STRING.write(sound, any(SOUNDS));
                number(sound, random.nextInt(10));
                sound.writeInt(8).writeInt(16).writeInt(24).writeFloat(1).writeByte(63);
            }
            case 1 -> {
                final var sound = toClient("SOUND");
                number(sound, random.nextInt(500), random.nextInt(10));
                sound.writeInt(8).writeInt(16).writeInt(24).writeFloat(1).writeByte(63);
            }
            case 2 -> {
                final var particle = toClient("LEVEL_PARTICLES");
                final int kind = any(List.of(random.nextInt(42, 46), random.nextInt(42, 46), random.nextInt(46, 50), 36, 37, 38, 1));
                particle.writeInt(kind).writeBoolean(false);
                for (int i = 0; i < 7; i++) particle.writeFloat(i);
                particle.writeInt(1);
                if (kind == 36) number(particle, any(List.of(1, 443)), 3);
                if (kind == 37 || kind == 38 || kind == 46) number(particle, random.nextInt(198, 213));
            }
            case 3 -> {
                final var event = toClient("LEVEL_EVENT").writeInt(any(List.of(2001, 2002, 2002, 2003, 1000, 1003, 1005, 1010, 1024, 1033, 3000, random.nextInt(1000, 1040))));
                Types.BLOCK_POSITION1_8.write(event, near());
                event.writeInt(any(List.of(210 | 1 << 12, 1, 8193, 16, 3 << 12 | 198, random.nextInt(-1, 40), 36))).writeBoolean(false);
            }
            case 4 -> {
                final var event = toClient("BLOCK_EVENT");
                Types.BLOCK_POSITION1_8.write(event, near());
                event.writeByte(random.nextInt(3)).writeByte(random.nextInt(6));
                number(event, any(List.of(33, 25, 54, 219, 234, 235)));
            }
            default -> {
                final var combat = toClient("PLAYER_COMBAT");
                final int kind = random.nextInt(4) == 0 ? random.nextInt(2) : 2;
                number(combat, kind);
                if (kind == 1) number(combat, 5);
                if (kind == 2) number(combat, any(List.of(player, player, SOMEONE)));
                if (kind != 0) combat.writeInt(3);
                if (kind == 2) text(combat);
            }
        }
    }

    // How it is written

    private void text(final ByteBuf packet) {
        Types.COMPONENT.write(packet, JsonParser.parseString(any(TEXTS)));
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
