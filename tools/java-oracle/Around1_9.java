import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockChangeRecord1_8;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.chunks.BaseChunk;
import com.viaversion.viaversion.api.minecraft.chunks.Chunk;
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
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.chunk.ChunkType1_9_1;
import com.viaversion.viaversion.api.type.types.chunk.ChunkType1_9_3;
import com.viaversion.viaversion.libs.gson.JsonArray;
import com.viaversion.viaversion.libs.gson.JsonObject;
import com.viaversion.viaversion.libs.gson.JsonParser;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** Packets that the steps between 1.9 and 1.12.2 change */
final class Around1_9 {
    private static final List<String> SHOWN = List.of("{id:35,Damage:14s,Count:1b,tag:{display:{Name:\"a\"}}}", "{id:\"minecraft:stone\",Damage:3s,Count:1b}", "{id:\"minecraft:diamond_sword\",Count:1b,tag:{ench:[{id:16s,lvl:3s}],Lore:[0:\"a\",1:\"b\"]}}",
        "{id:276s,Count:1b,tag:{AttributeModifiers:[{Amount:7.5d}],BlockEntityTag:{Items:[]}}}", "{", "a", "{Count:1b}", "{id:\"minecraft:concrete\",Damage:3s,Count:1b}", "{id:453s,Count:1b}");
    private static final List<String> MEANT = List.of("achievement.openInventory", "achievement.killWither", "achievement.fullBeacon", "stat.jump", "stat.mineBlock.minecraft.stone", "a", "");
    private static final List<String> TRANSLATED = List.of("chat.type.achievement", "chat.type.achievement.taken", "achievement.openInventory", "achievement.killWither", "tile.concretePowder.magenta.name", "item.apple.name", "stat.jump", "entity.llama.name",
        "tile.shulkerBoxWhite.name", "entity.EvocationIllager.name", "sleep.wokeUp", "key.advancements", "advancements.adventure.root.title", "a", "commands.locate.success", "entity.PolarBear.name", "tile.magma.name", "tile.structureBlock.name", "tile.bed.name");
    private static final List<String> LINES = List.of("\"\"", "{\"text\":\"a\"}", "\"a\"", "a", "", "null", "{", "{\"translate\":\"tile.concretePowder.magenta.name\"}", "{\"text\":\"\",\"extra\":[\"b\",{\"text\":\"c\",\"bold\":true}]}", "\"\u00a7cb\"", "[\"a\",\"b\"]", "{\"keybind\":\"key.jump\"}");
    private static final List<String> SOUNDS = List.of("block.enderchest.close", "minecraft:entity.parrot.ambient", "entity.experience_orb.touch", "block.shulker_box.open", "entity.llama.spit", "block.note.bell", "a", "", "entity.player.levelup",
        "entity.stray.ambient", "entity.husk.ambient", "entity.polar_bear.ambient", "block.enchantment_table.use", "entity.wither_skeleton.ambient", "entity.vex.charge", "item.totem.use", "ui.toast.in");
    private static final List<String> SPAWNED = List.of("Pig", "minecraft:pig", "Zombie", "PigZombie", "minecraft:zombie_pigman", "Skeleton", "minecraft:stray", "EntityHorse", "minecraft:llama", "PolarBear", "minecraft:parrot", "VillagerGolem", "a", "", "minecraft:a", "XPOrb", "minecraft:evocation_illager");
    private static final List<String> TILES = List.of("Chest", "minecraft:chest", "MobSpawner", "minecraft:mob_spawner", "Sign", "minecraft:sign", "FlowerPot", "Structure", "minecraft:shulker_box", "minecraft:bed", "Banner", "a", "EndGateway", "minecraft:command_block", "Control", "Beacon", "Skull", "UNKNOWN", "minecraft:beacon", "minecraft:skull", "minecraft:flower_pot", "minecraft:banner");
    private static final int HORSE = 208, SOMEONE = 209, OTHER = 210;

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final int player;
    private final boolean hasSky;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_9(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server, final int player, final boolean hasSky) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
        this.player = player;
        this.hasSky = hasSky;
    }

    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return server.olderThan(ProtocolVersion.v1_13) && server.newerThanOrEqualTo(ProtocolVersion.v1_9) && client.newerThanOrEqualTo(ProtocolVersion.v1_9);
    }

    private boolean isServer(final ProtocolVersion since) {
        return server.newerThanOrEqualTo(since);
    }

    private boolean isClient(final ProtocolVersion since) {
        return client.newerThanOrEqualTo(since);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(20)) {
            case 0 -> signs();
            case 1 -> chunk();
            case 2 -> sounds();
            case 3, 4 -> items();
            case 5, 6 -> horse();
            case 7, 8 -> texts();
            case 9, 19 -> events();
            case 10, 16, 17, 18 -> {
                if (random.nextInt(3) == 0) kinds();
                else entities();
            }
            case 11 -> blocks();
            case 12, 14, 15 -> asks();
            default -> rest();
        }
        return List.copyOf(all);
    }

    private BlockPosition near() {
        return new BlockPosition(random.nextInt(-2, 3), random.nextInt(62, 66), random.nextInt(-1, 3));
    }

    // Blocks

    /** One of the blocks that the version of the server is the first to have */
    private int fresh() {
        if (isServer(ProtocolVersion.v1_12)) return random.nextInt(235, 253);
        if (isServer(ProtocolVersion.v1_11)) return random.nextInt(218, 235);
        return isServer(ProtocolVersion.v1_10) ? random.nextInt(213, 218) : random.nextInt(198, 213);
    }

    private int block() {
        final int id = switch (random.nextInt(4)) {
            case 0 -> any(List.of(26, 52, 63, 68, 33, 29, 255, 217, 219, 234, 137));
            case 1, 2 -> fresh();
            default -> random.nextInt(256);
        };
        return id << 4 | random.nextInt(16);
    }

    /** What stands in a block, under its old or its new name */
    private CompoundTag tile(final BlockPosition at) {
        final var tag = SNBT.deserializeCompoundTag("{" + switch (random.nextInt(7)) {
            case 0, 1 -> "SpawnData:{" + any(List.of("", "id:'" + any(SPAWNED) + "'", "id:1")) + "},SpawnPotentials:[" + any(List.of("", "{Entity:{id:'Pig'},Weight:1}")) + "]";
            case 2 -> "EntityId:'" + any(SPAWNED) + "'";
            case 3 -> "color:" + random.nextInt(16);
            case 4 -> "Items:[],CustomName:'a'";
            default -> "";
        } + "}");
        if (random.nextInt(12) != 0) tag.putString("id", any(TILES));
        if (random.nextInt(4) == 0) for (int i = 1; i <= 4; i++) if (random.nextInt(8) != 0) tag.putString("Text" + i, any(LINES));
        tag.putInt("x", at.x());
        tag.putInt("y", at.y());
        tag.putInt("z", at.z());
        return tag;
    }

    private void signs() {
        if (!isServer(ProtocolVersion.v1_9_3) && random.nextBoolean()) {
            final var sign = toClient("UPDATE_SIGN");
            Types.BLOCK_POSITION1_8.write(sign, near());
            for (int i = 0; i < 4; i++) Types.COMPONENT.write(sign, text());
            return;
        }
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var packet = toClient("BLOCK_ENTITY_DATA");
            final var at = near();
            Types.BLOCK_POSITION1_8.write(packet, at);
            final int action = random.nextInt(3) == 0 ? 9 : random.nextInt(1, 12);
            packet.writeByte(action);
            final var tag = tile(at);
            if (action == 9) for (int j = 1; j <= 4; j++) if (random.nextInt(20) != 0) tag.putString("Text" + j, any(LINES));
            if (action == 1 && random.nextInt(8) != 0) tag.put("SpawnData", SNBT.deserializeCompoundTag("{id:'" + any(SPAWNED) + "'}"));
            Types.NAMED_COMPOUND_TAG.write(packet, tag);
        }
    }

    private void chunk() {
        final int x = random.nextInt(-2, 2), z = random.nextInt(-2, 2);
        final boolean isWhole = random.nextInt(3) != 0;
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
                if (random.nextInt(3) == 0) tiles.add(tile(new BlockPosition((x << 4) + blockX, (y << 4) + blockY, (z << 4) + blockZ)));
            }
            section.getLight().setBlockLight(new byte[ChunkSectionLight.LIGHT_LENGTH]);
            if (hasSky) section.getLight().setSkyLight(new byte[ChunkSectionLight.LIGHT_LENGTH]);
        }
        final int[] biomes = isWhole ? new int[256] : null;
        if (isWhole) for (int i = random.nextInt(5); i > 0; i--) biomes[random.nextInt(256)] = random.nextInt(256);
        final Chunk chunk = new BaseChunk(x, z, isWhole, false, mask, sections, biomes, tiles);
        (isServer(ProtocolVersion.v1_9_3) ? (Type<Chunk>) new ChunkType1_9_3(hasSky) : new ChunkType1_9_1(hasSky)).write(toClient("LEVEL_CHUNK"), chunk);
        if (random.nextInt(3) == 0) toClient("FORGET_LEVEL_CHUNK").writeInt(x).writeInt(z);
    }

    private void blocks() {
        switch (random.nextInt(5)) {
            case 0, 1 -> {
                final var packet = toClient("BLOCK_UPDATE");
                Types.BLOCK_POSITION1_8.write(packet, near());
                number(packet, block());
            }
            case 2 -> {
                final var packet = toClient("CHUNK_BLOCKS_UPDATE").writeInt(random.nextInt(-1, 1)).writeInt(0);
                final var records = new BlockChangeRecord1_8[random.nextInt(5)];
                for (int i = 0; i < records.length; i++) records[i] = new BlockChangeRecord1_8(random.nextInt(16), random.nextInt(256), random.nextInt(16), block());
                Types.BLOCK_CHANGE_ARRAY.write(packet, records);
            }
            case 3 -> {
                final var event = toClient("BLOCK_EVENT");
                Types.BLOCK_POSITION1_8.write(event, near());
                event.writeByte(random.nextInt(5)).writeByte(random.nextInt(6));
                number(event, any(List.of(33, 29, 25, 54, 219)));
            }
            default -> {
                final int kind = any(List.of(36, 37, 38, 46, 46, 47, 48, random.nextInt(50)));
                final var packet = toClient("LEVEL_PARTICLES").writeInt(kind).writeBoolean(false);
                for (int i = 0; i < 7; i++) packet.writeFloat(i);
                packet.writeInt(random.nextInt(3));
                if (kind == 36) number(packet, random.nextInt(3) == 0 ? any(List.of(1, 276, 449, 453)) : fresh(), random.nextInt(16));
                if (kind == 37 || kind == 38 || kind == 46) number(packet, block() >> 4 | random.nextInt(16) << 12);
            }
        }
    }

    // Sounds

    private void sounds() {
        final boolean hasName = random.nextInt(3) == 0;
        final var sound = toClient(hasName ? "CUSTOM_SOUND" : "SOUND");
        if (hasName) Types.STRING.write(sound, any(SOUNDS));
        else number(sound, random.nextInt(12) == 0 ? 196 : random.nextInt(560));
        number(sound, random.nextInt(10));
        sound.writeInt(8).writeInt(16).writeInt(24).writeFloat(1);
        if (isServer(ProtocolVersion.v1_10)) sound.writeFloat(any(List.of(1F, 0.5F, 1.3F, 2F)));
        else sound.writeByte(random.nextInt(256));
    }

    // Items

    private Item item() {
        final var tag = new CompoundTag();
        for (int i = random.nextInt(4); i > 0; i--) {
            tag.putAll(SNBT.deserializeCompoundTag(any(List.of(
                "{EntityTag:{" + any(List.of("", "id:'" + any(SPAWNED) + "'", "id:1")) + "}}",
                "{BlockEntityTag:{" + any(List.of("id:'" + any(TILES) + "'", "", "id:'MobSpawner',SpawnData:{id:'" + any(SPAWNED) + "'}", "SpawnData:{id:'Pig'}")) + "}}",
                "{" + any(List.of("ench", "StoredEnchantments")) + ":[" + any(List.of("", "{id:10s,lvl:1s}", "{id:71s,lvl:1s},{id:16s,lvl:3s}", "{id:16s,lvl:3s}", "{lvl:1s}", "{id:70s,lvl:2s}", "{id:10s,lvl:1s},{id:71s,lvl:3s}")) + "]}",
                "{display:{Lore:['a']}}", "{display:{Name:'\u00a7ca'}}", "{display:{}}", "{HideFlags:1}",
                "{a:[L;1l,2l],b:{c:[L;3l]},d:[I;1,2]}", "{a:[L;],b:{c:{d:[L;5l]}},e:1}", "{a:[{b:[L;1l]}]}",
                "{'Via|LongArrayTags':{a:[[1l,2l],[]],b:{c:[3l]}},b:1}", "{'Via|LongArrayTags':" + any(List.of("{}", "{a:[1l,2l]}", "{a:[{0:1l,1:2l}],b:{c:[1l]}}", "1")) + "}",
                "{a:[[L;1l],[L;2l,3l]]}", "{a:5,b:{e:1},c:[{f:1},{}],'Via|LongArrayTags':{a:[I;1,2],b:{c:[I;1,2,3]},c:{'0':{g:[I;5,6]},'5':{},'x':{}},d:[[I;1,2],[I;3,-4]]}}",
                "{'VV|Protocol1_10To1_11':" + any(List.of("3b", "-1b", "1", "'a'")) + "}", "{'VV|Protocol1_10To1_11':2b,a:1}", "{'VV|Protocol1_10To1_11|clearEnch':1b}", "{ench:[{id:0s,lvl:0s}],'VV|Protocol1_10To1_11|clearEnch':1b}",
                "{ench:[],'VB|Protocol1_11To1_10|ench':[{id:71s,lvl:1s}]}", "{Unbreakable:1b,Potion:'minecraft:healing'}"
            ))));
        }
        final int id = switch (random.nextInt(6)) {
            case 0 -> 383;
            case 1 -> any(List.of(166, 217, 255, 26, 355, 52, 373, 438, 441));
            case 2 -> random.nextInt(213, 256);
            case 3 -> random.nextInt(443, 456);
            case 4 -> any(List.of(276, 403, 2256, 1, 218, 234));
            default -> random.nextInt(460);
        };
        if (id == 383 && random.nextInt(4) != 0) tag.put("EntityTag", SNBT.deserializeCompoundTag("{id:'" + any(SPAWNED) + "'}"));
        return random.nextInt(10) == 0 ? null : new DataItem(id, (byte) random.nextInt(random.nextInt(6) == 0 ? -2 : 1, 65), (short) random.nextInt(16), tag.isEmpty() ? null : tag);
    }

    private void items() {
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            switch (random.nextInt(6)) {
                case 0 -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(0).writeShort(random.nextInt(-1, 40)), item());
                case 1 -> {
                    final var packet = toClient("CONTAINER_SET_CONTENT").writeByte(0);
                    final var items = new Item[random.nextInt(4)];
                    for (int j = 0; j < items.length; j++) items[j] = item();
                    Types.ITEM1_8_SHORT_ARRAY.write(packet, items);
                }
                case 2 -> {
                    final var packet = toClient("SET_EQUIPPED_ITEM");
                    number(packet, any(List.of(HORSE, SOMEONE, player)), random.nextInt(6));
                    Types.ITEM1_8.write(packet, item());
                }
                case 3 -> {
                    final var packet = toClient("CUSTOM_PAYLOAD");
                    Types.STRING.write(packet, any(List.of("MC|TrList", "MC|TrList", "MC|Brand")));
                    packet.writeInt(3);
                    final int count = random.nextInt(3);
                    packet.writeByte(count);
                    for (int j = 0; j < count; j++) {
                        Types.ITEM1_8.write(packet, item());
                        Types.ITEM1_8.write(packet, item());
                        final boolean hasSecond = random.nextBoolean();
                        packet.writeBoolean(hasSecond);
                        if (hasSecond) Types.ITEM1_8.write(packet, item());
                        packet.writeBoolean(random.nextBoolean()).writeInt(1).writeInt(2);
                    }
                }
                case 4 -> {
                    if (isClient(ProtocolVersion.v1_13)) break;
                    Types.ITEM1_8.write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(random.nextInt(-1, 40)), item());
                }
                default -> click();
            }
        }
    }

    private void click() {
        if (isClient(ProtocolVersion.v1_13)) return;
        final var packet = toServer("CONTAINER_CLICK").writeByte(random.nextInt(2)).writeShort(random.nextInt(random.nextInt(4) == 0 ? -999 : 0, 54)).writeByte(random.nextInt(3)).writeShort(random.nextInt(100));
        number(packet, random.nextInt(random.nextBoolean() ? 2 : 7));
        Types.ITEM1_8.write(packet, item());
    }

    // The window of something to ride

    /** A type of an entity as a mob, which has another number in front of 1.11 */
    private void mob(final int id, final int type, final Object... data) {
        final var packet = toClient("ADD_MOB");
        number(packet, id);
        Types.UUID.write(packet, new UUID(1, id));
        if (isServer(ProtocolVersion.v1_11)) number(packet, type);
        else packet.writeByte(type);
        packet.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(1).writeByte(2).writeByte(3).writeShort(0).writeShort(0).writeShort(0);
        data(packet, data);
    }

    /** Always an index and a value */
    private void data(final ByteBuf packet, final Object... data) {
        for (int i = 0; i < data.length; i += 2) {
            packet.writeByte((Integer) data[i]);
            switch (data[i + 1]) {
                case Byte it -> packet.writeByte(0).writeByte(it);
                case Integer it -> number(packet, 1, it);
                case Boolean it -> packet.writeByte(6).writeBoolean(it);
                case String it -> Types.STRING.write(packet.writeByte(3), it);
                case CompoundTag it -> Types.NAMED_COMPOUND_TAG.write(packet.writeByte(13), it);
                case Item it -> Types.ITEM1_8.write(packet.writeByte(5), it);
                default -> throw new IllegalArgumentException();
            }
        }
        packet.writeByte(255);
    }

    private void more(final int id, final Object... data) {
        final var packet = toClient("SET_ENTITY_DATA");
        number(packet, id);
        data(packet, data);
    }

    private void horse() {
        final boolean isNew = isServer(ProtocolVersion.v1_11);
        final byte flags = (byte) random.nextInt(128);
        if (isNew) {
            final int type = any(List.of(103, 103, 103, 31, 32, 100, 28, 29));
            mob(HORSE, type, 13, flags);
            if (type == 103 && random.nextInt(8) != 0) more(HORSE, 15, random.nextInt(4) != 0, 16, random.nextInt(random.nextInt(8) == 0 ? -1 : 1, 6), 17, random.nextInt(-1, 16), 18, random.nextInt(4));
            else if ((type == 31 || type == 32) && random.nextBoolean()) more(HORSE, 15, random.nextBoolean());
            else if (type == 100) more(HORSE, 14, 3, 16, random.nextInt(4));
            if (random.nextBoolean()) more(HORSE, 13, flags);
        } else {
            final int before = isServer(ProtocolVersion.v1_10) ? 13 : 12;
            mob(HORSE, 100, before, flags, before + 1, random.nextInt(6), before + 2, 3);
        }
        for (int i = random.nextInt(1, 3); i > 0; i--) {
            final var open = toClient("OPEN_SCREEN").writeByte(random.nextInt(1, 3));
            final boolean isHorse = random.nextInt(6) != 0;
            Types.STRING.write(open, isHorse ? "EntityHorse" : any(List.of("minecraft:shulker_box", "minecraft:chest", "minecraft:container")));
            Types.COMPONENT.write(open, text());
            open.writeByte(any(List.of(17, 2, 5, 27)));
            if (isHorse) open.writeInt(random.nextInt(10) == 0 ? OTHER + 9 : HORSE);
            for (int j = random.nextInt(4); j > 0; j--) {
                switch (random.nextInt(3)) {
                    case 0 -> {
                        final var items = new Item[any(List.of(0, 2, 5, 38, 53))];
                        for (int k = 0; k < items.length; k++) items[k] = random.nextInt(6) == 0 ? item() : random.nextInt(3) == 0 ? new DataItem(1 + k, (byte) 1, null) : null;
                        Types.ITEM1_8_SHORT_ARRAY.write(toClient("CONTAINER_SET_CONTENT").writeByte(1), items);
                    }
                    case 1 -> Types.ITEM1_8.write(toClient("CONTAINER_SET_SLOT").writeByte(1).writeShort(random.nextInt(-1, 54)), item());
                    default -> click();
                }
            }
            switch (random.nextInt(4)) {
                case 0 -> toClient("CONTAINER_CLOSE").writeByte(1);
                case 1 -> {
                    if (!isClient(ProtocolVersion.v1_13)) toServer("CONTAINER_CLOSE").writeByte(1);
                }
                default -> {
                }
            }
        }
    }

    // Texts

    private JsonObject text() {
        if (random.nextInt(8) == 0) return JsonParser.parseString("{\"translate\":\"chat.type.achievement\",\"with\":[\"a\",{\"translate\":\"" + any(TRANSLATED) + "\",\"hoverEvent\":{\"action\":\"show_achievement\",\"value\":\"" + any(MEANT) + "\"}}]}").getAsJsonObject();
        final var text = new JsonObject();
        switch (random.nextInt(4)) {
            case 0 -> text.addProperty("text", any(List.of("a", "", "\u00a7cb")));
            case 1 -> text.addProperty("keybind", any(List.of("key.jump", "key.advancements", "a")));
            default -> {
                text.addProperty("translate", any(TRANSLATED));
                if (random.nextBoolean()) {
                    final var with = new JsonArray();
                    with.add("a");
                    if (random.nextBoolean()) with.add(text());
                    text.add("with", with);
                }
            }
        }
        if (random.nextInt(4) == 0) {
            final var extra = new JsonArray();
            for (int i = random.nextInt(3); i > 0; i--) extra.add(text());
            text.add("extra", extra);
        }
        if (random.nextInt(3) == 0) {
            final var event = new JsonObject();
            final String action = any(List.of("show_achievement", "show_achievement", "show_item", "show_item", "show_text", "show_entity"));
            event.addProperty("action", action);
            switch (action) {
                case "show_achievement" -> event.addProperty("value", any(MEANT));
                case "show_item" -> {
                    if (random.nextInt(5) == 0) {
                        final var value = new JsonObject();
                        value.addProperty("text", any(SHOWN));
                        event.add("value", value);
                    } else event.addProperty("value", any(SHOWN));
                }
                case "show_entity" -> event.addProperty("value", "{id:\"00000000-0000-0001-0000-000000000001\",type:\"" + any(SPAWNED) + "\",name:\"a\"}");
                default -> event.addProperty("value", "a");
            }
            text.add("hoverEvent", event);
        }
        if (random.nextInt(5) == 0) text.addProperty("color", "red");
        return text;
    }

    private void texts() {
        switch (random.nextInt(4)) {
            case 0, 1 -> {
                final var chat = toClient("CHAT");
                if (random.nextInt(8) == 0) {
                    final var array = new JsonArray();
                    array.add("a");
                    array.add(text());
                    Types.COMPONENT.write(chat, array);
                } else Types.COMPONENT.write(chat, text());
                chat.writeByte(random.nextInt(3));
            }
            case 2 -> {
                final var titles = toClient("SET_TITLES");
                final int action = random.nextInt(isServer(ProtocolVersion.v1_11) ? 6 : 5), texts = isServer(ProtocolVersion.v1_11) ? 3 : 2;
                number(titles, action);
                if (action < texts) Types.COMPONENT.write(titles, random.nextInt(8) == 0 ? JsonParser.parseString("\"\"") : text());
                else if (action == texts) titles.writeInt(1).writeInt(2).writeInt(3);
            }
            default -> {
                if (random.nextBoolean()) {
                    final var boss = toClient("BOSS_EVENT");
                    Types.UUID.write(boss, new UUID(1, 1));
                    number(boss, 0);
                    Types.COMPONENT.write(boss, text());
                    boss.writeFloat(1);
                    number(boss, 1, 2);
                    boss.writeByte(1);
                } else {
                    final var list = toClient("TAB_LIST");
                    Types.COMPONENT.write(list, text());
                    Types.COMPONENT.write(list, text());
                }
            }
        }
    }

    // Entities

    private void events() {
        switch (random.nextInt(3)) {
            case 0 -> toClient("ENTITY_EVENT").writeInt(any(List.of(player, SOMEONE))).writeByte(random.nextInt(3) == 0 ? random.nextInt(48) : 35);
            default -> {
                final var event = toClient("LEVEL_EVENT").writeInt(any(List.of(2002, 2002, 2007, 2007, 2001, 1010, 3000)));
                Types.BLOCK_POSITION1_8.write(event, near());
                event.writeInt(any(List.of(random.nextInt(37), random.nextInt(37), random.nextInt(20, 38), 16460101, 3694022, 0x385dc6, 8356754, 11101546, 16262179, 0, -1))).writeBoolean(random.nextBoolean());
            }
        }
    }

    private CompoundTag bird() {
        return SNBT.deserializeCompoundTag(any(List.of("{}", "{id:'minecraft:parrot'}", "{id:'parrot'}", "{id:'minecraft:zombie_villager'}", "{id:''}", "{id:'a__b'}", "{id:1}", "{a:1}")));
    }

    private void entities() {
        switch (random.nextInt(6)) {
            case 0 -> {
                if (!isServer(ProtocolVersion.v1_12)) return;
                for (int i = random.nextInt(1, 6); i > 0; i--) more(any(List.of(player, player, player, SOMEONE)), random.nextInt(15, 17), bird());
            }
            case 1 -> {
                if (!isServer(ProtocolVersion.v1_12)) return;
                mob(SOMEONE, 105, 13, (byte) random.nextInt(8));
                for (int i = random.nextInt(4); i > 0; i--) more(SOMEONE, any(List.of(13, 13, 13, 12, 15)), (byte) random.nextInt(8));
            }
            case 2, 5 -> {
                final var object = toClient("ADD_ENTITY");
                number(object, SOMEONE);
                Types.UUID.write(object, new UUID(1, SOMEONE));
                final int kind = any(List.of(70, 70, 70, 70, 70, 68, 79, 10, 3, 2, 78, 71));
                object.writeByte(kind).writeDouble(1).writeDouble(2).writeDouble(3).writeByte(0).writeByte(0);
                object.writeInt(kind == 70 ? block() >> 4 | random.nextInt(16) << 12 : random.nextInt(4)).writeShort(1).writeShort(2).writeShort(3);
            }
            case 3 -> {
                final var packet = toClient("UPDATE_ATTRIBUTES");
                number(packet, any(List.of(player, SOMEONE)));
                final int count = random.nextInt(4);
                packet.writeInt(count);
                for (int i = 0; i < count; i++) {
                    Types.STRING.write(packet, any(List.of("generic.flyingSpeed", "generic.maxHealth", "generic.flyingSpeed", "a")));
                    packet.writeDouble(i);
                    final int changes = random.nextInt(3);
                    number(packet, changes);
                    for (int j = 0; j < changes; j++) {
                        Types.UUID.write(packet, new UUID(1, j));
                        packet.writeDouble(j).writeByte(random.nextInt(3));
                    }
                }
            }
            default -> {
                final var packet = toClient("ADD_PLAYER");
                number(packet, SOMEONE);
                Types.UUID.write(packet, new UUID(1, SOMEONE));
                packet.writeDouble(1).writeDouble(2).writeDouble(3).writeByte(0).writeByte(0);
                if (isServer(ProtocolVersion.v1_12) && random.nextBoolean()) data(packet, 0, (byte) 1, 15, bird());
                else data(packet, 0, (byte) 1);
            }
        }
    }

    /** Those that were one kind of entity with a number before 1.11, and what hangs on a fishing rod */
    private void kinds() {
        if (random.nextInt(3) == 0) {
            final var hook = toClient("ADD_ENTITY");
            number(hook, SOMEONE);
            Types.UUID.write(hook, new UUID(1, SOMEONE));
            hook.writeByte(90).writeDouble(1).writeDouble(2).writeDouble(3).writeByte(0).writeByte(0).writeInt(player).writeShort(random.nextInt(-32768, 32768)).writeShort(1000).writeShort(-1000);
            for (int i = random.nextInt(3); i > 0; i--) {
                final var moves = toClient("SET_ENTITY_MOTION");
                number(moves, i == 1 ? SOMEONE : OTHER);
                moves.writeShort(random.nextInt(-32768, 32768)).writeShort(700).writeShort(-700);
            }
            return;
        }
        final int from = isServer(ProtocolVersion.v1_10) ? 12 : 11;
        final Runnable[] all = {
            () -> mob(SOMEONE, 68, from, (byte) random.nextInt(8)), () -> mob(SOMEONE, 51, from, random.nextInt(4)), () -> mob(SOMEONE, 54, from, true, from + 1, random.nextInt(8)),
            () -> mob(SOMEONE, 100, from + 2, random.nextInt(6)), () -> mob(SOMEONE, 54, from + 1, true), () -> mob(SOMEONE, any(List.of(51, 54, 68, 100, 120, 69, 67)))
        };
        // Since 1.11 the numbers of their data are others
        if (isServer(ProtocolVersion.v1_11)) mob(SOMEONE, any(List.of(120, 120, 4, 5, 6, 23, 27, 28, 29, 30, 34, 35, 36, 51, 54, 68, 100, 103, 69)));
        else all[random.nextInt(all.length)].run();
        if (random.nextBoolean()) more(SOMEONE, from, (byte) 2);
        if (random.nextBoolean()) more(SOMEONE, 13, random.nextInt(7));
    }

    // The rest

    private void asks() {
        if (isClient(ProtocolVersion.v1_13)) return;
        switch (random.nextInt(9)) {
            case 0 -> Types.STRING.write(toServer("CHAT"), any(List.of("a", "a".repeat(100), "b".repeat(99) + " c", "a".repeat(256), "\u00e4".repeat(120), " ".repeat(110))));
            case 1 -> {
                final var settings = toServer("CLIENT_INFORMATION");
                Types.STRING.write(settings, any(List.of("en_us", "en_US", "a", "a_long_lang", "another_long_one", "")));
                settings.writeByte(8);
                number(settings, 0);
                settings.writeBoolean(true).writeByte(127);
                number(settings, 1);
            }
            case 2 -> {
                final var use = toServer("USE_ITEM_ON");
                Types.BLOCK_POSITION1_8.write(use, near());
                number(use, random.nextInt(6), random.nextInt(2));
                for (int i = 0; i < 3; i++) {
                    if (isClient(ProtocolVersion.v1_11)) use.writeFloat(any(List.of(0F, 1F, 0.5F, 0.99F, -1F, 17F, Float.NaN)));
                    else use.writeByte(random.nextInt(256));
                }
            }
            case 3 -> {
                final var hash = toClient("RESOURCE_PACK");
                Types.STRING.write(hash, "http://a");
                Types.STRING.write(hash, "b");
                if (random.nextInt(4) == 0) {
                    Types.STRING.write(toClient("RESOURCE_PACK"), "http://b");
                    Types.STRING.write(all.getLast().packet(), "c");
                }
                for (int i = random.nextInt(3); i > 0; i--) status();
            }
            case 4 -> status();
            case 5 -> {
                // Asked and answered, or only one of them
                final long id = any(List.of(5L, 1L << 33, -1L, 7L));
                if (random.nextInt(4) != 0) keepAlive(toClient("KEEP_ALIVE"), isServer(ProtocolVersion.v1_12_2), id);
                if (random.nextInt(4) != 0) keepAlive(toServer("KEEP_ALIVE"), isClient(ProtocolVersion.v1_12_2), random.nextInt(4) == 0 ? 7 : isClient(ProtocolVersion.v1_12_2) ? id : Long.hashCode(id));
            }
            case 6 -> number(toServer("CLIENT_COMMAND"), random.nextInt(3));
            case 7 -> {
                if (!isClient(ProtocolVersion.v1_12)) return;
                switch (random.nextInt(3)) {
                    case 0 -> number(toServer("RECIPE_BOOK_UPDATE"), 0);
                    case 1 -> number(toServer("SEEN_ADVANCEMENTS"), 1);
                    default -> toServer(isClient(ProtocolVersion.v1_12_1) ? "PLACE_RECIPE" : "CRAFTING_RECIPE_PLACEMENT").writeByte(1).writeShort(0);
                }
            }
            default -> click();
        }
    }

    private static void keepAlive(final ByteBuf packet, final boolean isLong, final long id) {
        if (isLong) packet.writeLong(id);
        else number(packet, (int) id);
    }

    private void status() {
        final var status = toServer("RESOURCE_PACK");
        if (!isClient(ProtocolVersion.v1_10)) Types.STRING.write(status, "b");
        number(status, random.nextInt(4));
    }

    private void rest() {
        switch (random.nextInt(4)) {
            case 0 -> {
                final var map = toClient("MAP_ITEM_DATA");
                number(map, 1);
                map.writeByte(1).writeBoolean(true);
                final int count = random.nextInt(3);
                number(map, count);
                for (int i = 0; i < count; i++) map.writeByte(random.nextInt(256)).writeByte(1).writeByte(2);
                final int columns = random.nextInt(3) * 2;
                map.writeByte(columns);
                if (columns == 0) return;
                map.writeByte(4).writeByte(1).writeByte(2);
                final var colors = new byte[columns * 4];
                for (int i = 0; i < colors.length; i++) colors[i] = (byte) random.nextInt(random.nextBoolean() ? 256 : 208);
                number(map, colors.length);
                map.writeBytes(colors);
            }
            case 1 -> {
                if (!isServer(ProtocolVersion.v1_12)) return;
                if (random.nextBoolean()) {
                    final var tab = toClient("SELECT_ADVANCEMENTS_TAB");
                    Types.OPTIONAL_STRING.write(tab, "a:b");
                } else {
                    final var recipes = toClient("RECIPE");
                    number(recipes, 1);
                    recipes.writeBoolean(true).writeBoolean(false);
                    number(recipes, 1, 5);
                }
            }
            case 2 -> {
                final var ids = toClient("REMOVE_ENTITIES");
                number(ids, 2, any(List.of(HORSE, SOMEONE)), OTHER);
            }
            default -> {
                final var stats = toClient("AWARD_STATS");
                number(stats, 2);
                for (final String it : List.of("achievement.openInventory", "stat.jump")) {
                    Types.STRING.write(stats, it);
                    number(stats, 1);
                }
            }
        }
    }

    private static void number(final ByteBuf packet, final int... numbers) {
        for (final int it : numbers) Types.VAR_INT.writePrimitive(packet, it);
    }

    private <T> T any(final List<T> all) {
        return all.get(random.nextInt(all.size()));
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
