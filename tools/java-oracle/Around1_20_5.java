import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.ProfileKey;
import com.viaversion.viaversion.api.minecraft.entitydata.types.EntityDataTypes1_20_5;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.data.Attributes1_20_5;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.random.RandomGenerator;

/** What the steps between 1.20.3 and 1.20.5 only do when several packets fit to each other: teams, a signed chat, effects of the player, clouds and llamas. */
final class Around1_20_5 {
    record Sent(Direction direction, ByteBuf packet) {
    }

    private static final List<String> PLAYERS = List.of("a", "b", "c", "d");
    private static final int CLOUD = 300, LLAMA = 301, HORSE = 302;
    private final RandomGenerator random;
    private final Tags tags;
    private final Items items;
    /** Next to the server, and next to the client */
    private final Protocol<?, ?, ?, ?> ofServer, ofClient;
    private final boolean isOld;
    private final List<Sent> all = new ArrayList<>();

    Around1_20_5(final RandomGenerator random, final Tags tags, final Items items, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final boolean isOld) {
        this.random = random;
        this.tags = tags;
        this.items = items;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.isOld = isOld;
    }

    /** One of the things, for a player with this id */
    List<Sent> packets(final int player) {
        all.clear();
        switch (random.nextInt(6)) {
            case 0 -> {
                if (isOld) teams();
                else offers();
            }
            case 1 -> {
                if (isOld) chat();
                else animals();
            }
            case 2 -> effects(player);
            case 3 -> cloud();
            case 4 -> heads();
            default -> particles();
        }
        return List.copyOf(all);
    }

    private ByteBuf packet(final String name, final Direction direction) {
        final PacketType type = direction == Direction.CLIENTBOUND ? ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name)
            : ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name);
        final ByteBuf packet = Unpooled.buffer();
        number(packet, type.getId());
        all.add(new Sent(direction, packet));
        return packet;
    }

    private ByteBuf toClient(final String name) {
        return packet(name, Direction.CLIENTBOUND);
    }

    private ByteBuf toServer(final String name) {
        return packet(name, Direction.SERVERBOUND);
    }

    private static void number(final ByteBuf packet, final int... numbers) {
        for (final int number : numbers) Types.VAR_INT.writePrimitive(packet, number);
    }

    private int any(final int... numbers) {
        return numbers[random.nextInt(numbers.length)];
    }

    private void teams() {
        for (int i = 0; i < 8; i++) {
            final var packet = toClient("SET_PLAYER_TEAM");
            Types.STRING.write(packet, random.nextInt(3) == 0 ? "other" : "team");
            final int action = i == 0 ? 0 : any(0, 1, 3, 3, 4, 4, 4);
            packet.writeByte(action);
            if (action == 0) {
                Types.TRUSTED_TAG.write(packet, tags.text(1, false));
                packet.writeByte(random.nextInt(4));
                Types.STRING.write(packet, "always");
                Types.STRING.write(packet, "never");
                number(packet, random.nextInt(16));
                Types.TRUSTED_TAG.write(packet, tags.text(1, false));
                Types.TRUSTED_TAG.write(packet, tags.text(1, false));
            }
            if (action != 1) Types.STRING_ARRAY.write(packet, random.ints(random.nextInt(4), 0, PLAYERS.size()).mapToObj(PLAYERS::get).toArray(String[]::new));
        }
    }

    /** The client sends its key too early, the server says whether it wants signatures, and the client says something */
    private void chat() {
        for (int i = random.nextInt(2, 8); i > 0; i--) {
            switch (random.nextInt(5)) {
                case 0 -> {
                    final var session = toServer("CHAT_SESSION_UPDATE");
                    Types.UUID.write(session, new UUID(1, 2));
                    Types.PROFILE_KEY.write(session, new ProfileKey(random.nextLong(), new byte[]{1, 2, 3}, new byte[]{4, 5}));
                }
                case 1 -> {
                    final var data = toClient("SERVER_DATA");
                    Types.TRUSTED_TAG.write(data, tags.text(1, false));
                    Types.OPTIONAL_BYTE_ARRAY_PRIMITIVE.write(data, random.nextBoolean() ? new byte[]{1} : null);
                    data.writeBoolean(random.nextBoolean());
                }
                case 2 -> {
                    final var said = toServer("CHAT");
                    said(said);
                    Types.OPTIONAL_SIGNATURE_BYTES.write(said, random.nextBoolean() ? new byte[256] : null);
                    seen(said);
                }
                case 3 -> {
                    final var command = toServer("CHAT_COMMAND_SIGNED");
                    said(command);
                    final int count = random.nextInt(3);
                    number(command, count);
                    for (int one = 0; one < count; one++) {
                        Types.STRING.write(command, "argument");
                        command.writeZero(256);
                    }
                    seen(command);
                }
                default -> {
                    if (random.nextBoolean()) number(toServer("CHAT_ACK"), random.nextInt(50));
                    else Types.STRING.write(toServer("CHAT_COMMAND"), "command");
                }
            }
        }
        // Whether signatures are wanted is said there too
        toClient("LOGIN").writeInt(5).writeBoolean(false).writeByte(0).writeByte(20).writeByte(10).writeByte(10).writeZero(3);
        final var login = all.getLast().packet;
        Types.STRING.write(login, "minecraft:overworld");
        Types.STRING.write(login, "a");
        login.writeLong(1).writeByte(random.nextInt(4)).writeByte(-1).writeZero(4);
    }

    private void said(final ByteBuf packet) {
        Types.STRING.write(packet, "message");
        packet.writeLong(random.nextInt(1000));
        packet.writeLong(random.nextLong());
    }

    private void seen(final ByteBuf packet) {
        number(packet, random.nextInt(5));
        packet.writeByte(random.nextInt(256)).writeByte(random.nextInt(256)).writeByte(random.nextInt(16));
    }

    /** Jumps that get lower, and darkness */
    private void effects(final int player) {
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            final int effect = any(7, 7, 7, 32, 32, random.nextInt(39));
            final int entity = random.nextInt(4) == 0 ? LLAMA : player;
            if (random.nextInt(4) == 0) {
                number(toClient("REMOVE_MOB_EFFECT"), entity, effect);
                continue;
            }
            final var update = toClient("UPDATE_MOB_EFFECT");
            number(update, entity, effect);
            final int amplifier = random.nextInt(-20, 5);
            if (isOld) update.writeByte(amplifier);
            else number(update, random.nextInt(4) == 0 ? 1000 : amplifier);
            number(update, random.nextInt(100));
            update.writeByte(random.nextInt(8));
            if (isOld) Types.OPTIONAL_COMPOUND_TAG.write(update, random.nextBoolean() ? new CompoundTag() : null);
        }
    }

    private void spawn(final int id, final String type) {
        final var spawn = toClient("ADD_ENTITY");
        number(spawn, id);
        Types.UUID.write(spawn, new UUID(1, id));
        number(spawn, ofServer.getMappingData().getEntityMappings().id(type));
        spawn.writeZero(3 * 8 + 3);
        number(spawn, 0);
        spawn.writeZero(3 * 2);
    }

    private void particle(final ByteBuf packet, final String name) {
        number(packet, ofServer.getMappingData().getParticleMappings().id(name));
        content(packet, name);
    }

    /** What comes after the id of a particle */
    private void content(final ByteBuf packet, final String name) {
        switch (name) {
            case "entity_effect" -> {
                if (!isOld) packet.writeInt(random.nextInt());
            }
            case "block" -> number(packet, random.nextInt(20000));
            case "item" -> items.write(packet, false);
            case "vibration" -> {
                final int source = random.nextInt(2);
                number(packet, source);
                if (source == 0) Types.BLOCK_POSITION1_14.write(packet, new BlockPosition(1, 2, 3));
                else number(packet, 7);
                if (source == 1) packet.writeFloat(1);
                number(packet, random.nextInt(100));
            }
            case "dust_color_transition" -> {
                for (int i = 0; i < 7; i++) packet.writeFloat(i);
            }
            default -> {
            }
        }
    }

    private String particle() {
        return List.of("entity_effect", "entity_effect", "flame", "item", "vibration", "block", "dust_color_transition").get(random.nextInt(7));
    }

    /** Its color was a number, and is a part of its particle since 1.20.5 */
    private void cloud() {
        spawn(CLOUD, "area_effect_cloud");
        final var kinds = isOld ? com.viaversion.viaversion.api.type.types.version.Types1_20_3.ENTITY_DATA_TYPES : null;
        final EntityDataTypes1_20_5 new_ = isOld ? null : com.viaversion.viaversion.api.type.types.version.VersionedTypes.V1_20_5.entityDataTypes;
        for (int i = random.nextInt(1, 4); i > 0; i--) {
            final var data = toClient("SET_ENTITY_DATA");
            number(data, CLOUD);
            final int which = random.nextInt(1, 4);
            final boolean isColorFirst = random.nextBoolean();
            if (isOld && (which & 1) != 0 && isColorFirst) color(data, kinds.varIntType.typeId());
            if ((which & 2) != 0 || !isOld) {
                data.writeByte(isOld ? 11 : 10);
                number(data, isOld ? kinds.particleType.typeId() : new_.particleType.typeId());
                particle(data, random.nextBoolean() ? "entity_effect" : particle());
            }
            if (isOld && (which & 1) != 0 && !isColorFirst) color(data, kinds.varIntType.typeId());
            data.writeByte(0xFF);
        }
    }

    private void color(final ByteBuf data, final int type) {
        data.writeByte(9);
        number(data, type, any(0, random.nextInt(0x1000000)));
    }

    private void particles() {
        for (int i = 0; i < 3; i++) {
            final var packet = toClient("LEVEL_PARTICLES");
            final String name = particle();
            if (isOld) number(packet, ofServer.getMappingData().getParticleMappings().id(name));
            packet.writeBoolean(true);
            for (int one = 0; one < 3; one++) packet.writeDouble(random.nextInt(100));
            for (int one = 0; one < 3; one++) packet.writeFloat(random.nextInt(5) / 4F);
            packet.writeFloat(random.nextInt(2));
            packet.writeInt(random.nextInt(2));
            if (isOld) content(packet, name);
            else particle(packet, name);
        }
    }

    /** What they wear on their body is another slot, and for llamas a color, and only horses had a strength to jump with */
    private void animals() {
        spawn(LLAMA, random.nextBoolean() ? "llama" : "trader_llama");
        spawn(HORSE, random.nextBoolean() ? "horse" : "pig");
        for (final int id : new int[]{LLAMA, HORSE}) {
            final var worn = toClient("SET_EQUIPMENT");
            number(worn, id);
            final boolean isMore = random.nextBoolean();
            if (isMore) number(worn.writeByte(random.nextInt(7) | 0x80), 0);
            worn.writeByte(6);
            if (random.nextInt(4) == 0) number(worn, 0);
            else number(worn, 1, random.nextInt(440, 465), 0, 0);
            final var attributes = toClient("UPDATE_ATTRIBUTES");
            final int count = random.nextInt(1, 4);
            number(attributes, id, count);
            for (int i = 0; i < count; i++) {
                number(attributes, random.nextBoolean() ? Attributes1_20_5.keyToId("generic.jump_strength") : random.nextInt(22));
                attributes.writeDouble(1);
                final int modifiers = random.nextInt(3);
                number(attributes, modifiers);
                for (int one = 0; one < modifiers; one++) {
                    Types.UUID.write(attributes, new UUID(3, one));
                    attributes.writeDouble(one);
                    attributes.writeByte(random.nextInt(3));
                }
            }
        }
    }

    /** And banners, which have their patterns and owners in tags of another form */
    private void heads() {
        for (int i = 0; i < 6; i++) {
            final var packet = toClient("BLOCK_ENTITY_DATA");
            Types.BLOCK_POSITION1_14.write(packet, new BlockPosition(1, 2, 3));
            number(packet, random.nextInt(44));
            Types.TRUSTED_COMPOUND_TAG.write(packet, tags.blockEntity(random.nextBoolean() ? "skull" : "banner"));
        }
    }

    /** What a villager wants, with data that says nothing */
    private void offers() {
        final var packet = toClient("MERCHANT_OFFERS");
        final int count = random.nextInt(1, 5);
        number(packet, 1, count);
        for (int i = 0; i < count; i++) {
            cost(packet);
            items.write(packet, false);
            final boolean isMore = random.nextInt(4) > 0;
            packet.writeBoolean(isMore);
            if (isMore) cost(packet);
            packet.writeBoolean(random.nextBoolean());
            packet.writeZero(4 * 6);
        }
        number(packet, 1, 0);
        packet.writeZero(2);
    }

    private void cost(final ByteBuf packet) {
        number(packet, random.nextInt(1, 1300), random.nextInt(1, 65));
        final int kinds = random.nextInt(32);
        number(packet, Integer.bitCount(kinds));
        if ((kinds & 1) != 0) number(packet, 7, 0); // Lore
        if ((kinds & 2) != 0) number(packet, 9, 0, 1); // Enchantments, and that they are seen
        if ((kinds & 4) != 0) number(packet, 12, 0, 1); // Attributes
        if ((kinds & 8) != 0) number(packet, 16, random.nextInt(2)); // What a repair costs
        if ((kinds & 16) != 0) number(packet, 7 - 4, random.nextInt(2)); // Damage
    }
}
