import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_12;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_13;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_14;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_15;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_16;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_16_2;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_17;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonElement;
import com.viaversion.viaversion.libs.gson.JsonParser;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** What the steps from 1.16.4 to 1.17 and back only do for few packets: those that became several ones, what dies, item frames, maps and new particles. */
final class Around1_17 {
    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_17(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final ProtocolVersion client, final ProtocolVersion server) {
        this.random = random;
        this.ofServer = ofServer;
        this.client = client;
        this.server = server;
    }

    /** Whether one of both is before 1.17 */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.olderThan(ProtocolVersion.v1_17) || server.olderThan(ProtocolVersion.v1_17);
    }

    private boolean isOld() {
        return server.olderThan(ProtocolVersion.v1_17);
    }

    private boolean isBefore1_16_2() {
        return server.olderThan(ProtocolVersion.v1_16_2);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(6)) {
            case 0 -> {
                if (!isOld()) return List.of();
                final var border = toClient("SET_BORDER");
                Types.VAR_INT.writePrimitive(border, random.nextInt(50) == 0 ? 6 : random.nextInt(6));
                border.writeDouble(random.nextInt(100)).writeDouble(1);
            }
            case 1 -> {
                if (!isOld()) return List.of();
                final var title = toClient("SET_TITLES");
                final int type = random.nextInt(50) == 0 ? 6 : random.nextInt(6);
                Types.VAR_INT.writePrimitive(title, type);
                if (type < 3) Types.COMPONENT.write(title, text());
                else if (type == 3) title.writeInt(1).writeInt(random.nextInt()).writeInt(3);
            }
            case 2 -> {
                if (!isOld()) return List.of();
                final var combat = toClient("PLAYER_COMBAT");
                final int type = random.nextInt(50) == 0 ? 3 : random.nextInt(3);
                Types.VAR_INT.writePrimitive(combat, type);
                if (type == 0) return List.copyOf(all);
                Types.VAR_INT.writePrimitive(combat, random.nextInt(300));
                combat.writeInt(random.nextInt());
                if (type == 2) Types.COMPONENT.write(combat, text());
            }
            case 3 -> death();
            case 4 -> map();
            default -> {
                if (random.nextBoolean()) frame();
                else particle();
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

    private JsonElement text() {
        return JsonParser.parseString(List.of("{\"text\":\"a\"}", "{\"translate\":\"commands.locate.success\",\"with\":[\"a\",{\"translate\":\"block.minecraft.candle\"}]}",
            "{\"translate\":\"commands.replaceitem.slot.inapplicable\"}", "\"b\"").get(random.nextInt(4)));
    }

    private int entity() {
        return random.nextInt(100, 104);
    }

    /** Something that lives, or doesn't, and what is said when it dies */
    private void death() {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_19)) return;
        final int id = entity();
        final var mob = toClient("ADD_MOB");
        Types.VAR_INT.writePrimitive(mob, id);
        Types.UUID.write(mob, new UUID(1, id));
        Types.VAR_INT.writePrimitive(mob, random.nextInt(8) == 0 ? dragon() : random.nextInt(Around1_14.isBefore(server) ? 94 : 105));
        for (int i = 0; i < 3; i++) mob.writeDouble(i);
        mob.writeByte(1).writeByte(2).writeByte(3).writeShort(1).writeShort(2).writeShort(3);
        if (server.olderThan(ProtocolVersion.v1_15)) mob.writeByte(255); // No data
        if (random.nextInt(4) != 0) toClient("ENTITY_EVENT").writeInt(random.nextInt(20) == 0 ? 77 : id).writeByte(random.nextInt(4) == 0 ? 2 : 3);
        if (isOld()) Types.VAR_INT_ARRAY_PRIMITIVE.write(toClient("REMOVE_ENTITIES"), random.nextBoolean() ? new int[]{id} : new int[]{entity(), id});
    }

    private int dragon() {
        if (Around1_14.isBefore(server)) return EntityTypes1_13.EntityType.ENDER_DRAGON.getId();
        if (server.olderThan(ProtocolVersion.v1_15)) return EntityTypes1_14.ENDER_DRAGON.getId();
        if (server.olderThan(ProtocolVersion.v1_16)) return EntityTypes1_15.ENDER_DRAGON.getId();
        return (isBefore1_16_2() ? EntityTypes1_16.ENDER_DRAGON : EntityTypes1_16_2.ENDER_DRAGON).getId();
    }

    private void frame() {
        final var frame = toClient("ADD_ENTITY");
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_19)) {
            all.clear();
            return;
        }
        Types.VAR_INT.writePrimitive(frame, entity());
        Types.UUID.write(frame, new UUID(1, 1));
        if (Around1_14.isBefore(server)) {
            Around1_14.object(server, random, frame, (Around1_14.isBefore1_13(server) ? EntityTypes1_12.EntityType.ITEM_FRAME : EntityTypes1_13.EntityType.ITEM_FRAME).getId());
            return;
        }
        Types.VAR_INT.writePrimitive(frame, server.olderThan(ProtocolVersion.v1_15) ? EntityTypes1_14.ITEM_FRAME.getId() : server.olderThan(ProtocolVersion.v1_16) ? EntityTypes1_15.ITEM_FRAME.getId() : isBefore1_16_2() ? EntityTypes1_16.ITEM_FRAME.getId() : isOld() ? EntityTypes1_16_2.ITEM_FRAME.getId() : random.nextBoolean() ? EntityTypes1_17.GLOW_ITEM_FRAME.getId() : EntityTypes1_17.ITEM_FRAME.getId());
        for (int i = 0; i < 3; i++) frame.writeDouble(i);
        frame.writeByte(random.nextInt(256)).writeByte(random.nextInt(256)).writeInt(random.nextInt(-7, 8)).writeShort(1).writeShort(2).writeShort(3);
    }

    private void particle() {
        if (isOld() || server.newerThanOrEqualTo(ProtocolVersion.v1_18)) return;
        if (random.nextBoolean()) {
            final var data = toClient("SET_ENTITY_DATA");
            Types.VAR_INT.writePrimitive(data, entity());
            data.writeByte(random.nextInt(8, 12));
            Types.VAR_INT.writePrimitive(data, 15);
            someParticle(data, false);
            data.writeByte(6);
            Types.VAR_INT.writePrimitive(data, 18);
            Types.VAR_INT.writePrimitive(data, random.nextInt(9));
            data.writeByte(0xff);
            return;
        }
        someParticle(toClient("LEVEL_PARTICLES"), true);
    }

    private void someParticle(final ByteBuf packet, final boolean isAlone) {
        final int id = List.of(16, 37, 2, 15).get(random.nextInt(4));
        if (isAlone) {
            packet.writeInt(id).writeBoolean(true);
            for (int i = 0; i < 3; i++) packet.writeDouble(i);
            for (int i = 0; i < 4; i++) packet.writeFloat(i);
            packet.writeInt(2);
        } else {
            Types.VAR_INT.writePrimitive(packet, id);
        }
        if (id == 37) {
            Types.BLOCK_POSITION1_14.write(packet, new BlockPosition(1, 2, 3));
            Types.STRING.write(packet, "minecraft:block");
            Types.BLOCK_POSITION1_14.write(packet, new BlockPosition(4, 5, 6));
            Types.VAR_INT.writePrimitive(packet, 20);
        }
        if (id == 16 || id == 15) for (int i = 0; i < (id == 16 ? 7 : 4); i++) packet.writeFloat(i / 8F);
    }

    /** With colors that are new in 1.17 */
    private void map() {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_20_3) || Around1_14.isBefore1_13(server)) return;
        final var map = toClient("MAP_ITEM_DATA");
        Types.VAR_INT.writePrimitive(map, 1);
        map.writeByte(2);
        if (isOld()) map.writeBoolean(random.nextBoolean());
        if (!Around1_14.isBefore(server)) map.writeBoolean(random.nextBoolean());
        final int icons = random.nextInt(3);
        if (!isOld()) map.writeBoolean(icons > 0);
        if (isOld() || icons > 0) Types.VAR_INT.writePrimitive(map, icons);
        for (int i = 0; i < icons; i++) {
            Types.VAR_INT.writePrimitive(map, random.nextInt(27));
            map.writeByte(1).writeByte(2).writeByte(3);
            Types.OPTIONAL_COMPONENT.write(map, random.nextBoolean() ? null : text());
        }
        if (random.nextInt(4) == 0) {
            map.writeByte(0);
            return;
        }
        map.writeByte(4).writeByte(5).writeByte(6).writeByte(7);
        final byte[] colors = new byte[20];
        for (int i = 0; i < colors.length; i++) colors[i] = (byte) (random.nextInt(4) == 0 ? random.nextInt(256) : random.nextInt(200, 256));
        Types.BYTE_ARRAY_PRIMITIVE.write(map, colors);
    }
}
