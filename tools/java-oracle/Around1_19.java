import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonParser;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** What the step from 1.18.2 to 1.19 and the one back only do when several packets fit to each other: paintings, darkness, a loom, commands and the chat. */
final class Around1_19 {
    private static final int LOOM = 17;
    private static final int COMPASS = 834;
    private static final List<String> ARGUMENTS = List.of("brigadier:bool", "brigadier:float", "brigadier:double", "brigadier:integer", "brigadier:long", "brigadier:string", "minecraft:entity", "minecraft:score_holder",
        "minecraft:resource", "minecraft:resource_or_tag", "minecraft:template_mirror", "minecraft:template_rotation", "minecraft:item_stack", "minecraft:nothing");
    private final RandomGenerator random;
    private final Tags tags;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_19(final RandomGenerator random, final Tags tags, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server) {
        this.random = random;
        this.tags = tags;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
    }

    /** Whether one of both is before 1.19 */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.olderThan(ProtocolVersion.v1_19) || server.olderThan(ProtocolVersion.v1_19);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        if (server.olderThan(ProtocolVersion.v1_19)) {
            switch (random.nextInt(6)) {
                case 0 -> oldPainting();
                case 1 -> loom();
                case 2 -> commands();
                case 3 -> oldChat();
                case 4 -> players();
                default -> mob();
            }
        } else {
            switch (random.nextInt(6)) {
                case 0, 1 -> painting();
                case 2 -> commands();
                case 3 -> compass();
                default -> effects();
            }
        }
        if (client.olderThan(ProtocolVersion.v1_19) && random.nextInt(3) == 0) {
            Types.STRING.write(toServer("CHAT"), List.of("message", "", "/", "/msg a b").get(random.nextInt(4)));
        }
        return List.copyOf(all);
    }

    private ByteBuf toClient(final String name, final int... numbers) {
        return add(Direction.CLIENTBOUND, ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name).getId(), numbers);
    }

    private ByteBuf toServer(final String name, final int... numbers) {
        return add(Direction.SERVERBOUND, ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name).getId(), numbers);
    }

    private ByteBuf add(final Direction direction, final int id, final int... numbers) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, id);
        for (final int number : numbers) Types.VAR_INT.writePrimitive(packet, number);
        all.add(new Around1_19_3.Said(direction, packet));
        return packet;
    }

    private void text(final ByteBuf packet) {
        Types.COMPONENT.write(packet, JsonParser.parseString(switch (random.nextInt(8)) {
            case 0 -> "null";
            case 1 -> "[]";
            default -> new Json(random).of(tags.text(2, false));
        }));
    }

    private void oldPainting() {
        final var painting = toClient("ADD_PAINTING", random.nextInt(300, 303));
        Types.UUID.write(painting, new UUID(9, 9));
        Types.VAR_INT.writePrimitive(painting, random.nextInt(27));
        Types.BLOCK_POSITION1_14.write(painting, new BlockPosition(random.nextInt(-100, 100), random.nextInt(-60, 100), random.nextInt(-100, 100)));
        painting.writeByte(random.nextInt(-1, random.nextInt(8) == 0 ? 5 : 4));
    }

    private void mob() {
        final int id = random.nextInt(101, 109);
        final var mob = toClient("ADD_MOB", id);
        Types.UUID.write(mob, new UUID(1, id));
        Types.VAR_INT.writePrimitive(mob, random.nextInt(112));
        for (int i = 0; i < 3; i++) mob.writeDouble(random.nextInt(-100, 100));
        for (int i = 0; i < 3; i++) mob.writeByte(random.nextInt(-128, 128));
        for (int i = 0; i < 3; i++) mob.writeShort(random.nextInt(100));
    }

    /** What the player has chosen in a loom, which the server says and the client changes. Sometimes it is something else, or has been closed. */
    private void loom() {
        final int id = random.nextInt(1, 3);
        final var open = toClient("OPEN_SCREEN", id, random.nextInt(4) == 0 ? random.nextInt(24) : LOOM);
        text(open);
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(6)) {
                case 0 -> toServer("CONTAINER_CLOSE").writeByte(id);
                case 1 -> toClient("CONTAINER_CLOSE").writeByte(id);
                case 2, 3 -> toServer("CONTAINER_BUTTON_CLICK").writeByte(random.nextInt(1, 3)).writeByte(random.nextInt(-1, 40));
                default -> toClient("CONTAINER_SET_DATA").writeByte(random.nextInt(1, 3)).writeShort(random.nextInt(2)).writeShort(random.nextInt(41));
            }
        }
    }

    /** One command with an argument of each of some kinds, which had names before 1.19 */
    private void commands() {
        if (Around1_14.isBefore1_13(server)) return;
        final var ids = server.olderThan(ProtocolVersion.v1_19) || ofServer.getMappingData() == null ? null : ofServer.getMappingData().getArgumentTypeMappings();
        if (ids == null && server.newerThanOrEqualTo(ProtocolVersion.v1_19)) return;
        for (final String name : ARGUMENTS) {
            if (ids != null && ids.id(name) == -1) continue;
            final var command = toClient("COMMANDS", 2);
            command.writeByte(0);
            Types.VAR_INT_ARRAY_PRIMITIVE.write(command, new int[]{1});
            final boolean hasSuggestions = random.nextInt(4) == 0;
            command.writeByte(hasSuggestions ? 2 | 0x10 : 2);
            Types.VAR_INT_ARRAY_PRIMITIVE.write(command, new int[0]);
            Types.STRING.write(command, "a");
            if (ids == null) Types.STRING.write(command, name);
            else Types.VAR_INT.writePrimitive(command, ids.id(name));
            final int limits = random.nextInt(4);
            switch (name) {
                case "brigadier:string" -> Types.VAR_INT.writePrimitive(command, limits % 3);
                case "brigadier:float", "brigadier:integer" -> command.writeByte(limits).writeZero(4 * Integer.bitCount(limits));
                case "brigadier:double", "brigadier:long" -> command.writeByte(limits).writeZero(8 * Integer.bitCount(limits));
                case "minecraft:entity", "minecraft:score_holder" -> command.writeByte(limits);
                case "minecraft:resource", "minecraft:resource_or_tag" -> Types.STRING.write(command, "minecraft:worldgen/biome");
                default -> {
                }
            }
            if (hasSuggestions) Types.STRING.write(command, "minecraft:ask_server");
            command.writeByte(0);
        }
    }

    private void oldChat() {
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            final var chat = toClient("CHAT");
            text(chat);
            chat.writeByte(random.nextInt(4));
            Types.UUID.write(chat, new UUID(1, 101));
        }
    }

    private void players() {
        for (final int action : random.ints(6, 0, 5).toArray()) {
            final int count = random.nextInt(4);
            final var info = toClient("PLAYER_INFO", action, count);
            for (int i = 0; i < count; i++) {
                Types.UUID.write(info, new UUID(1, 101 + i));
                if (action == 0) {
                    Types.STRING.write(info, "name");
                    Types.VAR_INT.writePrimitive(info, 0);
                    Types.VAR_INT.writePrimitive(info, random.nextInt(4));
                }
                if (action < 3) Types.VAR_INT.writePrimitive(info, random.nextInt(100));
                if (action == 0 || action == 3) {
                    final boolean hasName = random.nextBoolean();
                    info.writeBoolean(hasName);
                    if (hasName) text(info);
                }
            }
        }
    }

    /** One is an entity as all others since 1.19, and which one it is comes later */
    private void painting() {
        final var types = ofServer.getEntityRewriter();
        if (types == null) return;
        int type = 0;
        while (!"PAINTING".equals(String.valueOf(types.typeFromId(type)))) if (++type > 200) return;
        final int id = random.nextInt(300, 303);
        final var add = toClient("ADD_ENTITY", id);
        Types.UUID.write(add, new UUID(9, id));
        Types.VAR_INT.writePrimitive(add, type);
        for (int i = 0; i < 3; i++) add.writeDouble(random.nextInt(-400, 400) / 4.0);
        add.writeZero(3);
        Types.VAR_INT.writePrimitive(add, random.nextInt(random.nextInt(8) == 0 ? 7 : 6));
        add.writeZero(3 * 2);
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            if (server.olderThan(ProtocolVersion.v1_19_3) && random.nextBoolean()) {
                final var data = toClient("SET_ENTITY_DATA", id);
                data.writeByte(8);
                Types.VAR_INT.writePrimitive(data, 22);
                Types.VAR_INT.writePrimitive(data, random.nextInt(30));
                data.writeByte(0xff);
            } else if (server.olderThan(ProtocolVersion.v1_21_2)) {
                final var move = toClient("TELEPORT_ENTITY", id);
                for (int j = 0; j < 3; j++) move.writeDouble(random.nextInt(-400, 400) / 4.0);
                move.writeZero(3);
            }
        }
    }

    /** One that knows where the player has died, which is an ordinary one for an old client. It has the place in its tag. */
    private void compass() {
        if (server.newerThan(ProtocolVersion.v1_19_1)) return;
        final var tag = new CompoundTag();
        if (random.nextBoolean()) tag.putInt("a", 1);
        final var set = toClient("CONTAINER_SET_SLOT");
        set.writeByte(1);
        Types.VAR_INT.writePrimitive(set, 1);
        set.writeShort(1);
        Types.ITEM1_13_2.write(set, new DataItem(COMPASS, (byte) 1, tag));
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_19) || client.olderThan(ProtocolVersion.v1_18)) return;
        for (final String name : List.of("VB|Protocol1_19To1_18_2", "LodestonePos", "LodestoneDimension")) if (random.nextInt(4) != 0) tag.putBoolean(name, true);
        final var put = toServer("SET_CREATIVE_MODE_SLOT").writeShort(1);
        // Another item stands for it
        tag.putInt("VB|Protocol1_19To1_18_2|id", COMPASS);
        Types.ITEM1_13_2.write(put, new DataItem(1, (byte) 1, tag));
    }

    /** Both are the same for an old client, so one only ends with the other */
    private void effects() {
        if (server.newerThan(ProtocolVersion.v1_20_3)) return;
        for (int i = random.nextInt(1, 12); i > 0; i--) {
            final int entity = random.nextInt(101, 104), effect = new int[]{15, 33, 33, 1}[random.nextInt(4)];
            switch (random.nextInt(random.nextInt(4) == 0 ? 5 : 4)) {
                case 0, 1 -> {
                    final var update = toClient("UPDATE_MOB_EFFECT", entity, effect);
                    update.writeByte(1);
                    Types.VAR_INT.writePrimitive(update, 100);
                    update.writeByte(0).writeBoolean(false);
                }
                case 2, 3 -> toClient("REMOVE_MOB_EFFECT", entity, effect);
                default -> toClient("REMOVE_ENTITIES", 1, entity);
            }
        }
    }
}
