import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.ShortTag;
import com.viaversion.nbt.tag.StringTag;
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
import java.util.random.RandomGenerator;

/** What the steps from 1.17 to 1.18 and back only do for few packets: books, numbers of the state of a container, great levels of enchantments, and barriers as particles. */
final class Around1_18 {
    private static final int BLOCK_MARKER = 3;
    private final RandomGenerator random;
    private final Protocol<?, ?, ?, ?> ofServer;
    private final Protocol<?, ?, ?, ?> ofClient;
    private final ProtocolVersion client;
    private final ProtocolVersion server;
    private final List<Around1_19_3.Said> all = new ArrayList<>();

    Around1_18(final RandomGenerator random, final Protocol<?, ?, ?, ?> ofServer, final Protocol<?, ?, ?, ?> ofClient, final ProtocolVersion client, final ProtocolVersion server) {
        this.random = random;
        this.ofServer = ofServer;
        this.ofClient = ofClient;
        this.client = client;
        this.server = server;
    }

    /** Whether one of both is before 1.18 */
    static boolean isMeant(final ProtocolVersion client, final ProtocolVersion server) {
        return client.olderThan(ProtocolVersion.v1_18) || server.olderThan(ProtocolVersion.v1_18);
    }

    List<Around1_19_3.Said> packets() {
        all.clear();
        switch (random.nextInt(4)) {
            case 0 -> book();
            case 1 -> container();
            case 2 -> marker();
            default -> markerOfCloud();
        }
        return List.copyOf(all);
    }

    private ByteBuf toClient(final String name) {
        return add(Direction.CLIENTBOUND, ofServer.getPacketTypesProvider().unmappedClientboundType(State.PLAY, name).getId());
    }

    private ByteBuf toServer(final String name) {
        return add(Direction.SERVERBOUND, ofClient.getPacketTypesProvider().unmappedServerboundType(State.PLAY, name).getId());
    }

    private ByteBuf add(final Direction direction, final int id) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, id);
        all.add(new Around1_19_3.Said(direction, packet));
        return packet;
    }

    /** An item until 1.17, and only its texts since 1.17.1 */
    private void book() {
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_5) || client.olderThan(ProtocolVersion.v1_13)) return;
        final int pages = random.nextInt(12) == 0 ? 203 : random.nextInt(4);
        final boolean isSigned = random.nextBoolean();
        final var edit = toServer("EDIT_BOOK");
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_17_1)) {
            Types.VAR_INT.writePrimitive(edit, random.nextInt(9));
            Types.VAR_INT.writePrimitive(edit, pages);
            for (int i = 0; i < pages; i++) Types.STRING.write(edit, page(i, 8192));
            edit.writeBoolean(isSigned);
            if (isSigned) Types.STRING.write(edit, page(0, 128));
            return;
        }
        final var tag = new CompoundTag();
        if (random.nextInt(6) != 0) {
            final var texts = new ListTag<>(StringTag.class);
            for (int i = 0; i < pages; i++) texts.add(new StringTag(page(i, random.nextInt(8) == 0 ? 8200 : 20)));
            tag.put("pages", texts);
        }
        if (random.nextInt(3) != 0) tag.putString("title", page(0, random.nextInt(4) == 0 ? 140 : 20));
        final Item item = random.nextInt(8) == 0 ? null : new DataItem(942, (byte) 1, random.nextInt(8) == 0 ? null : tag);
        Around1_14.item(client).write(edit, item);
        edit.writeBoolean(isSigned);
        Types.VAR_INT.writePrimitive(edit, random.nextInt(9));
    }

    private String page(final int number, final int length) {
        return random.nextInt(20) == 0 ? "a".repeat(length) : "page \u00e4 " + number;
    }

    /** What the server puts into a container, and what the client does with it */
    private void container() {
        for (int i = random.nextInt(1, 6); i > 0; i--) {
            switch (random.nextInt(6)) {
                case 0 -> toServer("CONTAINER_CLOSE").writeByte(random.nextInt(3));
                case 1 -> toClient("CONTAINER_CLOSE").writeByte(random.nextInt(3));
                case 2 -> click();
                case 3 -> {
                    final boolean isMouse = random.nextInt(4) == 0;
                    final var set = toClient("CONTAINER_SET_SLOT").writeByte(isMouse ? -1 : random.nextInt(3));
                    state(set);
                    Around1_14.item(server).write(set.writeShort(isMouse ? -1 : 1), item());
                }
                case 4 -> {
                    final var set = toClient("CONTAINER_SET_CONTENT").writeByte(random.nextInt(3));
                    state(set);
                    final Item[] items = {item(), null, item()};
                    if (server.olderThan(ProtocolVersion.v1_17_1)) {
                        (Around1_14.isBefore1_13(server) ? Types.ITEM1_8_SHORT_ARRAY : server.olderThan(ProtocolVersion.v1_13_2) ? Types.ITEM1_13_SHORT_ARRAY : Types.ITEM1_13_2_SHORT_ARRAY).write(set, items);
                    } else {
                        Types.ITEM1_13_2_ARRAY.write(set, items);
                        Around1_14.item(server).write(set, item());
                    }
                }
                default -> {
                    if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) return;
                    Around1_14.item(client).write(toServer("SET_CREATIVE_MODE_SLOT").writeShort(1), item());
                }
            }
        }
    }

    private void click() {
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) return;
        final var click = toServer("CONTAINER_CLICK").writeByte(random.nextInt(3));
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_17_1)) Types.VAR_INT.writePrimitive(click, random.nextInt(5));
        final boolean isPlain = random.nextBoolean();
        click.writeShort(isPlain ? 1 : List.of(1, -1, -999).get(random.nextInt(3))).writeByte(isPlain ? 0 : random.nextInt(5));
        if (client.olderThan(ProtocolVersion.v1_17)) click.writeShort(random.nextInt());
        Types.VAR_INT.writePrimitive(click, random.nextBoolean() ? 0 : random.nextInt(6));
        if (client.olderThan(ProtocolVersion.v1_17)) {
            Around1_14.item(client).write(click, item());
            return;
        }
        Types.VAR_INT.writePrimitive(click, 1);
        Around1_14.item(client).write(click.writeShort(2), item());
        Around1_14.item(client).write(click, item());
    }

    private void state(final ByteBuf packet) {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_17_1)) Types.VAR_INT.writePrimitive(packet, random.nextInt(random.nextInt(8) == 0 ? Integer.MAX_VALUE : 100));
    }

    /** With levels that a client since 1.17.1 doesn't show, or what became of them when it comes back */
    private Item item() {
        if (random.nextInt(5) == 0) return null;
        if (random.nextInt(4) == 0) return map();
        final var tag = new CompoundTag();
        for (final String name : List.of("Enchantments", "StoredEnchantments")) {
            if (random.nextInt(3) == 0) continue;
            final var enchantments = new ListTag<>(CompoundTag.class);
            for (int i = random.nextInt(3); i > 0; i--) {
                final var enchantment = new CompoundTag();
                if (random.nextInt(6) != 0) enchantment.putString("id", List.of("minecraft:sharpness", "a:b", "smite").get(random.nextInt(3)));
                if (random.nextInt(8) != 0) enchantment.put("lvl", random.nextInt(5) == 0 ? new IntTag(70000) : new ShortTag(new short[]{1, 255, 256, 1000, -1}[random.nextInt(5)]));
                enchantments.add(enchantment);
            }
            tag.put(name, enchantments);
        }
        if (random.nextInt(3) == 0) tag.putInt("HideFlags", new int[]{0, 1, 32, 33, 4}[random.nextInt(5)]);
        if (random.nextInt(3) == 0) tag.put("display", display());
        for (final String name : List.of("Enchantments", "StoredEnchantments", "HideFlags", "display")) {
            if (random.nextInt(4) != 0) continue;
            tag.put("VV|Protocol1_17To1_17_1|" + name, name.equals("display") ? display() : name.equals("HideFlags") ? new IntTag(random.nextInt(3)) : new ByteTag((byte) 1));
        }
        return new DataItem(1, (byte) 1, tag);
    }

    /** One without a number shows nothing since 1.17 */
    private Item map() {
        final var tag = new CompoundTag();
        if (random.nextInt(3) == 0) tag.putInt("map", 3);
        if (random.nextInt(3) == 0) tag.putBoolean("VV|Protocol1_16_4To1_17|map", true);
        if (random.nextInt(3) == 0) tag.putInt("a", 1);
        return new DataItem(random.nextBoolean() ? 733 : 847, (byte) random.nextInt(1, 65), random.nextInt(3) == 0 ? null : tag);
    }

    private CompoundTag display() {
        final var display = new CompoundTag();
        if (random.nextBoolean()) return display;
        final var lore = new ListTag<>(StringTag.class);
        for (int i = random.nextInt(3); i > 0; i--) lore.add(new StringTag("{\"text\":\"line\"}"));
        display.put("Lore", lore);
        return display;
    }

    /** A barrier and a light were particles of their own, and are one with a block since 1.18 */
    private void marker() {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_19)) return;
        final var particles = toClient("LEVEL_PARTICLES");
        particles.writeInt(random.nextInt(2, 4)).writeBoolean(random.nextBoolean());
        for (int i = 0; i < 3; i++) particles.writeDouble(i);
        for (int i = 0; i < 4; i++) particles.writeFloat(i);
        particles.writeInt(2);
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_18)) Types.VAR_INT.writePrimitive(particles, block());
    }

    private int block() {
        return List.of(7754, 7786, 1).get(random.nextInt(3));
    }

    /** The same in what a server says about a cloud */
    private void markerOfCloud() {
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_19)) return;
        final var data = toClient("SET_ENTITY_DATA");
        Types.VAR_INT.writePrimitive(data, random.nextInt(100, 104));
        data.writeByte(10);
        Types.VAR_INT.writePrimitive(data, 15);
        Types.VAR_INT.writePrimitive(data, random.nextInt(4) == 0 ? 0 : random.nextInt(2, BLOCK_MARKER + 1));
        if (server.newerThanOrEqualTo(ProtocolVersion.v1_18)) Types.VAR_INT.writePrimitive(data, block());
        data.writeByte(0xff);
    }
}
