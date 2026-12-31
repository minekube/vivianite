import com.viaversion.nbt.stringified.SNBT;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockChangeRecord1_8;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.chunks.BaseChunk;
import com.viaversion.viaversion.api.minecraft.chunks.Chunk;
import com.viaversion.viaversion.api.minecraft.chunks.ChunkSection;
import com.viaversion.viaversion.api.minecraft.chunks.ChunkSectionImpl;
import com.viaversion.viaversion.api.minecraft.chunks.PaletteType;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.chunk.ChunkType1_13;
import com.viaversion.viaversion.api.type.types.chunk.ChunkType1_9_3;
import com.viaversion.viaversion.libs.gson.JsonParser;
import com.viaversion.viaversion.protocols.v1_12_2to1_13.Protocol1_12_2To1_13;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** Packets that the steps around 1.13 change: blocks and items with their new names, and what was a channel before */
final class Around1_13 {
    private static final List<String> NAMES = List.of("minecraft:chest", "furnace", "a", "");
    /** With a color at the end, only of colors, and without any */
    private static final List<String> OLD_TEXTS = List.of("a", "", "\u00a7c", "\u00a7a\u00a7l", "\u00a7cRed \u00a7lbold", "\u00a7", "\u00a7k\u00a7o", "\u00a7r\u00a7m", "a\u00a7r", "\u00a7fa very long name of a team\u00a72");
    private static final List<String> TEXTS = List.of("{\"text\":\"a\"}", "{\"text\":\"\"}", "{\"text\":\"a very long name of some team\",\"color\":\"red\"}", "\"\u00a7cb\"",
        "{\"translate\":\"tile.stone.stone.name\"}", "{\"translate\":\"item.apple.name\",\"with\":[{\"translate\":\"entity.Zombie.name\"},\"a\"]}", "{\"translate\":\"block.minecraft.stone\"}",
        "{\"text\":\"a\",\"bold\":true,\"extra\":[{\"text\":\"b\",\"color\":\"gold\"}]}", "{\"translate\":\"chat.type.text\",\"with\":[\"a\",\"b\"]}", "[\"a\",{\"keybind\":\"key.jump\"}]");
    private static final List<String> SHOWN = List.of("{id:\\\"minecraft:stone\\\",Damage:3s,Count:1b}", "{id:\\\"minecraft:wool\\\",Damage:14s,Count:1b,tag:{display:{Name:\\\"a\\\"}}}",
        "{id:\\\"minecraft:diamond_sword\\\",Damage:7s,Count:1b,tag:{ench:[{id:16s,lvl:3s}]}}", "{id:\\\"minecraft:spawn_egg\\\",Count:1b,tag:{EntityTag:{id:\\\"minecraft:pig\\\"}}}",
        "{id:\\\"a:b\\\",Count:1b}", "{", "a", "{Count:1b}", "{id:\\\"minecraft:white_wool\\\",Count:1b,tag:{Damage:3}}", "{id:1s,Count:1b,Damage:0s}");
    private static final List<String> SOUNDS = List.of("entity.player.levelup", "minecraft:entity.endermen.scream", "block.note.harp", "entity.zombie.hurt", "music.game", "a", "a:b", "entity.enderman.scream", "block.note_block.harp", "ambient.underwater.loop", "item.trident.hit");
    private static final List<String> FLOWERS = List.of("minecraft:sapling", "red_flower", "minecraft:tallgrass", "yellow_flower", "minecraft:cactus", "minecraft:air", "a", "minecraft:deadbush", "brown_mushroom");
    private static final int ME = 109, CLOUD = 111;
    /** The number that {@link FixedRandom} gives, which the step takes for its question */
    private static final int ASKED = FixedRandom.nextInt(null);

    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    /** Whether the server or the client is still from before 1.13 */
    private final boolean isOld, isOldClient;
    private final boolean hasSky;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_13(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server, final boolean hasSky) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
        this.isOld = Around1_14.isBefore1_13(server);
        this.isOldClient = Around1_14.isBefore1_13(client);
        this.hasSky = hasSky;
    }

    /** Whether the step between them is there, and the server is near it */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return Around1_14.isBefore1_13(client) != Around1_14.isBefore1_13(server) && server.olderThan(ProtocolVersion.v1_14) && server.newerThanOrEqualTo(ProtocolVersion.v1_9);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(17)) {
            case 0, 1, 2 -> blocks();
            case 3 -> chunk();
            case 4, 5 -> channel();
            case 6, 7 -> asks();
            case 8, 9 -> items();
            case 10 -> particles();
            case 11 -> cloud();
            case 12 -> board();
            case 13 -> completes();
            case 14 -> sounds();
            case 15 -> texts();
            default -> rest();
        }
        return List.copyOf(all);
    }

    // Blocks

    private BlockPosition near() {
        return new BlockPosition(random.nextInt(-2, 3), random.nextInt(62, 66), random.nextInt(-1, 3));
    }

    /** One of those that are more than their number, or that change with those beside them */
    private int block() {
        if (random.nextInt(6) == 0) return random.nextInt(isOld ? 256 << 4 : 8598);
        if (isOld) {
            final int id = any(List.of(140, 26, 176, 177, 144, 144, 85, 102, 53, 55, 54, 146, 64, 132, 139, 106, 104, 175, 2, 78, 199, 107, 51, 25, 1, 0, 52, 137, 160));
            return id << 4 | (id == 177 || id == 54 ? random.nextInt(2, 6) : id == 144 ? random.nextInt(1, 6) : random.nextInt(16));
        }
        return switch (random.nextInt(8)) {
            case 0 -> random.nextInt(249, 1004);
            case 1, 2 -> random.nextInt(5265, 5287);
            case 3 -> random.nextInt(6854, 7174);
            case 4 -> random.nextInt(5447, 5567);
            case 5 -> random.nextInt(1028, 1111);
            case 6 -> random.nextBoolean() ? 1647 : random.nextInt(5635, 5651);
            default -> random.nextInt(249, 749);
        };
    }

    private void set(final BlockPosition at, final int block) {
        final var packet = toClient("BLOCK_UPDATE");
        Types.BLOCK_POSITION1_8.write(packet, at);
        number(packet, block);
    }

    private void blocks() {
        for (int i = random.nextInt(1, 8); i > 0; i--) {
            final var at = near();
            switch (random.nextInt(12)) {
                case 0, 1, 2 -> {
                    final int block = block();
                    set(at, block);
                    if (random.nextInt(3) != 0) entity(at, block);
                    if (random.nextInt(3) == 0) set(at, block);
                }
                case 3, 4 -> set(at, block());
                case 5 -> {
                    final var packet = toClient("CHUNK_BLOCKS_UPDATE").writeInt(random.nextInt(-1, 1)).writeInt(0);
                    final var records = new BlockChangeRecord1_8[random.nextInt(5)];
                    for (int j = 0; j < records.length; j++) records[j] = new BlockChangeRecord1_8(random.nextInt(3), random.nextInt(62, 66), random.nextInt(3), block());
                    Types.BLOCK_CHANGE_ARRAY.write(packet, records);
                }
                case 6 -> entity(at, block());
                case 7 -> {
                    final int kind = isOld ? any(List.of(25, 33, 29, 54, 146, 130, 138, 52, 209, 219, 234, 1)) : any(List.of(73, 73, 99, 92, 142, 305, 249, 257, 140, 472, 483, 498, 1));
                    if (!isOld && kind == 73) set(at, random.nextInt(249, 749));
                    final var event = toClient("BLOCK_EVENT");
                    Types.BLOCK_POSITION1_8.write(event, at);
                    event.writeByte(random.nextInt(5)).writeByte(random.nextInt(25));
                    number(event, kind);
                }
                case 8 -> {
                    final var boom = toClient("EXPLODE").writeFloat(at.x()).writeFloat(at.y()).writeFloat(at.z()).writeFloat(3);
                    final int count = random.nextInt(random.nextInt(12) == 0 ? -1 : 0, 4);
                    boom.writeInt(count);
                    for (int j = 0; j < count * 3; j++) boom.writeByte(random.nextInt(-2, 3));
                    boom.writeFloat(1).writeFloat(2).writeFloat(3);
                }
                case 9 -> chunk();
                case 10 -> {
                    if (random.nextInt(4) == 0) toClient("FORGET_LEVEL_CHUNK").writeInt(random.nextInt(-1, 1)).writeInt(random.nextInt(-1, 1));
                }
                default -> {
                    if (client.newerThanOrEqualTo(ProtocolVersion.v1_14)) break;
                    if (random.nextBoolean()) {
                        final var use = toServer("USE_ITEM_ON");
                        Types.BLOCK_POSITION1_8.write(use, at);
                        number(use, random.nextInt(6), 0);
                        use.writeFloat(0).writeFloat(1).writeFloat(0);
                    } else {
                        final var action = toServer("PLAYER_ACTION");
                        number(action, random.nextInt(3));
                        Types.BLOCK_POSITION1_8.write(action, at);
                        action.writeByte(1);
                    }
                    if (random.nextBoolean()) set(at, block());
                }
            }
        }
    }

    private void entity(final BlockPosition at, final int block) {
        final var packet = toClient("BLOCK_ENTITY_DATA");
        Types.BLOCK_POSITION1_8.write(packet, at);
        packet.writeByte(random.nextInt(4) == 0 ? 5 : random.nextInt(12));
        Types.NAMED_COMPOUND_TAG.write(packet, tag(at, block));
    }

    private CompoundTag tag(final BlockPosition at, final int block) {
        String kind = isOld ? switch (block >> 4) {
            case 140 -> "flower_pot";
            case 26 -> "bed";
            case 176, 177 -> "banner";
            case 144 -> "skull";
            case 52 -> "mob_spawner";
            case 137 -> "command_block";
            default -> "chest";
        } : block >= 748 && block < 1004 ? "bed" : block >= 5265 && block < 5287 ? "flower_pot" : block >= 6854 && block < 7174 ? "banner" : block >= 5447 && block < 5567 ? "skull" : block >= 1028 && block < 1111 ? "piston" : "mob_spawner";
        if (random.nextInt(8) == 0) kind = any(List.of("flower_pot", "bed", "banner", "skull", "mob_spawner", "command_block", "piston", "hopper", "a", "furnace"));
        final var tag = SNBT.deserializeCompoundTag(switch (kind) {
            case "flower_pot" -> random.nextInt(6) == 0 ? "{}" : "{Item:" + (random.nextBoolean() ? "'" + any(FLOWERS) + "'" : any(List.of("6", "38", "31", "81b", "0", "1000"))) + ",Data:" + random.nextInt(4) + "}";
            case "bed" -> random.nextInt(4) == 0 ? "{}" : "{color:" + random.nextInt(16) + "}";
            case "banner" -> "{" + (random.nextInt(4) == 0 ? "" : "Base:" + random.nextInt(16) + ",") + "CustomName:" + name() + ",Patterns:[" + patterns() + "]}";
            case "skull" -> random.nextInt(4) == 0 ? "{}" : "{SkullType:" + random.nextInt(6) + "b,Rot:" + random.nextInt(18) + "b}";
            case "mob_spawner" -> "{SpawnData:{" + any(List.of("", "id:'minecraft:zombie_pigman'", "id:'a'", "id:'minecraft:evocation_illager'", "id:'minecraft:evoker'", "id:'minecraft:pig'", "id:1")) + "}}";
            case "command_block" -> "{CustomName:" + name() + any(List.of("", ",LastOutput:'{\"translate\":\"tile.stone.stone.name\"}'", ",LastOutput:'a'")) + "}";
            case "piston" -> "{blockState:{" + any(List.of("", "Name:'minecraft:stone'", "Name:'minecraft:piston',Properties:{extended:'false',facing:'north'}", "Name:'minecraft:sticky_piston',Properties:{facing:'up',extended:'true'}",
                "Name:'minecraft:sticky_piston',Properties:{extended:'true',facing:'up'}", "Name:'minecraft:piston_head',Properties:{facing:'down',short:'false',type:'normal'}", "Name:'minecraft:oak_log',Properties:{axis:'y'}", "Name:'sticky_piston',Properties:{extended:'true',facing:'up'}", "Name:'moving_piston',Properties:{type:'normal',facing:'down'}", "Name:'piston',Properties:{extended:'false',facing:'north'}")) + "}}";
            default -> "{CustomName:" + name() + "}";
        });
        if (random.nextInt(20) != 0) tag.putString("id", (isOld || random.nextInt(4) != 0 ? "minecraft:" : "") + kind);
        tag.putInt("x", at.x());
        tag.putInt("y", at.y());
        tag.putInt("z", at.z());
        return tag;
    }

    private String name() {
        return isOld ? any(List.of("'\u00a7ca'", "'a'", "1", "''")) : any(List.of("'{\"text\":\"a\"}'", "'{\"translate\":\"block.minecraft.stone\",\"color\":\"red\"}'", "''"));
    }

    private String patterns() {
        return any(List.of("", "{Pattern:'bs',Color:4}", "{Pattern:'bs',Color:4},{Color:0},{Pattern:'a'}"));
    }

    /** Few blocks beside each other, some with their block entity */
    private void chunk() {
        final int x = random.nextInt(-1, 1), z = random.nextInt(-1, 1);
        final boolean isWhole = random.nextInt(3) != 0;
        final var sections = new ChunkSection[16];
        final var entities = new ArrayList<CompoundTag>();
        for (int y = 3; y < random.nextInt(4, 6); y++) {
            final var section = sections[y] = new ChunkSectionImpl(true);
            final var blocks = section.palette(PaletteType.BLOCKS);
            blocks.addId(0);
            for (int i = random.nextInt(30); i > 0; i--) {
                final int blockX = random.nextInt(4) == 0 ? 15 : random.nextInt(3), blockY = random.nextInt(4) == 0 ? 0 : random.nextInt(13, 16), blockZ = random.nextInt(4) == 0 ? 15 : random.nextInt(3), block = block();
                blocks.setIdAt(blockX, blockY, blockZ, block);
                if (random.nextInt(3) == 0) entities.add(tag(new BlockPosition((x << 4) + blockX, (y << 4) + blockY, (z << 4) + blockZ), block));
            }
            section.getLight().setBlockLight(new byte[com.viaversion.viaversion.api.minecraft.chunks.ChunkSectionLight.LIGHT_LENGTH]);
            if (hasSky) section.getLight().setSkyLight(new byte[com.viaversion.viaversion.api.minecraft.chunks.ChunkSectionLight.LIGHT_LENGTH]);
        }
        final int[] biomes = isWhole ? new int[256] : null;
        if (isWhole) for (int i = random.nextInt(5); i > 0; i--) biomes[random.nextInt(256)] = random.nextInt(isOld ? 256 : 60);
        final Chunk chunk = new BaseChunk(x, z, isWhole, false, 0, sections, biomes, entities);
        int mask = 0;
        for (int i = 0; i < 16; i++) if (sections[i] != null) mask |= 1 << i;
        chunk.setBitmask(mask);
        (isOld ? (Type<Chunk>) new ChunkType1_9_3(hasSky) : new ChunkType1_13(hasSky)).write(toClient("LEVEL_CHUNK"), chunk);
    }

    // Channels

    private void bytes(final ByteBuf packet, final String text) {
        packet.writeBytes(text.getBytes(StandardCharsets.UTF_8));
    }

    private static final List<String> OLD_CHANNELS = List.of("MC|Brand", "MC|BOpen", "MC|DebugPath", "BungeeCord", "bungeecord:main", "FML|HS", "FML|MP", "a", "a:b", "A B", "REGISTER", "UNREGISTER", "REGISTER", "WDL|INIT", "minecraft:brand");
    private static final List<String> NEW_CHANNELS = List.of("minecraft:brand", "minecraft:book_open", "bungeecord:main", "minecraft:register", "minecraft:unregister", "minecraft:register", "fml:hs", "a", "a:b", "A B", "a:very_long_name_of_a_channel", "wdl:init", "MC|Brand", "minecraft:debug/paths");

    /** What a plugin says about its channel */
    private void about(final ByteBuf packet, final boolean isOldSide) {
        final var channels = isOldSide ? OLD_CHANNELS : NEW_CHANNELS;
        Types.STRING.write(packet, any(channels));
        final var them = new ArrayList<String>();
        for (int i = random.nextInt(4); i > 0; i--) them.add(any(channels));
        bytes(packet, random.nextInt(4) == 0 ? "" : String.join("\0", them));
    }

    private void channel() {
        if (random.nextInt(3) == 0) {
            if (client.olderThan(ProtocolVersion.v1_20_2)) about(toServer("CUSTOM_PAYLOAD"), isOldClient);
            return;
        }
        final var packet = toClient("CUSTOM_PAYLOAD");
        if (isOld && random.nextBoolean()) {
            Types.STRING.write(packet, "MC|StopSound");
            Types.STRING.write(packet, any(List.of("", "master", "MUSIC", "record", "weather", "block", "hostile", "neutral", "player", "ambient", "voice", "a")));
            Types.STRING.write(packet, random.nextInt(3) == 0 ? "" : any(SOUNDS));
        } else if (random.nextInt(3) == 0) {
            Types.STRING.write(packet, isOld ? "MC|TrList" : "minecraft:trader_list");
            packet.writeInt(3);
            final int count = random.nextInt(3);
            packet.writeByte(count);
            for (int i = 0; i < count; i++) {
                write(packet, item(isOld), isOld);
                write(packet, item(isOld), isOld);
                final boolean hasSecond = random.nextBoolean();
                packet.writeBoolean(hasSecond);
                if (hasSecond) write(packet, item(isOld), isOld);
                packet.writeBoolean(random.nextBoolean()).writeInt(1).writeInt(2);
            }
        } else {
            about(packet, isOld);
        }
    }

    /** What the client asks for: channels before 1.13, and packets since then */
    private void asks() {
        if (isOldClient) oldAsks();
        else if (client.olderThan(ProtocolVersion.v1_14)) newAsks();
        else channel();
    }

    private void flags(final ByteBuf packet, final int count) {
        for (int i = 0; i < count; i++) packet.writeBoolean(random.nextBoolean());
    }

    private void oldAsks() {
        final var packet = toServer("CUSTOM_PAYLOAD");
        final String channel = any(List.of("MC|BSign", "MC|BEdit", "MC|ItemName", "MC|AdvCmd", "MC|AutoCmd", "MC|Struct", "MC|Beacon", "MC|TrSel", "MC|PickItem"));
        Types.STRING.write(packet, channel);
        switch (channel) {
            case "MC|BSign", "MC|BEdit" -> write(packet, item(true), true);
            case "MC|ItemName" -> Types.STRING.write(packet, any(NAMES));
            case "MC|AdvCmd" -> {
                packet.writeByte(random.nextInt(3)).writeInt(5);
                Types.STRING.write(packet, "say a");
                flags(packet, 1);
            }
            case "MC|AutoCmd" -> {
                packet.writeInt(1).writeInt(random.nextInt(70000)).writeInt(-3);
                Types.STRING.write(packet, "say a");
                flags(packet, 1);
                Types.STRING.write(packet, any(List.of("SEQUENCE", "AUTO", "REDSTONE", "a")));
                flags(packet, 2);
            }
            case "MC|Struct" -> {
                packet.writeInt(1).writeInt(2).writeInt(-3).writeByte(random.nextInt(5));
                Types.STRING.write(packet, any(List.of("SAVE", "LOAD", "CORNER", "DATA", "NONE", "LEFT_RIGHT", "CLOCKWISE_90", "CLOCKWISE_180")));
                Types.STRING.write(packet, "name");
                for (int i = 0; i < 6; i++) packet.writeInt(random.nextInt(-300, 300));
                Types.STRING.write(packet, any(List.of("NONE", "LEFT_RIGHT", "FRONT_BACK")));
                Types.STRING.write(packet, any(List.of("NONE", "CLOCKWISE_90", "CLOCKWISE_180")));
                Types.STRING.write(packet, "data");
                flags(packet, 3);
                packet.writeFloat(1);
                Types.VAR_LONG.writePrimitive(packet, random.nextLong());
            }
            case "MC|Beacon" -> packet.writeInt(1).writeInt(2);
            case "MC|TrSel" -> packet.writeInt(1);
            default -> number(packet, 5);
        }
    }

    private void newAsks() {
        final String name = any(List.of("EDIT_BOOK", "PICK_ITEM", "PLACE_RECIPE", "RECIPE_BOOK_UPDATE", "RENAME_ITEM", "SELECT_TRADE", "SET_BEACON", "SET_COMMAND_BLOCK", "SET_COMMAND_MINECART", "SET_STRUCTURE_BLOCK"));
        final var packet = toServer(name);
        final String recipe = any(List.of("viaversion:legacy/5", "viaversion:legacy/a", "minecraft:stone", "minecraft:a_long_name"));
        switch (name) {
            case "EDIT_BOOK" -> {
                write(packet, item(false), false);
                flags(packet, 1);
                if (client.newerThan(ProtocolVersion.v1_13)) number(packet, 0);
            }
            case "PLACE_RECIPE" -> {
                packet.writeByte(1);
                Types.STRING.write(packet, recipe);
                flags(packet, 1);
            }
            case "RECIPE_BOOK_UPDATE" -> {
                final int kind = random.nextInt(2);
                number(packet, kind);
                if (kind == 0) Types.STRING.write(packet, recipe);
                else flags(packet, 4);
            }
            case "RENAME_ITEM" -> Types.STRING.write(packet, "a");
            case "SET_BEACON" -> number(packet, 1, 2);
            case "SET_COMMAND_BLOCK" -> {
                Types.BLOCK_POSITION1_8.write(packet, near());
                Types.STRING.write(packet, "say a");
                number(packet, random.nextInt(3));
                packet.writeByte(random.nextInt(8));
            }
            case "SET_COMMAND_MINECART" -> {
                number(packet, 5);
                Types.STRING.write(packet, "say a");
                flags(packet, 1);
            }
            case "SET_STRUCTURE_BLOCK" -> {
                Types.BLOCK_POSITION1_8.write(packet, near());
                number(packet, random.nextInt(4), random.nextInt(4));
                Types.STRING.write(packet, "name");
                for (int i = 0; i < 6; i++) packet.writeByte(random.nextInt(-32, 33));
                number(packet, random.nextInt(3), random.nextInt(4));
                Types.STRING.write(packet, "data");
                packet.writeFloat(1);
                Types.VAR_LONG.writePrimitive(packet, random.nextLong());
                packet.writeByte(random.nextInt(8));
            }
            default -> number(packet, 1);
        }
    }

    // Items

    /** An item with its number and its damage, as it is before 1.13, or with the number that this became */
    private DataItem numbered(final boolean isOldSide, final int id, final int data, final CompoundTag tag) {
        if (isOldSide) return new DataItem(id, (byte) 1, (short) data, tag);
        final int raw = Protocol1_12_2To1_13.MAPPINGS.getItemMappings().getNewId(id << 4 | data & 15);
        return new DataItem(raw < 0 ? 1 : raw, (byte) 1, tag);
    }

    private Item item(final boolean isOldSide) {
        final String forward = "VV|Protocol1_12_2To1_13", back = "VB|Protocol1_13To1_12_2|2";
        final var tag = new CompoundTag();
        for (int i = random.nextInt(4); i > 0; i--) {
            tag.putAll(SNBT.deserializeCompoundTag(any(List.of(
                isOldSide ? "{ench:[" + numbers() + "]}" : "{Enchantments:[" + enchantments() + "]}",
                isOldSide ? "{ench:[" + numbers() + "],'" + back + "|DummyEnchant':0b,HideFlags:1}" : "{Enchantments:[" + enchantments() + "],HideFlags:" + random.nextInt(4) + "}",
                isOldSide ? "{ench:[{id:0s,lvl:0s}],'" + back + "|OldHideFlags':" + any(List.of("2", "2b")) + ",'" + back + "|Enchantments':[" + enchantments() + "]}" : "{Enchantments:[" + enchantments() + "],display:{Lore:[" + any(List.of("", "'a'", "'a','b'")) + "]}}",
                isOldSide ? "{ench:[],display:{Lore:['a']},'" + back + "|" + any(List.of("OldLore':['b']", "DummyLore':0b")) + "}" : "{Damage:3}",
                isOldSide ? "{ench:[],'" + back + "|" + any(List.of("OldLore':['b']", "DummyLore':0b")) + "}" : "{Damage:3,'" + forward + "':" + (17 << 16 | 2) + "}",
                isOldSide ? "{StoredEnchantments:[" + numbers() + "]}" : "{StoredEnchantments:[" + enchantments() + "]}",
                "{" + any(List.of("CanPlaceOn", "CanDestroy")) + ":[" + any(List.of("", "'minecraft:stone'", "'1','35','999'", "1", "'minecraft:wool','LOG','a'", "'minecraft:white_wool','oak_log','a:b'")) + "]}",
                "{CanPlaceOn:['minecraft:stone'],'" + (isOldSide ? back : forward) + "|CanPlaceOn':['minecraft:wool'],CanDestroy:['a'],'" + (isOldSide ? back : forward) + "|CanDestroy':['b']}",
                "{display:{Name:" + (isOldSide ? "'\u00a7ca'" : "'{\"text\":\"a\",\"color\":\"red\"}'") + "}}",
                "{display:{Name:'a','" + (isOldSide ? back : forward) + "|Name':'b'}}",
                "{display:{Name:'{\"text\":\"a\"}',color:5}}", "{display:{Name:'" + any(List.of("null", "{", "")) + "'}}",
                "{EntityTag:{" + any(List.of("", "id:'minecraft:pig'", "id:'minecraft:pig',a:1", "id:'a'", "id:'minecraft:zombie_pigman'")) + "}}",
                "{BlockEntityTag:{" + any(List.of("", "Base:3,")) + "Patterns:[" + (random.nextInt(8) == 0 ? "{a:1}" : "{Pattern:'bs',Color:4}") + "]}}",
                "{map:" + any(List.of("5", "40000", "-1")) + "}", "{Unbreakable:1b}",
                "{'" + (isOldSide ? back : forward) + "':" + any(List.of("5", "700", "-1", "65536", "1114114", "25100288")) + "}",
                "{'" + (isOldSide ? forward : back) + "':" + any(List.of("5", "65539", "1114114")) + "}"
            ))));
        }
        final var given = tag.isEmpty() ? null : tag;
        return switch (random.nextInt(10)) {
            case 0 -> null;
            case 1, 2 -> isOldSide ? new DataItem(random.nextInt(454), (byte) 1, (short) random.nextInt(16), given) : new DataItem(random.nextInt(790), (byte) 1, given);
            case 3 -> isOldSide ? new DataItem(any(List.of(900, 31, 31, 162, 2267, 160)), (byte) 1, (short) random.nextInt(16), given) : new DataItem(any(List.of(362, 789, 700)), (byte) 1, given);
            case 4 -> {
                if (random.nextBoolean()) tag.put("EntityTag", SNBT.deserializeCompoundTag("{" + any(List.of("", "id:'minecraft:pig'", "id:'minecraft:pig',a:1", "id:'a'")) + "}"));
                yield numbered(isOldSide, 383, 0, tag.isEmpty() ? null : tag);
            }
            case 5 -> numbered(isOldSide, 425, random.nextInt(16), given);
            case 6 -> numbered(isOldSide, 442, isOldSide ? random.nextInt(300) : 0, given);
            case 7 -> numbered(isOldSide, 358, isOldSide ? random.nextInt(300) : 0, given);
            case 8 -> numbered(isOldSide, 403, 0, given);
            default -> numbered(isOldSide, any(List.of(276, 229, 311, 1, 35)), isOldSide ? random.nextInt(16) : 0, given);
        };
    }

    private String numbers() {
        return any(List.of("", "{id:0s,lvl:0s}", "{id:16s,lvl:3s}", "{id:16s,lvl:3s},{id:0s,lvl:0s},{id:100s,lvl:1s}", "{lvl:1s}", "{id:200}"));
    }

    private String enchantments() {
        return any(List.of("", "{id:'minecraft:sharpness',lvl:3s}", "{id:'minecraft:loyalty',lvl:3s},{id:'minecraft:mending',lvl:70000}", "{id:'viaversion:legacy/100',lvl:0s}", "{id:'a:someThing',lvl:15s},{id:'minecraft:riptide',lvl:1s}",
            "{id:'viaversion:legacy/9',lvl:1s},{lvl:1s},{id:'',lvl:1s},{id:'sharpness',lvl:2s},{id:'knockback'}", "{id:'minecraft:protection',lvl:0s}"));
    }

    /** Only one of the sides is old */
    private void write(final ByteBuf packet, final Item item, final boolean isOldSide) {
        (isOldSide ? Types.ITEM1_8 : Around1_14.item(isOld ? client : server)).write(packet, item);
    }

    private void items() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(5)) {
                case 0, 1 -> {
                    if (client.newerThanOrEqualTo(ProtocolVersion.v1_14)) break;
                    write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(random.nextInt(-1, 40)), item(isOldClient), isOldClient);
                }
                case 2 -> {
                    if (client.newerThanOrEqualTo(ProtocolVersion.v1_14)) break;
                    final var click = toServer("CONTAINER_CLICK").writeByte(0).writeShort(1).writeByte(0).writeShort(3);
                    number(click, 0);
                    write(click, item(isOldClient), isOldClient);
                }
                default -> write(toClient("CONTAINER_SET_SLOT").writeByte(0).writeShort(random.nextInt(-1, 40)), item(isOld), isOld);
            }
        }
    }

    // Particles

    private void particles() {
        final var packet = toClient("LEVEL_PARTICLES");
        final int kind = isOld ? any(List.of(30, 30, 36, 37, 38, 46, 46, 28, 40, random.nextInt(52), 1)) : any(List.of(3, 20, 11, 11, 27, random.nextInt(52)));
        packet.writeInt(kind).writeBoolean(false);
        for (int i = 0; i < 6; i++) packet.writeFloat(any(List.of(0F, 1F, 0.5F, -1F)));
        packet.writeFloat(any(List.of(0F, 1F, 2F))).writeInt(random.nextInt(2));
        if (isOld) {
            if (kind == 36) number(packet, any(List.of(1, 35, 276, 358)), random.nextInt(16));
            if (kind == 37 || kind == 38 || kind == 46) number(packet, any(List.of(1, 160, 35, 0)) | random.nextInt(16) << 12);
        } else {
            particle(packet, kind);
        }
    }

    private void particle(final ByteBuf packet, final int kind) {
        if (kind == 27) write(packet, item(false), false);
        if (kind == 3 || kind == 20) number(packet, any(List.of(0, 1, 3, 1500, 8000)));
        if (kind == 11) packet.writeFloat(random.nextInt(2)).writeFloat(0).writeFloat(0.5F).writeFloat(1);
    }

    /** Its particle was three numbers before */
    private void cloud() {
        final var spawn = toClient("ADD_ENTITY");
        number(spawn, CLOUD);
        Types.UUID.write(spawn, new UUID(1, CLOUD));
        spawn.writeByte(3).writeDouble(1).writeDouble(2).writeDouble(3).writeByte(0).writeByte(0).writeInt(0).writeShort(0).writeShort(0).writeShort(0);
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var data = toClient("SET_ENTITY_DATA");
            number(data, CLOUD);
            if (isOld) {
                final int kind = any(List.of(36, 37, 46, 30, random.nextInt(50)));
                final int from = random.nextInt(9, 11);
                for (int j = from; j < random.nextInt(from + 1, 13); j++) {
                    data.writeByte(j);
                    number(data, 1, j == 9 ? kind : j == 10 ? any(List.of(1, 160, 35, 276)) : random.nextInt(4));
                }
            } else {
                final int kind = any(List.of(3, 3, 20, 11, 27, random.nextInt(50)));
                data.writeByte(9);
                number(data, 15, kind);
                particle(data, kind);
            }
            data.writeByte(255);
        }
    }

    // The rest

    private void legacyOr(final ByteBuf packet) {
        if (isOld) Types.STRING.write(packet, any(OLD_TEXTS));
        else Types.COMPONENT.write(packet, JsonParser.parseString(any(TEXTS)));
    }

    private void board() {
        switch (random.nextInt(4)) {
            case 0 -> {
                final var packet = toClient("SET_OBJECTIVE");
                Types.STRING.write(packet, "a");
                final int mode = random.nextInt(3);
                packet.writeByte(mode);
                if (mode == 1) return;
                legacyOr(packet);
                if (isOld) Types.STRING.write(packet, random.nextBoolean() ? "integer" : "hearts");
                else number(packet, random.nextInt(2));
            }
            case 1 -> {
                final var packet = toClient("SET_SCORE");
                Types.STRING.write(packet, any(OLD_TEXTS));
                final int action = random.nextInt(2);
                packet.writeByte(action);
                Types.STRING.write(packet, "a");
                if (action == 0) number(packet, 5);
            }
            case 2 -> players();
            default -> {
                final var packet = toClient("SET_PLAYER_TEAM");
                Types.STRING.write(packet, "a");
                final int action = random.nextInt(5);
                packet.writeByte(action);
                if (action == 0 || action == 2) {
                    legacyOr(packet);
                    if (isOld) for (int i = 0; i < 2; i++) legacyOr(packet);
                    packet.writeByte(3);
                    Types.STRING.write(packet, "always");
                    Types.STRING.write(packet, "never");
                    if (isOld) packet.writeByte(any(List.of(-1, -1, 0, 7, 15)));
                    else number(packet, any(List.of(21, 21, 0, 5, 15, 16)));
                    if (!isOld) for (int i = 0; i < 2; i++) legacyOr(packet);
                }
                if (action != 1 && action != 2) Types.STRING_ARRAY.write(packet, new String[] {any(OLD_TEXTS), "b"});
            }
        }
    }

    private void players() {
        final var packet = toClient("PLAYER_INFO");
        final int action = random.nextInt(5);
        final int count = random.nextInt(1, 4);
        number(packet, action, count);
        for (int i = 0; i < count; i++) {
            Types.UUID.write(packet, new UUID(1, i));
            if (action == 0) {
                Types.STRING.write(packet, any(List.of("a", "Abc", "abd", "\u00a7a", "b")));
                number(packet, 0);
            }
            if (action < 3) number(packet, 0);
            if (action == 0) number(packet, 5);
            if (action == 0 || action == 3) Types.OPTIONAL_COMPONENT.write(packet, random.nextBoolean() ? null : JsonParser.parseString(any(TEXTS)));
        }
    }

    /** A question for the end of a command, and the answer */
    private void completes() {
        if (!isOldClient) {
            if (client.newerThanOrEqualTo(ProtocolVersion.v1_19)) return;
            final var asks = toServer("COMMAND_SUGGESTION");
            number(asks, 7);
            Types.STRING.write(asks, any(List.of("give", "give a", "", "a b ", "/a")));
            final var answer = toClient("COMMAND_SUGGESTIONS");
            Types.STRING_ARRAY.write(answer, random.nextBoolean() ? new String[] {"/give", "a"} : new String[0]);
            return;
        }
        if (random.nextBoolean()) players();
        if (random.nextBoolean()) commands();
        final String asked = any(List.of("/give", "/give a", "a", "ab", "", "/", "a b", "/G", "x y", "give"));
        final var asks = toServer("COMMAND_SUGGESTION");
        Types.STRING.write(asks, asked);
        asks.writeBoolean(random.nextInt(4) == 0);
        final boolean hasPosition = random.nextBoolean();
        asks.writeBoolean(hasPosition);
        if (hasPosition) Types.BLOCK_POSITION1_8.write(asks, near());
        final String sent = asked.startsWith("/") ? asked.substring(1) : asked;
        final var answer = toClient("COMMAND_SUGGESTIONS");
        final int start = sent.lastIndexOf(' ') + 1 + (random.nextInt(8) == 0 ? 1 : 0);
        number(answer, random.nextInt(8) == 0 ? 3 : ASKED, start, sent.length() - sent.lastIndexOf(' ') - 1 + (random.nextInt(8) == 0 ? 1 : 0));
        final int count = random.nextInt(3);
        number(answer, count);
        for (int i = 0; i < count; i++) {
            Types.STRING.write(answer, "give");
            Types.OPTIONAL_COMPONENT.write(answer, random.nextBoolean() ? null : JsonParser.parseString(any(TEXTS)));
        }
    }

    private void commands() {
        final var packet = toClient("COMMANDS");
        number(packet, 6);
        packet.writeByte(0);
        number(packet, 3, 1, 2, 5);
        for (final String name : List.of("give", "Go")) {
            packet.writeByte(name.equals("Go") ? 9 : 5);
            number(packet, 0);
            if (name.equals("Go")) number(packet, 1);
            Types.STRING.write(packet, name);
        }
        packet.writeByte(6 | (random.nextBoolean() ? 16 : 0));
        final boolean asks = (packet.getByte(packet.writerIndex() - 1) & 16) != 0;
        number(packet, 0);
        Types.STRING.write(packet, "number");
        Types.STRING.write(packet, "brigadier:integer");
        packet.writeByte(3).writeInt(1).writeInt(5);
        if (asks) Types.STRING.write(packet, "minecraft:ask_server");
        packet.writeByte(6);
        number(packet, 0);
        Types.STRING.write(packet, "text");
        Types.STRING.write(packet, "brigadier:string");
        number(packet, 1);
        packet.writeByte(5);
        number(packet, 0);
        Types.STRING.write(packet, "late");
        number(packet, 0);
    }

    private void sounds() {
        final var sound = toClient("CUSTOM_SOUND");
        Types.STRING.write(sound, any(SOUNDS));
        number(sound, random.nextInt(10));
        sound.writeInt(1).writeInt(2).writeInt(3).writeFloat(1).writeFloat(1);
    }

    private void texts() {
        final var chat = toClient("CHAT");
        final String text = random.nextInt(3) == 0 ? any(TEXTS)
            : "{\"translate\":\"" + any(List.of("tile.stone.stone.name", "block.minecraft.stone", "a")) + "\",\"hoverEvent\":{\"action\":\"" + any(List.of("show_item", "show_item", "show_text")) + "\",\"value\":" + any(List.of("\"" + any(SHOWN) + "\"", "[{\"text\":\"" + any(SHOWN) + "\"}]")) + "}}";
        Types.COMPONENT.write(chat, JsonParser.parseString(text));
        chat.writeByte(random.nextInt(3));
    }

    private void rest() {
        switch (random.nextInt(9)) {
            case 8 -> {
                if (server.newerThanOrEqualTo(ProtocolVersion.v1_12)) advancements();
            }
            case 0 -> {
                final var painting = toClient("ADD_PAINTING");
                number(painting, ME);
                Types.UUID.write(painting, new UUID(1, ME));
                if (isOld) Types.STRING.write(painting, any(List.of("Kebab", "SkullAndRoses", "BurningSkull", "a")));
                else number(painting, random.nextInt(27));
                Types.BLOCK_POSITION1_8.write(painting, near());
                painting.writeByte(1);
            }
            case 1 -> {
                if (!isOld) return;
                final var stats = toClient("AWARD_STATS");
                final int count = random.nextInt(5);
                number(stats, count);
                for (int i = 0; i < count; i++) {
                    Types.STRING.write(stats, any(List.of("stat.jump", "stat.leaveGame", "stat.mineBlock.minecraft.stone", "stat.craftItem.minecraft.stick", "stat.useItem.minecraft.stick", "stat.breakItem.minecraft.bow",
                        "stat.pickup.minecraft.stone", "stat.drop.minecraft.stone", "stat.killEntity.Zombie", "stat.entityKilledBy.Zombie", "achievement.openInventory", "a", "stat.a.b.c")));
                    number(stats, i);
                }
            }
            case 2 -> {
                if (!isOld || server.olderThan(ProtocolVersion.v1_12)) return;
                final var recipes = toClient("RECIPE");
                final int action = random.nextInt(3);
                number(recipes, action);
                flags(recipes, 2);
                for (int i = 0; i < (action == 0 ? 2 : 1); i++) number(recipes, 2, 5, 700);
            }
            case 3 -> {
                final var map = toClient("MAP_ITEM_DATA");
                number(map, 1);
                map.writeByte(1).writeBoolean(true);
                final int count = random.nextInt(5);
                number(map, count);
                for (int i = 0; i < count; i++) {
                    if (isOld) {
                        map.writeByte(random.nextInt(256)).writeByte(1).writeByte(2);
                    } else {
                        number(map, random.nextInt(27));
                        map.writeByte(1).writeByte(2).writeByte(random.nextInt(-1, 17));
                        Types.OPTIONAL_COMPONENT.write(map, random.nextBoolean() ? null : JsonParser.parseString(any(TEXTS)));
                    }
                }
                map.writeByte(0);
            }
            case 4 -> {
                final var cooldown = toClient("COOLDOWN");
                number(cooldown, isOld ? any(List.of(383, 368, 35, 276, 900)) : random.nextInt(790), 20);
            }
            case 5 -> {
                final var event = toClient("LEVEL_EVENT");
                final int kind = any(List.of(1010, 1010, 2001, 2001, 2000, 1));
                event.writeInt(kind);
                Types.BLOCK_POSITION1_8.write(event, near());
                event.writeInt(kind == 1010 ? isOld ? any(List.of(2256, 2267, 0)) : random.nextInt(790) : isOld ? random.nextInt(256) | random.nextInt(16) << 12 : random.nextInt(8598)).writeBoolean(false);
            }
            case 6 -> {
                if (isOld) return;
                final var stop = toClient("STOP_SOUND");
                final int flags = random.nextInt(4);
                stop.writeByte(flags);
                if ((flags & 1) != 0) number(stop, random.nextInt(10));
                if ((flags & 2) != 0) Types.STRING.write(stop, any(SOUNDS));
            }
            default -> {
                if (server.olderThan(ProtocolVersion.v1_12_1)) return;
                final var ghost = toClient("PLACE_GHOST_RECIPE").writeByte(1);
                if (isOld) number(ghost, 5);
                else Types.STRING.write(ghost, "minecraft:a");
            }
        }
    }

    private void advancements() {
        final var packet = toClient("UPDATE_ADVANCEMENTS").writeBoolean(random.nextBoolean());
        final int count = random.nextInt(1, 3);
        number(packet, count);
        for (int i = 0; i < count; i++) {
            Types.STRING.write(packet, "a:" + i);
            Types.OPTIONAL_STRING.write(packet, i == 0 ? null : "a:0");
            final boolean isShown = random.nextInt(4) != 0;
            packet.writeBoolean(isShown);
            if (isShown) {
                for (int j = 0; j < 2; j++) Types.COMPONENT.write(packet, JsonParser.parseString(any(TEXTS)));
                write(packet, item(isOld), isOld);
                number(packet, 1);
                final int flags = random.nextInt(8);
                packet.writeInt(flags);
                if ((flags & 1) != 0) Types.STRING.write(packet, "minecraft:a.png");
                packet.writeFloat(1).writeFloat(2);
            }
            Types.STRING_ARRAY.write(packet, new String[] {"c"});
            number(packet, 1);
            Types.STRING_ARRAY.write(packet, new String[] {"c"});
        }
        number(packet, 0, 0);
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
