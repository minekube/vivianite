import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_19_4;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.version.Types1_19_4;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** What the steps between 1.19.3 and 1.19.4 only do when several packets fit to each other: things that are shown, those that ride, and the server that says who it is. */
final class Around1_19_4 {
    /** Texts, a block, an item, and what they can ride on */
    private static final int FIRST = 400, TEXTS = 3, SHOWN = 5, ALL = 7;
    private static final List<String> LINES = List.of("\"a\"", "\"a\\nb\"", "\"\\n\"", "\"a\\n\\nb\\n\"", "{\"text\":\"a\\nb\\nc\",\"color\":\"red\"}",
        "{\"text\":\"a\",\"bold\":true,\"extra\":[{\"text\":\"b\\nc\",\"italic\":true},\"\\nd\"]}", "[\"a\",{\"text\":\"\\n\",\"color\":\"#123456\"},{\"translate\":\"a.b\",\"with\":[\"c\\nd\"]}]",
        "{\"translate\":\"a\\nb\"}", "{\"translate\":\"vb.item.a\",\"fallback\":\"b\\nc\"}", "{\"translate\":\"vb.entity.a\",\"fallback\":\"b\"}", "{\"translate\":\"a\",\"fallback\":\"b\\nc\"}", "{\"text\":\"\",\"extra\":[{\"text\":\"a\"},{\"text\":\"b\"}]}",
        "{\"text\":\"a\\nb\",\"hoverEvent\":{\"action\":\"show_text\",\"contents\":\"c\\nd\"},\"clickEvent\":{\"action\":\"run_command\",\"value\":\"/a\"}}",
        "{\"text\":\"a\",\"insertion\":\"b\\nc\"}", "{\"keybind\":\"key.jump\",\"extra\":[\"a\\n\\u00a7cb\\nc\"]}");
    private static final List<String> ICONS = List.of("data:image/png;base64,AQIDBA==", "data:image/png;base64,AQIDBAU=", "data:image/png;base64,AQIDBAUG", "data:image/png;base64,AQIDBA",
        "data:image/png;base64,", "data:image/png;base64,+/+/", "data:image/png;base64,AQ=", "data:image/png;base64,A", "data:image/png;base64,AQ-_", "data:image/png;base64,AQ==AQ==", "data:image/png,AQID", "a");
    private final RandomGenerator random;
    private final Tags tags;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final ProtocolVersion server;
    private final List<ByteBuf> all = new ArrayList<>();

    Around1_19_4(final RandomGenerator random, final Tags tags, final Protocol<?, ?, ?, ?> ofServer, final ProtocolVersion server) {
        this.random = random;
        this.tags = tags;
        this.ofServer = ofServer;
        this.server = server;
    }

    /** Whether one of both is before 1.19.4 and the other one is not */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.newerThanOrEqualTo(ProtocolVersion.v1_19_4) != server.newerThanOrEqualTo(ProtocolVersion.v1_19_4) && server.newerThanOrEqualTo(ProtocolVersion.v1_9);
    }

    /** One of the things, for a player with this id */
    List<ByteBuf> packets(final int player) {
        all.clear();
        switch (random.nextInt(4)) {
            case 0 -> server();
            case 1 -> effects(player);
            default -> {
                if (server.equalTo(ProtocolVersion.v1_19_4)) shown();
                else riding(player);
            }
        }
        return List.copyOf(all);
    }

    private ByteBuf add(final String name, final int... numbers) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name).getId());
        for (final int number : numbers) Types.VAR_INT.writePrimitive(packet, number);
        all.add(packet);
        return packet;
    }

    private com.viaversion.viaversion.libs.gson.JsonElement text() {
        final String text = random.nextInt(4) > 0 ? LINES.get(random.nextInt(LINES.size()))
            : new Json(random).of(tags.text(2, false)).replaceAll("(\"text\" ?: ?\")", random.nextBoolean() ? "$1a\\\\n" : "$1");
        return com.viaversion.viaversion.libs.gson.JsonParser.parseString(text);
    }

    private void server() {
        if (server.olderThan(ProtocolVersion.v1_19_3) || server.newerThan(ProtocolVersion.v1_20_2)) return;
        final var data = add("SERVER_DATA");
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_19_4)) {
            Types.COMPONENT.write(data, text());
            Types.OPTIONAL_BYTE_ARRAY_PRIMITIVE.write(data, random.nextInt(3) == 0 ? null : java.util.Arrays.copyOf(new byte[]{-1, -2, 3, -4, 5, 6}, random.nextInt(7)));
        } else {
            Types.OPTIONAL_COMPONENT.write(data, random.nextInt(3) == 0 ? null : text());
            Types.OPTIONAL_STRING.write(data, random.nextInt(4) == 0 ? null : ICONS.get(random.nextInt(ICONS.size())));
        }
        data.writeBoolean(random.nextBoolean());
    }

    /** Some of them have no end */
    private void effects(final int player) {
        if (server.newerThan(ProtocolVersion.v1_20_2)) return;
        for (final int time : new int[]{-1, Short.MAX_VALUE - 1, Short.MAX_VALUE, 1_000_000}) {
            final var update = add("UPDATE_MOB_EFFECT", player, random.nextInt(1, 30));
            update.writeByte(random.nextInt(4));
            Types.VAR_INT.writePrimitive(update, time);
            update.writeByte(random.nextInt(8));
            Types.OPTIONAL_NAMED_COMPOUND_TAG.write(update, null);
        }
    }

    /** The player leaves what it rides on when it is put somewhere else */
    private void riding(final int player) {
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            switch (random.nextInt(4)) {
                case 0 -> {
                    final var put = add("PLAYER_POSITION");
                    for (int at = 0; at < 3; at++) put.writeDouble(random.nextInt(100));
                    put.writeFloat(1).writeFloat(2).writeByte(random.nextInt(32));
                    Types.VAR_INT.writePrimitive(put, random.nextInt(4));
                    put.writeBoolean(random.nextInt(4) > 0);
                }
                case 1 -> place(add("TELEPORT_ENTITY", random.nextBoolean() ? player : FIRST), random.nextInt(100)).writeByte(random.nextInt(256)).writeByte(random.nextInt(256)).writeBoolean(random.nextBoolean());
                default -> {
                    final var riding = add("SET_PASSENGERS", FIRST + random.nextInt(2));
                    Types.VAR_INT_ARRAY_PRIMITIVE.write(riding, random.nextInt(3) == 0 ? new int[]{FIRST + 5} : random.nextBoolean() ? new int[]{player} : new int[]{FIRST + 6, player, 3});
                }
            }
        }
    }

    private ByteBuf place(final ByteBuf packet, final int around) {
        packet.writeDouble(around + random.nextInt(8) * 0.5).writeDouble(64 + random.nextInt(4)).writeDouble(random.nextInt(8) * 0.25);
        return packet;
    }

    /** Texts with several lines, which are several entities for the client, on something that moves */
    private void shown() {
        for (int i = 0; i < ALL; i++) if (random.nextInt(8) > 0) spawn(i);
        for (int i = random.nextInt(4, 24); i > 0; i--) {
            final int entity = random.nextInt(ALL);
            switch (random.nextInt(9)) {
                case 0, 1, 2 -> data(random.nextInt(SHOWN));
                case 3, 4 -> {
                    final int[] passengers = random.ints(random.nextInt(5), FIRST, FIRST + ALL + 1).toArray();
                    Types.VAR_INT_ARRAY_PRIMITIVE.write(add("SET_PASSENGERS", FIRST + (random.nextInt(4) == 0 ? entity : SHOWN + random.nextInt(2))), passengers);
                }
                case 5 -> place(add("TELEPORT_ENTITY", FIRST + (random.nextBoolean() ? entity : SHOWN)), random.nextBoolean() ? 0 : random.nextInt(100)).writeByte(random.nextInt(256)).writeByte(random.nextInt(256)).writeBoolean(random.nextBoolean());
                case 6 -> {
                    final boolean turns = random.nextBoolean();
                    final var move = add(turns ? "MOVE_ENTITY_POS_ROT" : "MOVE_ENTITY_POS", FIRST + entity);
                    for (int at = 0; at < 3; at++) move.writeShort(random.nextInt(-0x8000, 0x8000));
                    if (turns) move.writeShort(random.nextInt(0x10000));
                    move.writeBoolean(random.nextBoolean());
                }
                case 7 -> Types.VAR_INT_ARRAY_PRIMITIVE.write(add("REMOVE_ENTITIES"), random.nextBoolean() ? new int[]{FIRST + entity} : new int[]{FIRST + entity, FIRST + random.nextInt(ALL)});
                default -> spawn(entity);
            }
        }
    }

    private void spawn(final int entity) {
        if (entity == ALL - 1 && random.nextBoolean()) {
            final var player = add("ADD_PLAYER", FIRST + entity);
            Types.UUID.write(player, new UUID(2, entity));
            place(player, 0).writeByte(1).writeByte(2);
            return;
        }
        final var type = entity < TEXTS ? EntityTypes1_19_4.TEXT_DISPLAY : entity == TEXTS ? EntityTypes1_19_4.BLOCK_DISPLAY : entity == TEXTS + 1 ? EntityTypes1_19_4.ITEM_DISPLAY
            : List.of(EntityTypes1_19_4.PIG, EntityTypes1_19_4.FALLING_BLOCK, EntityTypes1_19_4.PAINTING, EntityTypes1_19_4.SNIFFER, EntityTypes1_19_4.INTERACTION, EntityTypes1_19_4.CAMEL).get(random.nextInt(6));
        final var spawn = add("ADD_ENTITY", FIRST + entity);
        Types.UUID.write(spawn, new UUID(1, entity));
        Types.VAR_INT.writePrimitive(spawn, type.getId());
        place(spawn, 0).writeByte(random.nextInt(256)).writeByte(random.nextInt(256)).writeByte(random.nextInt(256));
        Types.VAR_INT.writePrimitive(spawn, random.nextInt(100));
        spawn.writeShort(1).writeShort(2).writeShort(3);
    }

    private void data(final int entity) {
        final var data = add("SET_ENTITY_DATA", FIRST + entity);
        if (random.nextInt(3) == 0) {
            data.writeByte(0);
            Types.VAR_INT.writePrimitive(data, Types1_19_4.ENTITY_DATA_TYPES.byteType.typeId());
            data.writeByte(random.nextInt(256));
        }
        data.writeByte(22);
        if (entity < TEXTS) {
            Types.VAR_INT.writePrimitive(data, Types1_19_4.ENTITY_DATA_TYPES.componentType.typeId());
            Types.COMPONENT.write(data, text());
        } else if (entity == TEXTS) {
            Types.VAR_INT.writePrimitive(data, Types1_19_4.ENTITY_DATA_TYPES.blockStateType.typeId());
            Types.VAR_INT.writePrimitive(data, random.nextInt(20000));
        } else {
            Types.VAR_INT.writePrimitive(data, Types1_19_4.ENTITY_DATA_TYPES.itemType.typeId());
            data.writeBoolean(true);
            Types.VAR_INT.writePrimitive(data, random.nextInt(1100));
            data.writeByte(1).writeByte(0);
        }
        if (random.nextInt(3) == 0) {
            data.writeByte(23);
            Types.VAR_INT.writePrimitive(data, Types1_19_4.ENTITY_DATA_TYPES.varIntType.typeId());
            Types.VAR_INT.writePrimitive(data, 200);
        }
        data.writeByte(0xff);
    }
}
