import com.viaversion.viaversion.api.minecraft.PlayerMessageSignature;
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

/** What the steps between 1.19 and 1.19.3 only do when several packets fit to each other: signed messages, the list of players, and a player that dies. */
final class Around1_19_3 {
    record Said(Direction direction, ByteBuf packet) {}

    private static final int[] SOUNDS = {1005, 1006, 1007, 1008, 1011, 1012, 1013, 1014, 1036, 1037, 1009, 2000};
    private final RandomGenerator random;
    private final Tags tags;
    private final Protocol<?, ?, ?, ?> ofServer, ofClient;
    private final ProtocolVersion client, server;
    private final List<Said> all = new ArrayList<>();

    Around1_19_3(final RandomGenerator random, final Tags tags, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server) {
        this.random = random;
        this.tags = tags;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
    }

    /** Whether one of both is before 1.19.3 */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.olderThan(ProtocolVersion.v1_19_3) || server.olderThan(ProtocolVersion.v1_19_3);
    }

    List<Said> packets() {
        all.clear();
        if (server.olderThan(ProtocolVersion.v1_19_3) && server.newerThanOrEqualTo(ProtocolVersion.v1_19)) {
            switch (random.nextInt(4)) {
                case 0 -> {
                    if (server.equalTo(ProtocolVersion.v1_19)) described();
                    else signed();
                }
                case 1 -> oldPlayers();
                case 2 -> death();
                default -> sounds();
            }
        } else if (server.newerThanOrEqualTo(ProtocolVersion.v1_19_3) && server.olderThanOrEqualTo(ProtocolVersion.v1_20_2)) {
            switch (random.nextInt(5)) {
                case 0, 1 -> players();
                case 2 -> commands();
                default -> messages();
            }
        }
        if (random.nextInt(3) == 0) say();
        return List.copyOf(all);
    }

    private ByteBuf add(final String name, final int... numbers) {
        final var type = ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name);
        return add(Direction.CLIENTBOUND, type.getId(), numbers);
    }

    private ByteBuf add(final Direction direction, final int id, final int... numbers) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, id);
        for (final int number : numbers) Types.VAR_INT.writePrimitive(packet, number);
        all.add(new Said(direction, packet));
        return packet;
    }

    private JsonElement text() {
        return JsonParser.parseString(random.nextInt(8) == 0 ? "null" : new Json(random).of(tags.text(2, false)));
    }

    private JsonElement textOrNothing() {
        return random.nextInt(3) == 0 ? null : text();
    }

    private PlayerMessageSignature signature() {
        final byte[] bytes = new byte[random.nextInt(6) == 0 ? 0 : random.nextInt(1, 5)];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) random.nextInt(256);
        return new PlayerMessageSignature(random.nextInt(12) == 0 ? new UUID(0, 0) : new UUID(1, 101 + random.nextInt(8)), bytes);
    }

    /** The client has to say what it has seen after so many of them */
    private void signed() {
        for (int i = random.nextInt(4) == 0 ? 140 : random.nextInt(1, 12); i > 0; i--) {
            final var chat = add("PLAYER_CHAT");
            Types.OPTIONAL_BYTE_ARRAY_PRIMITIVE.write(chat, random.nextBoolean() ? null : new byte[]{1, 2});
            Types.PLAYER_MESSAGE_SIGNATURE.write(chat, signature());
            Types.STRING.write(chat, "message");
            Types.OPTIONAL_COMPONENT.write(chat, textOrNothing());
            chat.writeLong(1).writeLong(2);
            Types.PLAYER_MESSAGE_SIGNATURE_ARRAY.write(chat, random.nextBoolean() ? new PlayerMessageSignature[0] : new PlayerMessageSignature[]{signature()});
            Types.OPTIONAL_COMPONENT.write(chat, random.nextBoolean() ? null : text());
            filter(chat);
            kind(chat);
            if (random.nextInt(60) == 0) say();
        }
    }

    /** As it was at first */
    private void described() {
        for (int i = random.nextInt(1, 8); i > 0; i--) {
            final var chat = add(random.nextInt(4) == 0 ? "SYSTEM_CHAT" : "PLAYER_CHAT");
            Types.COMPONENT.write(chat, text());
            if (chat.getByte(0) == ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, "SYSTEM_CHAT").getId()) {
                Types.VAR_INT.writePrimitive(chat, random.nextInt(4));
                continue;
            }
            Types.OPTIONAL_COMPONENT.write(chat, textOrNothing());
            Types.VAR_INT.writePrimitive(chat, random.nextInt(8));
            Types.UUID.write(chat, new UUID(1, 101));
            Types.COMPONENT.write(chat, text());
            Types.OPTIONAL_COMPONENT.write(chat, textOrNothing());
            chat.writeLong(1).writeLong(2);
            Types.BYTE_ARRAY_PRIMITIVE.write(chat, new byte[]{1, 2});
        }
    }

    private void filter(final ByteBuf chat) {
        final int filter = random.nextInt(3);
        Types.VAR_INT.writePrimitive(chat, filter);
        if (filter == 2) Types.LONG_ARRAY_PRIMITIVE.write(chat, new long[]{3, 4});
    }

    private void kind(final ByteBuf chat) {
        // Not all of them are in the registry of the server
        Types.VAR_INT.writePrimitive(chat, random.nextInt(8));
        Types.COMPONENT.write(chat, text());
        Types.OPTIONAL_COMPONENT.write(chat, textOrNothing());
    }

    /** What the client itself says */
    private void say() {
        final boolean isCommand = random.nextBoolean();
        final var type = ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, isCommand ? "CHAT_COMMAND" : "CHAT");
        if (type == null || client.newerThan(ProtocolVersion.v1_21_4) || client.olderThan(ProtocolVersion.v1_19)) return;
        final var chat = add(Direction.SERVERBOUND, type.getId());
        Types.STRING.write(chat, isCommand ? "msg a b" : "message");
        final boolean isNew = client.newerThanOrEqualTo(ProtocolVersion.v1_19_3);
        // Without a signature since 1.20.5
        if (isCommand && client.newerThanOrEqualTo(ProtocolVersion.v1_20_5)) return;
        chat.writeLong(1).writeLong(2);
        if (isCommand) {
            final int signatures = random.nextInt(random.nextInt(8) == 0 ? 10 : 3);
            Types.VAR_INT.writePrimitive(chat, signatures);
            for (int i = 0; i < signatures; i++) {
                Types.STRING.write(chat, "a" + i);
                if (isNew) chat.writeZero(256);
                else Types.BYTE_ARRAY_PRIMITIVE.write(chat, new byte[]{1, 2, 3});
            }
        } else if (isNew) {
            Types.OPTIONAL_SIGNATURE_BYTES.write(chat, random.nextBoolean() ? null : new byte[256]);
        } else {
            Types.BYTE_ARRAY_PRIMITIVE.write(chat, new byte[random.nextInt(4)]);
        }
        if (isNew) {
            Types.VAR_INT.writePrimitive(chat, random.nextInt(20));
            chat.writeZero(3);
            return;
        }
        chat.writeBoolean(random.nextBoolean());
        if (client.olderThan(ProtocolVersion.v1_19_1)) return;
        final var seen = new PlayerMessageSignature[random.nextInt(random.nextInt(8) == 0 ? 7 : 3)];
        for (int i = 0; i < seen.length; i++) seen[i] = signature();
        Types.PLAYER_MESSAGE_SIGNATURE_ARRAY.write(chat, seen);
        Types.OPTIONAL_PLAYER_MESSAGE_SIGNATURE.write(chat, random.nextBoolean() ? null : signature());
    }

    private void oldPlayers() {
        for (final int action : random.ints(6, 0, 5).toArray()) {
            final int count = random.nextInt(4);
            final var info = add("PLAYER_INFO", action, count);
            for (int i = 0; i < count; i++) {
                Types.UUID.write(info, new UUID(1, 101 + i));
                switch (action) {
                    case 0 -> {
                        Types.STRING.write(info, "name");
                        Types.VAR_INT.writePrimitive(info, 0);
                        Types.VAR_INT.writePrimitive(info, random.nextInt(4));
                        Types.VAR_INT.writePrimitive(info, random.nextInt(100));
                        Types.OPTIONAL_COMPONENT.write(info, textOrNothing());
                        key(info);
                    }
                    case 1, 2 -> Types.VAR_INT.writePrimitive(info, random.nextInt(100));
                    case 3 -> Types.OPTIONAL_COMPONENT.write(info, textOrNothing());
                    default -> {
                    }
                }
            }
        }
    }

    private void key(final ByteBuf packet) {
        final boolean isThere = random.nextBoolean();
        packet.writeBoolean(isThere);
        if (!isThere) return;
        packet.writeLong(5);
        Types.BYTE_ARRAY_PRIMITIVE.write(packet, new byte[]{1, 2, 3});
        Types.BYTE_ARRAY_PRIMITIVE.write(packet, new byte[]{4, 5});
    }

    private void death() {
        for (final int health : random.ints(random.nextInt(1, 4), -1, 2).toArray()) {
            final var update = add("SET_HEALTH");
            update.writeFloat(health);
            Types.VAR_INT.writePrimitive(update, random.nextInt(21));
            update.writeFloat(random.nextInt(5));
            if (random.nextInt(4) == 0) continue;
            for (int i = random.nextInt(1, 3); i > 0; i--) {
                final var again = add("RESPAWN");
                Types.STRING.write(again, "minecraft:overworld");
                Types.STRING.write(again, "a");
                again.writeLong(3).writeByte(1).writeByte(-1).writeBoolean(false).writeBoolean(false).writeBoolean(random.nextBoolean()).writeBoolean(false);
            }
        }
    }

    private void sounds() {
        for (int i = 0; i < 6; i++) {
            final var event = add("LEVEL_EVENT");
            event.writeInt(SOUNDS[random.nextInt(SOUNDS.length)]);
            event.writeLong(random.nextLong());
            event.writeInt(random.nextInt(100)).writeBoolean(random.nextBoolean());
        }
    }

    /** Every choice of what is new about them */
    private void players() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            final int actions = random.nextInt(3) == 0 ? 1 << random.nextInt(6) : random.nextInt(64);
            final int count = random.nextInt(4);
            final var info = add("PLAYER_INFO_UPDATE");
            info.writeByte(actions);
            Types.VAR_INT.writePrimitive(info, count);
            for (int one = 0; one < count; one++) {
                Types.UUID.write(info, new UUID(1, 101 + one));
                if ((actions & 1) != 0) {
                    Types.STRING.write(info, "name");
                    Types.VAR_INT.writePrimitive(info, 0);
                }
                if ((actions & 2) != 0) {
                    final boolean hasSession = random.nextBoolean();
                    info.writeBoolean(hasSession);
                    if (hasSession) {
                        Types.UUID.write(info, new UUID(3, 4));
                        info.writeLong(5);
                        Types.BYTE_ARRAY_PRIMITIVE.write(info, new byte[]{1, 2, 3});
                        Types.BYTE_ARRAY_PRIMITIVE.write(info, new byte[]{4, 5});
                    }
                }
                if ((actions & 4) != 0) Types.VAR_INT.writePrimitive(info, random.nextInt(4));
                if ((actions & 8) != 0) info.writeBoolean(random.nextBoolean());
                if ((actions & 16) != 0) Types.VAR_INT.writePrimitive(info, random.nextInt(100));
                if ((actions & 32) != 0) Types.OPTIONAL_COMPONENT.write(info, textOrNothing());
            }
        }
        Types.UUID_ARRAY.write(add("PLAYER_INFO_REMOVE"), random.nextBoolean() ? new UUID[0] : new UUID[]{new UUID(1, 101), new UUID(1, 102)});
    }

    /** One command with an argument of every kind that says more about itself, and the only one that hasn't been there before */
    private void commands() {
        final var types = ofServer.getMappingData() == null ? null : ofServer.getMappingData().getArgumentTypeMappings();
        if (types == null) return;
        for (final String name : List.of("minecraft:gamemode", "brigadier:float", "brigadier:double", "brigadier:integer", "brigadier:long", "brigadier:string", "minecraft:score_holder", "minecraft:entity")) {
            final int id = types.id(name);
            if (id == -1) continue;
            final var command = add("COMMANDS", 2);
            command.writeByte(0);
            Types.VAR_INT_ARRAY_PRIMITIVE.write(command, new int[]{1});
            command.writeByte(2);
            Types.VAR_INT_ARRAY_PRIMITIVE.write(command, new int[0]);
            Types.STRING.write(command, "a");
            Types.VAR_INT.writePrimitive(command, id);
            final int limits = random.nextInt(4);
            if (!name.equals("minecraft:gamemode")) command.writeByte(name.endsWith("string") ? limits % 3 : limits);
            final int size = name.endsWith("float") || name.endsWith("integer") ? 4 : name.endsWith("double") || name.endsWith("long") ? 8 : 0;
            command.writeZero(size * Integer.bitCount(limits));
            command.writeByte(0);
        }
    }

    private void messages() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            if (random.nextInt(3) == 0) {
                final var chat = add("DISGUISED_CHAT");
                Types.COMPONENT.write(chat, text());
                kind(chat);
                continue;
            }
            final var chat = add("PLAYER_CHAT");
            Types.UUID.write(chat, new UUID(1, 101));
            Types.VAR_INT.writePrimitive(chat, random.nextInt(100));
            Types.OPTIONAL_SIGNATURE_BYTES.write(chat, random.nextBoolean() ? null : new byte[256]);
            Types.STRING.write(chat, "message");
            chat.writeLong(1).writeLong(2);
            final int seen = random.nextInt(3);
            Types.VAR_INT.writePrimitive(chat, seen);
            for (int one = 0; one < seen; one++) {
                final int id = random.nextInt(3);
                Types.VAR_INT.writePrimitive(chat, id);
                if (id == 0) chat.writeZero(256);
            }
            Types.OPTIONAL_COMPONENT.write(chat, random.nextBoolean() ? null : text());
            filter(chat);
            kind(chat);
        }
    }
}
