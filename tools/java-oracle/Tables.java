import com.viaversion.viaversion.api.protocol.AbstractProtocol;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.packet.provider.PacketTypesProvider;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** What Via registers when it starts, without sending a packet through it */
final class Tables {
    private static final String MAPPINGS = "com.viaversion.viaversion.api.protocol.packet.mapping.";

    private Tables() {
    }

    /** {@code <client> <server> <number of steps> <hash of their classes>}, the client's step is first. All names would be 1 MB. */
    static void paths(final Path file, final ProtocolManager manager) throws Exception {
        final List<ProtocolVersion> versions = ProtocolVersion.getProtocols().stream().filter(ProtocolVersion::isKnown).toList();
        try (var out = new Answers(file)) {
            for (final ProtocolVersion client : versions) {
                for (final ProtocolVersion server : versions) {
                    final var path = manager.getProtocolPath(client, server);
                    if (path == null) {
                        out.line(client.getVersion(), server.getVersion(), "-", "-");
                        continue;
                    }
                    final String names = String.join(" ", path.stream().map(it -> it.protocol().getClass().getSimpleName()).toList());
                    out.line(client.getVersion(), server.getVersion(), path.size(), names.hashCode());
                }
            }
        }
    }

    /** {@code <class> <to-client|to-server> <state> <name>...}, the first name has the number 0 */
    static void packets(final Path file, final ProtocolManager manager) throws Exception {
        final Map<String, List<Object>> lines = new TreeMap<>();
        for (final Protocol<?, ?, ?, ?> protocol : manager.getProtocols()) {
            final var provider = protocol.getPacketTypesProvider();
            for (final var map : List.of(provider.unmappedClientboundPacketTypes(), provider.mappedClientboundPacketTypes())) {
                map.values().forEach(it -> add(lines, it.types(), "to-client"));
            }
            for (final var map : List.of(provider.unmappedServerboundPacketTypes(), provider.mappedServerboundPacketTypes())) {
                map.values().forEach(it -> add(lines, it.types(), "to-server"));
            }
        }
        final PacketTypesProvider<?, ?, ?, ?> base = manager.getBaseProtocol().getPacketTypesProvider();
        base.unmappedClientboundPacketTypes().values().forEach(it -> add(lines, it.types(), "to-client"));
        base.unmappedServerboundPacketTypes().values().forEach(it -> add(lines, it.types(), "to-server"));
        try (var out = new Answers(file)) {
            lines.values().forEach(it -> out.line(it.toArray()));
        }
    }

    private static void add(final Map<String, List<Object>> lines, final Collection<? extends PacketType> types, final String direction) {
        if (types.isEmpty()) return;
        final PacketType first = types.iterator().next();
        final String name = ((Enum<?>) first).getDeclaringClass().getSimpleName();
        final PacketType[] sorted = types.stream().sorted(java.util.Comparator.comparingInt(PacketType::getId)).toArray(PacketType[]::new);
        final List<Object> line = new ArrayList<>(List.of(name, direction, first.state()));
        for (int i = 0; i < sorted.length; i++) {
            if (sorted[i].getId() != i) throw new IllegalStateException(name + " has no packet " + i);
            line.add(sorted[i].getName());
        }
        final List<Object> before = lines.put(name, line);
        if (before != null && !before.equals(line)) throw new IllegalStateException("Two sets of packets are called " + name);
    }

    /** {@code <class> <to-client|to-server> <state> <id> <new id, or "-" if there is none> <read|renumber>} */
    static void handlers(final Path file, final ProtocolManager manager) throws Exception {
        final Field clientbound = field(AbstractProtocol.class, "clientboundMappings");
        final Field serverbound = field(AbstractProtocol.class, "serverboundMappings");
        final Field type = field(Class.forName(MAPPINGS + "PacketTypeMapping"), "mappedPacketType");
        final Field id = field(Class.forName(MAPPINGS + "PacketIdMapping"), "mappedPacketId");
        final Map<String, Protocol<?, ?, ?, ?>> protocols = new TreeMap<>();
        manager.getProtocols().forEach(it -> protocols.put(it.getClass().getSimpleName(), it));
        protocols.put(manager.getBaseProtocol().getClass().getSimpleName(), manager.getBaseProtocol());
        manager.getBaseProtocols(ProtocolVersion.v1_8, ProtocolVersion.v1_8).forEach(it -> protocols.put(it.getClass().getSimpleName(), it));
        manager.getBaseProtocols(null, ProtocolVersion.v26_4).forEach(it -> protocols.put(it.getClass().getSimpleName(), it));
        try (var out = new Answers(file)) {
            for (final var protocol : protocols.entrySet()) {
                for (final Field direction : List.of(clientbound, serverbound)) {
                    final PacketMappings mappings = (PacketMappings) direction.get(protocol.getValue());
                    for (final State state : State.values()) {
                        for (int from = 0; from < 256; from++) {
                            final PacketMapping mapping = mappings.mappedPacket(state, from);
                            if (mapping == null) continue;
                            final PacketType to = type.getDeclaringClass().isInstance(mapping) ? (PacketType) type.get(mapping) : null;
                            final Object number = id.getDeclaringClass().isInstance(mapping) ? id.get(mapping) : to == null ? "-" : to.getId();
                            // Some say it with a number that no packet has
                            final Object after = number.equals(-1) ? "-" : number;
                            out.line(protocol.getKey(), direction == clientbound ? "to-client" : "to-server", state, from, after,
                                mapping.handler() == null ? "renumber" : "read");
                        }
                    }
                }
            }
        }
    }

    static Field field(final Class<?> type, final String name) throws Exception {
        final Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }
}
