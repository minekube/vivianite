import com.viaversion.viaversion.api.protocol.AbstractProtocol;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.ProtocolPathEntry;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.packet.provider.PacketTypeMap;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import java.io.File;
import java.lang.reflect.Field;
import java.util.List;
import java.util.Map;

/**
 * Asks the running Via what each step registers: which packets it reads, and which only get another number.
 *
 * Lines: {@code step <client> <server> <class> <direction> <all> <read> <renumbered>} for the state PLAY, and
 * {@code chain <client> <server> <steps> <direction> <all> <never read> <readings>}, where the last one is the sum over all
 * packets of how many steps read each of them.
 */
public final class Steps {
    private static Field clientbound, serverbound, mappedType, mappedId;

    public static void main(final String[] args) throws Exception {
        final ProtocolManager manager = ViaHost.start(new File(args[0]));
        clientbound = field(AbstractProtocol.class, "clientboundMappings");
        serverbound = field(AbstractProtocol.class, "serverboundMappings");
        final String mappings = "com.viaversion.viaversion.api.protocol.packet.mapping.";
        mappedType = field(Class.forName(mappings + "PacketTypeMapping"), "mappedPacketType");
        mappedId = field(Class.forName(mappings + "PacketIdMapping"), "mappedPacketId");

        final List<ProtocolVersion> versions = ProtocolVersion.getProtocols().stream().filter(ProtocolVersion::isKnown).toList();
        for (final ProtocolVersion client : versions) {
            for (final ProtocolVersion server : versions) {
                final List<ProtocolPathEntry> path = manager.getProtocolPath(client, server);
                if (path == null) continue;
                if (path.size() == 1) for (final boolean toClient : new boolean[]{true, false}) step(client, server, path, toClient);
                if (client == versions.getLast() || server == versions.getLast()) {
                    for (final boolean toClient : new boolean[]{true, false}) chain(client, server, path, toClient);
                }
            }
        }
        System.exit(0);
    }

    private static void step(final ProtocolVersion client, final ProtocolVersion server, final List<ProtocolPathEntry> path, final boolean toClient) throws Exception {
        final Protocol<?, ?, ?, ?> protocol = path.getFirst().protocol();
        int read = 0, renumbered = 0;
        final var types = types(protocol, toClient);
        for (final PacketType type : types) {
            final PacketMapping mapping = mappings(protocol, toClient).mappedPacket(State.PLAY, type.getId());
            if (mapping == null) continue;
            if (mapping.handler() != null) read++;
            else if (next(mapping, type.getId()) != type.getId()) renumbered++;
        }
        print("step", client.getName(), server.getName(), protocol.getClass().getSimpleName(), direction(toClient), types.size(), read, renumbered);
    }

    private static void chain(final ProtocolVersion client, final ProtocolVersion server, final List<ProtocolPathEntry> path, final boolean toClient) throws Exception {
        // The path goes from the client to the server
        final List<ProtocolPathEntry> order = toClient ? path.reversed() : path;
        int never = 0, readings = 0;
        final var types = types(order.getFirst().protocol(), toClient);
        for (final PacketType type : types) {
            int id = type.getId(), reads = 0;
            for (final ProtocolPathEntry entry : order) {
                final PacketMapping mapping = mappings(entry.protocol(), toClient).mappedPacket(State.PLAY, id);
                if (mapping == null) continue;
                if (mapping.handler() != null) reads++;
                id = next(mapping, id);
                if (id == -1) break;
            }
            if (reads == 0) never++;
            readings += reads;
        }
        print("chain", client.getName(), server.getName(), path.size(), direction(toClient), types.size(), never, readings);
    }

    /** The number that the packet has after this step, or -1 if it doesn't exist there */
    private static int next(final PacketMapping mapping, final int id) throws Exception {
        if (mappedId.getDeclaringClass().isInstance(mapping)) return mappedId.getInt(mapping);
        final PacketType type = (PacketType) mappedType.get(mapping);
        return type == null ? -1 : type.getId();
    }

    private static java.util.Collection<? extends PacketType> types(final Protocol<?, ?, ?, ?> protocol, final boolean toClient) {
        final var provider = protocol.getPacketTypesProvider();
        final Map<State, ? extends PacketTypeMap<? extends PacketType>> all = toClient
            ? provider.unmappedClientboundPacketTypes() : provider.unmappedServerboundPacketTypes();
        final PacketTypeMap<? extends PacketType> play = all.get(State.PLAY);
        return play == null ? List.of() : play.types();
    }

    private static PacketMappings mappings(final Protocol<?, ?, ?, ?> protocol, final boolean toClient) throws Exception {
        return (PacketMappings) (toClient ? clientbound : serverbound).get(protocol);
    }

    private static Field field(final Class<?> type, final String name) throws Exception {
        final Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static String direction(final boolean toClient) {
        return toClient ? "to-client" : "to-server";
    }

    private static void print(final Object... columns) {
        System.out.println(String.join("\t", java.util.Arrays.stream(columns).map(String::valueOf).toList()));
    }
}
