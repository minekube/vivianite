import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.viabackwards.protocol.v1_21_2to1_21.Protocol1_21_2To1_21;
import com.viaversion.viabackwards.protocol.v26_3to26_2.Protocol26_3To26_2;
import com.viaversion.viabackwards.protocol.v1_21_6to1_21_5.Protocol1_21_6To1_21_5;
import com.viaversion.viabackwards.protocol.v1_21_6to1_21_5.storage.ChestDialogStorage;
import com.viaversion.viabackwards.protocol.v1_21_6to1_21_5.storage.ClickEvents;
import com.viaversion.viaversion.api.data.MappingData;
import com.viaversion.viaversion.api.minecraft.RegistryEntry;
import com.viaversion.viaversion.api.minecraft.entities.EntityTypes1_20_5;
import com.viaversion.viaversion.api.minecraft.item.HashedStructuredItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.minecraft.item.StructuredItem;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.ProtocolPathEntry;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viabackwards.protocol.v1_20_5to1_20_3.Protocol1_20_5To1_20_3;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.Protocol1_20_3To1_20_5;
import com.viaversion.viaversion.protocols.v1_20to1_20_2.packet.ClientboundConfigurationPackets1_20_2;
import com.viaversion.viaversion.protocols.v1_20to1_20_2.packet.ServerboundConfigurationPackets1_20_2;
import com.viaversion.viaversion.protocols.v1_21to1_21_2.Protocol1_21To1_21_2;
import com.viaversion.viaversion.protocols.base.ClientboundLoginPackets;
import com.viaversion.viaversion.protocols.base.ServerboundLoginPackets;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.TreeMap;
import java.util.stream.Stream;

/**
 * Whole connections with made up packets between two versions.
 *
 * {@code session <client> <server>}, then for each packet {@code >to-client <packet>} or {@code >to-server <packet>}, or
 * {@code >tick <number of ticks>}, and what came
 * of it, see Session. A session ends with its first error.
 */
final class Sessions {
    private static final int TARGETS_PER_SESSION = 12;
    private static final java.util.Set<String> ASKS_SETTINGS = java.util.Set.of("Protocol1_20_3To1_20_5", "Protocol1_17To1_16_4", "Protocol1_13To1_12_2",
        "Protocol1_9To1_8", "Protocol1_8To1_9", "Protocol1_8To1_7_6_10");
    private static final int TRIES = 12;
    /** Names of entities of which steps change the data */
    private static final List<String> OFTEN = List.of("zombie", "player", "husk", "falling_block", "mannequin", "horse", "pig", "strider");
    /** Packets in which one of many kinds of things can stand */
    private static final Map<String, Integer> TIMES = Map.ofEntries(Map.entry("COMMANDS", 30), Map.entry("OPEN_SCREEN", 3), Map.entry("BLOCK_ENTITY_DATA", 2), Map.entry("UPDATE_ADVANCEMENTS", 2), Map.entry("PLAYER_CHAT", 3), Map.entry("SET_PLAYER_TEAM", 3), Map.entry("SET_TIME", 3),
        Map.entry("UPDATE_RECIPES", 4), Map.entry("RECIPE_BOOK_ADD", 4), Map.entry("PLACE_GHOST_RECIPE", 3), Map.entry("LEVEL_PARTICLES", 5), Map.entry("EXPLODE", 3), Map.entry("SET_ENTITY_DATA", 3));
    private static final Map<String, Integer> TIMES_TO_SERVER = Map.of("PLAYER_ACTION", 4, "ACCEPT_TELEPORTATION", 2);
    /** So many data are made for a place that a step looks at, with any type, as nobody can ask a step which one it wants */
    private static final int MEANT_DATA = 5;
    private static final java.util.Set<Object> USUAL = java.util.Set.of(Types.BYTE, Types.VAR_INT, Types.OPTIONAL_VAR_INT, Types.STRING, Types.BOOLEAN, Types.COMPOUND_TAG, Types.FLOAT,
        Types.COMPONENT, Types.OPTIONAL_COMPONENT);
    /** Where a mannequin has who it is */
    private static final int PROFILE = 17;
    /** The place of a filter that looks at all data of its entities */
    private static final int ANYWHERE = -1;
    /** Longer packets are random data with a large length in front, which says nothing more than a short one */
    private static final int MAX_BYTES = 3000;
    private static final List<String> WORDS = List.of("small", "medium", "large", "red", "brown", "fox");

    private record Packet(Direction direction, byte[] bytes) {
    }

    private record Target(State state, PacketType type, Direction direction) {
    }

    private final ProtocolManager manager;
    private final ProtocolVersion client, server;
    private final Answers out;
    private final Random random;
    private boolean isViaProxy;
    private final List<Dictionary> dictionaries;
    private final Tags tags;
    private final Before1_20_5 before;
    private final Around1_20_2 around1_20_2;
    private final Items items;
    /** What the ids of the server mean: those of its step, or of the next one if it doesn't change any */
    private final MappingData data;
    private final Meant meant;
    /** Ids of the server, and those that a step mentions */
    private final List<Integer> entityTypes = new ArrayList<>();
    private final List<Integer> often = new ArrayList<>();
    /** For clients that see dialogs as chests */
    private final Dialogs dialogs;
    /** Id of an entity of the server -> where a step looks at its data */
    private final Map<Integer, List<Integer>> places = new TreeMap<>();
    /** What came of the last packet that was written down, if it wasn't cancelled */
    private byte[] passed;
    /** Kind of packet -> how often it came through */
    private final Map<String, Integer> valid = new TreeMap<>();

    private Sessions(final ProtocolManager manager, final ProtocolVersion client, final ProtocolVersion server, final Answers out) throws Exception {
        this.manager = manager;
        this.client = client;
        this.server = server;
        this.out = out;
        this.random = new Random(client.getVersion() * 1000L + server.getVersion());
        // ViaBackwards uses the data of ViaVersion's step in the other direction
        this.dictionaries = Dictionary.of(Stream.of(manager.getProtocolPath(client, server), manager.getProtocolPath(server, client))
            .filter(Objects::nonNull).flatMap(List::stream).<Protocol<?, ?, ?, ?>>map(ProtocolPathEntry::protocol).toList());
        this.tags = new Tags(random, manager.getProtocolPath(client, server).stream().<Protocol<?, ?, ?, ?>>map(ProtocolPathEntry::protocol).toList());
        Inventing.hasOnlyNumbers = client.olderThan(ProtocolVersion.v1_8);
        if (server.olderThan(ProtocolVersion.v1_21_5)) tags.before1_21_5();
        this.before = new Before1_20_5(random, tags);
        before.knowsTrimItems = client.olderThan(ProtocolVersion.v1_21_5);
        this.around1_20_2 = new Around1_20_2(random, before, server);
        if (server.olderThan(ProtocolVersion.v1_20_5)) tags.before1_20_5(before);
        tags.addTranslations(dictionaries.getFirst().words());
        this.items = Items.of(manager.getProtocolPath(client, server).stream().<Protocol<?, ?, ?, ?>>map(ProtocolPathEntry::protocol).toList(), random, dictionaries, tags, server.olderThan(ProtocolVersion.v1_20_5) ? before : null);
        if (server.equalTo(ProtocolVersion.v1_20_5) && items != null) tags.wholeItems(() -> last == null ? null : items.shown(last));
        if (items != null) items.knowsTrimItems = client.olderThan(ProtocolVersion.v1_21_5);
        this.dialogs = manager.getProtocolPath(client, server).getFirst().protocol() instanceof Protocol1_21_6To1_21_5 ? new Dialogs(random, tags) : null;
        final var known = Stream.of(client, ProtocolVersion.v26_4).map(it -> manager.getProtocolPath(it, server));
        // The step to 1.12.2 knows little of what there is in 1.13
        this.data = (Around1_14.isBefore1_13(client) && !Around1_14.isBefore1_13(server) ? known.skip(1) : known)
            // There is none from a version to itself
            .filter(Objects::nonNull).map(List::reversed).flatMap(List::stream).map(it -> it.protocol().getMappingData()).filter(Objects::nonNull).findFirst().orElse(null);
        this.meant = new Meant(random, dictionaries, tags, serverProtocol(), data, client, server, items);
        if (Around1_14.isBefore(server)) {
            entityTypes.addAll(Around1_14.entityTypes(server));
            findPlaces();
            return;
        }
        if (data == null || data.getEntityMappings() == null) return;
        for (int id = 0; id < data.getEntityMappings().size(); id++) {
            final String name = data.getEntityMappings().identifier(id);
            if (name == null) continue;
            entityTypes.add(id);
            if (OFTEN.stream().anyMatch(name::endsWith)) often.add(id);
        }
        findPlaces();
    }

    @SuppressWarnings("unchecked")
    private void findPlaces() throws Exception {
        final var rewriter = serverProtocol().getEntityRewriter();
        if (!(rewriter instanceof com.viaversion.viaversion.rewriter.EntityRewriter<?, ?>)) return;
        final var field = com.viaversion.viaversion.rewriter.EntityRewriter.class.getDeclaredField("entityDataFilters");
        field.setAccessible(true);
        final var mappings = data == null ? null : data.getEntityMappings();
        for (final int id : new java.util.TreeSet<>(entityTypes)) {
            // Entities have the types of the newer version
            final var type = rewriter.typeFromId(!client.newerThan(server) ? id : Around1_14.isBefore(server) ? rewriter.newEntityId(id) : serverProtocol().getMappingData() != null ? mappings.getNewId(id) : id);
            if (type == null) continue;
            for (final var filter : (List<com.viaversion.viaversion.rewriter.entitydata.EntityDataFilter>) field.get(rewriter)) {
                if (filter.type() == null) continue;
                if (filter.filterFamily() ? !type.isOrHasParent(filter.type()) : type != filter.type()) continue;
                final var known = places.computeIfAbsent(id, it -> new ArrayList<>());
                final int index = Math.max(filter.index(), ANYWHERE);
                if (!known.contains(index)) known.add(index);
            }
        }
    }

    static void write(final Path file, final ProtocolManager manager, final String client, final String server, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            final var sessions = new Sessions(manager, ProtocolVersion.getClosest(client), ProtocolVersion.getClosest(server), out);
            final List<Target> targets = sessions.targets();
            for (int i = 0; i < effort; i++) {
                Collections.shuffle(targets, sessions.random);
                for (int from = 0; from < targets.size(); from += TARGETS_PER_SESSION) {
                    sessions.play(targets.subList(from, Math.min(from + TARGETS_PER_SESSION, targets.size())));
                }
            }
            if (sessions.asksSettings()) {
                sessions.isViaProxy = true;
                for (int i = 0; i < (effort + 3) / 4; i++) {
                    Collections.shuffle(targets, sessions.random);
                    for (int from = 0; from < targets.size(); from += TARGETS_PER_SESSION) {
                        sessions.play(targets.subList(from, Math.min(from + TARGETS_PER_SESSION, targets.size())));
                    }
                }
            }
            Settings.viaProxy(false);
            final List<String> never = Stream.concat(targets.stream().map(Sessions::name), LOGIN.stream().map(it -> "LOGIN " + it.getName())).distinct().filter(it -> !sessions.valid.containsKey(it)).toList();
            System.err.printf("%s on %s: %d kinds of packets, never valid: %s%n", client, server, targets.stream().distinct().count(), never);
        }
    }

    /** What {@link Registries} has, in front of a world, as clients before 1.20.2 get all registries together with it */
    static void writeRegistries(final Path file, final ProtocolManager manager, final String client, final String server) throws Exception {
        try (var out = new Answers(file)) {
            final var sessions = new Sessions(manager, ProtocolVersion.getClosest(client), ProtocolVersion.getClosest(server), out);
            sessions.isSafe = true;
            Settings.viaProxy(false);
            for (final var registries : new Registries(sessions.tags, sessions.server).sessions()) {
                if (!sessions.play(new ArrayList<>(), registries) && registries.stream().noneMatch(Registries.Registry::mayFail)) {
                    throw new IllegalStateException("The registries for " + client + " on " + server + " ended with an error");
                }
            }
        }
    }

    private boolean play(final List<Packet> played, final List<Registries.Registry> registries) {
        out.line("session", client.getVersion(), server.getVersion());
        if (!record(played, new Packet(Direction.SERVERBOUND, handshake(2))) || !invented(played, Direction.SERVERBOUND, 0, null)) return false;
        if (!invented(played, Direction.CLIENTBOUND, 2, null, player())) return false;
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2) && !invented(played, Direction.SERVERBOUND, 3, null)) return false;
        final PacketType type = configuration(Direction.CLIENTBOUND, "REGISTRY_DATA");
        final var dimensions = new RegistryEntry[]{new RegistryEntry("overworld", Tags.dimension(-64, 384)), new RegistryEntry("the_nether", Tags.dimension(0, 256)), new RegistryEntry("test:flat", Tags.dimension(0, 64))};
        if (!record(played, new Packet(Direction.CLIENTBOUND, registry(type, "dimension_type", dimensions)))) return false;
        for (final var it : registries) {
            final byte[] packet = registry(type, it.name(), it.entries());
            if (!record(played, new Packet(Direction.CLIENTBOUND, packet))) return false;
        }
        if (!finishConfiguration(played, Direction.CLIENTBOUND)) return false;
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2) && !finishConfiguration(played, Direction.SERVERBOUND)) return false;
        final PacketType login = serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "LOGIN");
        return invented(played, Direction.CLIENTBOUND, login.getId(), null, login(false));
    }

    /** Whether these are the two sides of a step that looks at one of the settings of {@link Settings#viaProxy} */
    private boolean asksSettings() {
        final var path = manager.getProtocolPath(client, server);
        return path.size() == 1 && ASKS_SETTINGS.contains(path.getFirst().protocol().getClass().getSimpleName());
    }

    private static String name(final Target target) {
        return target.state + " " + target.type.getName();
    }

    private List<Target> targets() {
        final var path = manager.getProtocolPath(client, server);
        final var fromServer = path.getLast().protocol().getPacketTypesProvider().unmappedClientboundPacketTypes();
        final var fromClient = clientProtocol().getPacketTypesProvider().unmappedServerboundPacketTypes();
        final List<Target> targets = new ArrayList<>();
        fromServer.forEach((state, types) -> types.types().forEach(it -> {
            final int times = TIMES.getOrDefault(it.getName(), 1);
            targets.addAll(Collections.nCopies(times, new Target(state, it, Direction.CLIENTBOUND)));
        }));
        fromClient.forEach((state, types) -> types.types().forEach(it ->
            targets.addAll(Collections.nCopies(TIMES_TO_SERVER.getOrDefault(it.getName(), 1), new Target(state, it, Direction.SERVERBOUND)))));
        for (final Direction direction : List.of(Direction.CLIENTBOUND, Direction.SERVERBOUND)) {
            if ((direction == Direction.CLIENTBOUND ? fromServer : fromClient).containsKey(State.CONFIGURATION)) continue;
            configuration(direction).forEach(it -> targets.add(new Target(State.CONFIGURATION, it, direction)));
        }
        targets.sort(java.util.Comparator.comparing((Target it) -> it.state).thenComparing(it -> it.direction).thenComparing(it -> it.type.getId()));
        return targets;
    }

    /** A login, some packets of the configuration, and some of the game */
    private void play(final List<Target> targets) {
        final List<Packet> played = new ArrayList<>();
        if (random.nextBoolean()) status();
        final boolean zoomsBiomes = random.nextInt(3) == 0;
        final boolean readsClicks = random.nextInt(3) > 0;
        Settings.viaProxy(isViaProxy);
        if (!isViaProxy) {
            Settings.zoomBiomes(zoomsBiomes);
            Settings.readClicks(readsClicks);
        }
        final List<Object> session = new ArrayList<>(List.of("session", client.getVersion(), server.getVersion()));
        if (isViaProxy) {
            session.add("via-proxy");
        } else {
            if (zoomsBiomes) session.add("zooms-biomes");
            if (readsClicks) session.add("reads-clicks");
        }
        out.line(session.toArray());
        if (!record(played, new Packet(Direction.SERVERBOUND, handshake(random.nextInt(4) == 0 ? 3 : 2)))) return;
        if (random.nextInt(20) == 0 && !login(played, ClientboundLoginPackets.KEY)) return; // Too early
        if (!invented(played, Direction.SERVERBOUND, 0, null)) return; // Hello
        for (int i = random.nextInt(4); i > 0; i--) {
            final var type = random.nextBoolean() ? ClientboundLoginPackets.LOGIN_DISCONNECT : LOGIN.get(random.nextInt(LOGIN.size()));
            if (!login(played, type)) return;
        }
        if (!invented(played, Direction.CLIENTBOUND, 2, null, player())) return; // Login finished
        if (server.olderThan(ProtocolVersion.v1_20_2) && client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) {
            if (!withoutConfiguration(played)) return;
        } else if (client.newerThanOrEqualTo(ProtocolVersion.v1_20_2)) {
            if (!invented(played, Direction.SERVERBOUND, 3, null)) return; // Login acknowledged
        }
        for (final byte[] packet : registries()) {
            if (!record(played, new Packet(Direction.CLIENTBOUND, packet))) return;
        }
        for (int i = random.nextInt(5); i > 0; i--) {
            if (!meantRegistry(played)) return;
        }
        if (dialogs != null && !aboutDialogs(played, State.CONFIGURATION)) return;
        if (!all(played, targets, State.CONFIGURATION)) return;
        if (client.olderThan(ProtocolVersion.v1_20_2) && !early(played)) return;
        if (session(played).getProtocolInfo().getServerState() == State.CONFIGURATION) {
            if (!finishConfiguration(played, Direction.CLIENTBOUND)) return;
        }
        if (session(played).getProtocolInfo().getClientState() == State.CONFIGURATION) {
            if (!finishConfiguration(played, Direction.SERVERBOUND)) return;
        }
        // Most of what follows needs a world
        final PacketType login = serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "LOGIN");
        final boolean hasWorld = server.olderThan(ProtocolVersion.v1_20_2) && client.newerThanOrEqualTo(ProtocolVersion.v1_20_2);
        if (!hasWorld && session(played).getProtocolInfo().getServerState() == State.PLAY && !invented(played, Direction.CLIENTBOUND, login.getId(), null, login(false))) return;
        final int inventory = random.nextInt(TARGETS_PER_SESSION);
        if (!all(played, targets.subList(0, Math.min(inventory, targets.size())), State.PLAY)) return;
        if (Around1_20_2.isMeant(client, server) && random.nextInt(3) == 0 && !configurationAgain(played)) return;
        if (server.olderThan(ProtocolVersion.v1_8)) {
            for (final var it : new Around1_7(random, serverProtocol(), clientProtocol(), 7, null, null).packetsOf1_7()) if (!all(played, it.direction(), List.of(it.packet()))) return;
        } else if (!inventory(played) || !dialogs(played) || !moves(played) || !recipes(played) || !entities(played) || !chunks(played) || !around1_20_5(played) || !signs(played) || !around1_19_4(played) || !server1_8(played) || !around1_7(played) || !around1_19_3(played) || !around1_19(played) || !around1_18(played) || !around1_17(played) || !around1_16(played) || !around1_14(played) || !around1_13(played) || !around1_9(played) || !around1_8(played)) {
            return;
        }
        all(played, targets.subList(Math.min(inventory, targets.size()), targets.size()), State.PLAY);
    }

    private byte[] login(final boolean isAgain) {
        return server.olderThan(ProtocolVersion.v1_20_2) ? around1_20_2.login(isAgain) : meant.always("LOGIN");
    }

    private byte[] beginning(final String packet) {
        final byte[] made = Around1_20_2.isMeant(client, server) ? around1_20_2.beginning(packet) : new byte[0];
        if (packet.equals("RESPAWN") && server.olderThan(ProtocolVersion.v1_19)) return around1_20_2.respawn();
        return made.length > 0 ? made : packet.equals("LOGIN") && server.olderThan(ProtocolVersion.v1_20_2) ? around1_20_2.login(true) : meant.beginning(packet);
    }

    /** Who has logged in. Until 1.15.2 the id was a text, which nobody makes up by chance. */
    private byte[] player() {
        final ByteBuf made = Unpooled.buffer();
        if (server.olderThan(ProtocolVersion.v1_16) && random.nextInt(30) != 0) {
            Types.STRING.write(made, new java.util.UUID(random.nextLong(), random.nextLong()).toString());
            Types.STRING.write(made, "a");
        }
        return ByteBufUtil.getBytes(made);
    }

    /** A server that has no configuration for a client that waits for one: what it says goes on as a packet of the configuration, or waits */
    private boolean withoutConfiguration(final List<Packet> played) {
        if (!later(played, random.nextInt(4), false)) return false;
        if (!invented(played, Direction.SERVERBOUND, 3, null)) return false; // Login acknowledged
        if (!later(played, random.nextInt(6), true)) return false;
        final PacketType login = serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "LOGIN");
        if (!invented(played, Direction.CLIENTBOUND, login.getId(), null, login(false))) return false;
        return later(played, random.nextInt(6), true);
    }

    /** A session of the same versions that is in the game, for packets that nobody reads yet */
    private List<Packet> inGame() {
        final List<Packet> all = new ArrayList<>();
        all.add(new Packet(Direction.SERVERBOUND, handshake(2)));
        for (final int[] step : new int[][]{{0, 0}, {1, 2}, {0, 3}}) {
            final Direction direction = step[0] == 0 ? Direction.SERVERBOUND : Direction.CLIENTBOUND;
            final var body = new Inventing(random, MAX_BYTES, dictionaries, tags, null);
            if (step[1] == 2) body.writeBytes(player());
            all.add(new Packet(direction, session(all).invent(direction, step[1], body)));
        }
        final var login = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "LOGIN")).writeBytes(new Around1_20_2(random, before, server).login(false));
        all.add(new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(login)));
        all.add(new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(packet(configuration(Direction.SERVERBOUND, "FINISH_CONFIGURATION")))));
        return all;
    }

    private boolean hasFlooded;

    /** So many packets of either side while the client isn't in the game */
    private boolean later(final List<Packet> played, final int count, final boolean isConfiguration) {
        final var fromServer = serverProtocol().getPacketTypesProvider().unmappedClientboundPacketTypes().get(State.PLAY);
        final var fromClient = configuration(Direction.SERVERBOUND);
        final var game = count == 0 ? null : inGame();
        for (int i = 0; i < count; i++) {
            if (session(played).getProtocolInfo().getServerState() != State.PLAY) return true;
            if (isConfiguration && random.nextBoolean()) {
                if (last.getProtocolInfo().getClientState() != State.CONFIGURATION) return true;
                final String name = Around1_20_2.TO_SERVER.get(random.nextInt(Around1_20_2.TO_SERVER.size()));
                final var type = random.nextInt(4) == 0 ? fromClient.get(random.nextInt(fromClient.size())) : configuration(Direction.SERVERBOUND, name);
                if (type == null || type.getName().equals("FINISH_CONFIGURATION") && random.nextInt(4) != 0) continue;
                if (!invented(played, Direction.SERVERBOUND, type.getId(), new Target(State.CONFIGURATION, type, Direction.SERVERBOUND), beginning(type.getName()))) return false;
                if (type.getName().equals("PONG") && !hasFlooded) {
                    // More than may wait
                    hasFlooded = true;
                    final var pong = new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(packet(type).writeInt(1)));
                    for (int one = 0; one < 1001; one++) if (!record(played, pong)) return false;
                }
                continue;
            }
            final var type = random.nextBoolean() ? fromServer.types().stream().skip(random.nextInt(fromServer.types().size())).findFirst().orElseThrow()
                : fromServer.typeByName(Around1_20_2.TO_CLIENT.get(random.nextInt(Around1_20_2.TO_CLIENT.size())));
            if (type == null || type.getName().equals("LOGIN")) continue;
            for (int tries = 0; tries < TRIES; tries++) {
                final byte[] beginning = beginning(type.getName());
                final var body = new Inventing(random, MAX_BYTES + beginning.length, dictionaries, tags, items);
                body.writeBytes(beginning);
                final byte[] packet = session(game).invent(Direction.CLIENTBOUND, type.getId(), body);
                if (!isWorth(game, Direction.CLIENTBOUND, packet) || !isWorth(played, Direction.CLIENTBOUND, packet, false)) continue;
                if (!record(played, new Packet(Direction.CLIENTBOUND, packet))) return false;
                break;
            }
        }
        return true;
    }

    /** What a client that knows no configuration says while the server is there */
    private boolean early(final List<Packet> played) {
        final var types = clientProtocol().getPacketTypesProvider();
        for (int i = random.nextInt(5); i > 0; i--) {
            if (session(played).getProtocolInfo().getServerState() != State.CONFIGURATION) return true;
            final String name = Around1_20_2.TO_SERVER.get(random.nextInt(Around1_20_2.TO_SERVER.size()));
            // There is no pong before 1.17
            final PacketType type = types.unmappedServerboundType(State.PLAY, name);
            if (type != null && !invented(played, Direction.SERVERBOUND, type.getId(), null, beginning(name))) return false;
        }
        return true;
    }

    /** The server sends another world, or wants to configure again */
    private boolean configurationAgain(final List<Packet> played) {
        final var info = session(played).getProtocolInfo();
        if (info.getServerState() != State.PLAY || info.getClientState() != State.PLAY) return true;
        final var types = serverProtocol().getPacketTypesProvider();
        final var ofClient = clientProtocol().getPacketTypesProvider();
        final PacketType login = types.unmappedClientboundType(State.PLAY, "LOGIN");
        if (server.olderThan(ProtocolVersion.v1_20_2)) {
            if (!invented(played, Direction.CLIENTBOUND, login.getId(), null, login(true))) return false;
            if (client.olderThan(ProtocolVersion.v1_20_2) || !later(played, random.nextInt(4), false)) return client.olderThan(ProtocolVersion.v1_20_2);
            final var acknowledged = ofClient.unmappedServerboundType(State.PLAY, "CONFIGURATION_ACKNOWLEDGED");
            if (!record(played, new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(packet(acknowledged))))) return false;
            if (session(played).getProtocolInfo().getClientState() != State.CONFIGURATION) return true;
            if (!later(played, random.nextInt(6), true)) return false;
        } else {
            if (!invented(played, Direction.CLIENTBOUND, types.unmappedClientboundType(State.PLAY, "START_CONFIGURATION").getId(), null)) return false;
            if (!early(played)) return false;
            for (final byte[] packet : registries()) if (!record(played, new Packet(Direction.CLIENTBOUND, packet))) return false;
            if (!all(played, targets(), State.CONFIGURATION) || !early(played)) return false;
            if (session(played).getProtocolInfo().getServerState() == State.CONFIGURATION && !finishConfiguration(played, Direction.CLIENTBOUND)) return false;
        }
        if (session(played).getProtocolInfo().getClientState() == State.CONFIGURATION && !finishConfiguration(played, Direction.SERVERBOUND)) return false;
        if (session(played).getProtocolInfo().getServerState() != State.PLAY || server.olderThan(ProtocolVersion.v1_20_2)) return true;
        return invented(played, Direction.CLIENTBOUND, login.getId(), null, login(true));
    }

    /** Somebody only looks at the server */
    private void status() {
        final List<Packet> played = new ArrayList<>();
        out.line("session", client.getVersion(), server.getVersion());
        if (!record(played, new Packet(Direction.SERVERBOUND, handshake(1)))) return;
        if (!record(played, new Packet(Direction.SERVERBOUND, new byte[]{0}))) return;
        final ByteBuf response = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(response, 0);
        Types.STRING.write(response, random.nextInt(8) == 0 ? new Json(random).any() : Around1_16.isMeant(client, server) && random.nextBoolean() ? Around1_16.status(random, server) : new Json(random).status(tags.text(1, false), server.getVersion()));
        if (!record(played, new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(response)))) return;
        final byte[] ping = {1, 1, 2, 3, 4, 5, 6, 7, 8};
        if (record(played, new Packet(Direction.SERVERBOUND, ping))) record(played, new Packet(Direction.CLIENTBOUND, ping));
    }

    /** What can come between the name of the player and the end of the login */
    private boolean login(final List<Packet> played, final PacketType type) {
        final boolean isKey = type == ClientboundLoginPackets.KEY;
        final byte[] body;
        if (isKey) {
            final ByteBuf key = Unpooled.buffer();
            final boolean isNew = server.newerThanOrEqualTo(ProtocolVersion.v26_4);
            if (isNew) key.writeLong(random.nextLong());
            Types.STRING.write(key, random.nextBoolean() ? "" : "server");
            Types.BYTE_ARRAY_PRIMITIVE.write(key, random.nextInt(10) == 0 ? new byte[]{1, 2, 3} : isNew ? LoginKeys.x25519().getPublic().getEncoded() : LoginKeys.rsa());
            if (!isNew) Types.BYTE_ARRAY_PRIMITIVE.write(key, new byte[random.nextInt(8) == 0 ? 200 : 4]);
            key.writeBoolean(random.nextBoolean());
            body = ByteBufUtil.getBytes(key);
        } else if (type == ClientboundLoginPackets.LOGIN_DISCONNECT) {
            final ByteBuf text = Unpooled.buffer();
            Types.STRING.write(text, new Json(random).of(tags.text(3, false)));
            body = ByteBufUtil.getBytes(text);
        } else if (type == ClientboundLoginPackets.CUSTOM_QUERY && random.nextBoolean()) {
            // How a proxy asks who the player is, up to the version that both of them speak
            final ByteBuf query = Unpooled.buffer();
            Types.VAR_INT.writePrimitive(query, random.nextInt(4));
            Types.STRING.write(query, "velocity:player_info");
            query.writeBytes(new byte[][]{{}, {1}, {2}, {4}, {-1}, {4, 5}}[random.nextInt(6)]);
            body = ByteBufUtil.getBytes(query);
        } else {
            body = new byte[0];
        }
        final Direction direction = type.direction();
        for (int i = 0; i < TRIES; i++) {
            final byte[] packet = session(played).invent(direction, type.getId(), (Inventing) new Inventing(random, MAX_BYTES + body.length, dictionaries, tags, null).writeBytes(body));
            if (!isWorth(played, direction, packet)) continue;
            if (!record(played, new Packet(direction, packet))) return false;
            valid.merge("LOGIN " + type.getName(), 1, Integer::sum);
            return true;
        }
        return true;
    }

    private static final List<PacketType> LOGIN = Stream.of(ClientboundLoginPackets.values(), ServerboundLoginPackets.values()).<PacketType>flatMap(Arrays::stream)
        .filter(it -> it != ClientboundLoginPackets.LOGIN_FINISHED && it != ServerboundLoginPackets.LOGIN_ACKNOWLEDGED).toList();

    /** The step that knows what the client sends. 1.14.2 to 1.14.4 don't have any, as nothing of it is new for them. */
    private Protocol<?, ?, ?, ?> clientProtocol() {
        for (final var it : manager.getProtocolPath(client, server)) {
            if (it.protocol().getPacketTypesProvider().unmappedServerboundPacketTypes().containsKey(State.PLAY)) return it.protocol();
        }
        return manager.getProtocol(com.viaversion.viabackwards.protocol.v1_14_1to1_14.Protocol1_14_1To1_14.class);
    }

    private Protocol<?, ?, ?, ?> serverProtocol() {
        return manager.getProtocolPath(client, server).getLast().protocol();
    }

    /** The dimensions and biomes of the server, without which no world can begin */
    private List<byte[]> registries() {
        final PacketType type = configuration(Direction.CLIENTBOUND, "REGISTRY_DATA");
        if (type == null) return List.of();
        if (server.olderThan(ProtocolVersion.v1_20_5)) {
            final ByteBuf packet = packet(type);
            Types.COMPOUND_TAG.write(packet, before.registries());
            return List.of(ByteBufUtil.getBytes(packet));
        }
        // An old client doesn't know the entries itself
        final CompoundTag unknown = client.olderThan(ProtocolVersion.v1_20_5) ? new CompoundTag() : null;
        final var dimensions = new RegistryEntry[]{
            new RegistryEntry("minecraft:overworld", random.nextBoolean() ? unknown : tags.dimensionWithLight(-64, 384)),
            new RegistryEntry("the_nether", tags.dimensionWithLight(0, 256)),
            new RegistryEntry("test:flat", tags.dimensionWithLight(16 * random.nextInt(-4, 4), 16 * random.nextInt(1, 5))),
        };
        final var biomes = new RegistryEntry[random.nextInt(1, 80)];
        Arrays.setAll(biomes, it -> new RegistryEntry("test:biome_" + it, unknown == null ? null : biome()));
        final List<byte[]> packets = new ArrayList<>(List.of(registry(type, "minecraft:dimension_type", dimensions), registry(type, "minecraft:worldgen/biome", biomes)));
        packets.add(registry(type, "world_clock", new RegistryEntry[]{new RegistryEntry("minecraft:overworld", unknown), new RegistryEntry("the_end", unknown)}));
        // Items have ids of these, and Via can only hash those that it knows
        if (random.nextInt(8) != 0) {
            for (final String name : Components.REGISTRIES) {
                final var entries = new RegistryEntry[8];
                final var known = random.nextBoolean() ? Components.KNOWN.getOrDefault(name, List.of()) : List.<String>of();
                Arrays.setAll(entries, it -> new RegistryEntry(it < known.size() ? known.get(it) : name + "_" + it, unknown == null ? null : entry()));
                packets.add(registry(type, name, entries));
            }
        }
        return packets;
    }

    private CompoundTag biome() {
        final var tag = new CompoundTag();
        tag.put("effects", random.nextInt(4) == 0 ? tags.biomeEffects() : new CompoundTag());
        return tag;
    }

    private static CompoundTag entry() {
        final var tag = new CompoundTag();
        tag.putString("template_item", "minecraft:stone");
        return tag;
    }

    /** One with entries as a server has them */
    private boolean meantRegistry(final List<Packet> played) {
        final PacketType type = configuration(Direction.CLIENTBOUND, "REGISTRY_DATA");
        if (type == null || server.olderThan(ProtocolVersion.v1_20_5)) return true;
        for (int i = 0; i < TRIES; i++) {
            final String name = random.nextInt(4) == 0 ? "enchantment" : Tags.REGISTRIES.get(random.nextInt(Tags.REGISTRIES.size()));
            final byte[] packet = registry(type, (random.nextBoolean() ? "minecraft:" : "") + name, tags.entries(name));
            if (isWorth(played, Direction.CLIENTBOUND, packet)) return record(played, new Packet(Direction.CLIENTBOUND, packet));
        }
        return true;
    }

    private static byte[] registry(final PacketType type, final String key, final RegistryEntry[] entries) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, type.getId());
        Types.STRING.write(packet, key);
        Types.REGISTRY_ENTRY_ARRAY.write(packet, entries);
        return ByteBufUtil.getBytes(packet);
    }

    /** The packets of the configuration, sorted by their ids. The steps next to 1.20 don't say which ones 1.20.2 has. */
    private List<PacketType> configuration(final Direction direction) {
        final boolean isToClient = direction == Direction.CLIENTBOUND;
        final var path = manager.getProtocolPath(client, server);
        final var types = isToClient ? path.getLast().protocol().getPacketTypesProvider().unmappedClientboundPacketTypes().get(State.CONFIGURATION)
            : clientProtocol().getPacketTypesProvider().unmappedServerboundPacketTypes().get(State.CONFIGURATION);
        if (types != null) return types.types().stream().sorted(java.util.Comparator.comparing(PacketType::getId)).map(it -> (PacketType) it).toList();
        if (!(isToClient ? server : client).equalTo(ProtocolVersion.v1_20_2)) return List.of();
        return isToClient ? List.of(ClientboundConfigurationPackets1_20_2.values()) : List.of(ServerboundConfigurationPackets1_20_2.values());
    }

    private PacketType configuration(final Direction direction, final String name) {
        return configuration(direction).stream().filter(it -> it.getName().equals(name)).findFirst().orElse(null);
    }

    private boolean finishConfiguration(final List<Packet> played, final Direction direction) {
        final PacketType finish = configuration(direction, "FINISH_CONFIGURATION");
        return finish == null || invented(played, direction, finish.getId(), null); // Whoever has no configuration has no end of it
    }

    private boolean all(final List<Packet> played, final List<Target> targets, final State state) {
        for (final Target target : targets) {
            if (target.state != state) continue;
            // Some packets change the state
            if (session(played).getProtocolInfo().getState(target.direction) != state) continue;
            if (!invented(played, target.direction, target.type.getId(), target, beginning(target.type.getName()))) return false;
            for (final String name : FOLLOWS.getOrDefault(target.type.getName(), List.of())) {
                if (session(played).getProtocolInfo().getState(target.direction) != state) break;
                for (final Target next : targets()) {
                    if (next.state != state || next.direction != target.direction || !next.type.getName().equals(name)) continue;
                    if (!invented(played, next.direction, next.type.getId(), next, meant.beginning(name))) return false;
                    break;
                }
            }
            if (target.direction != Direction.CLIENTBOUND || !target.type.getName().startsWith("RESOURCE_PACK") || session(played).getProtocolInfo().getClientState() != state) continue;
            for (final Target answer : targets()) {
                if (answer.state != state || answer.direction != Direction.SERVERBOUND || !answer.type.getName().equals("RESOURCE_PACK")) continue;
                if (!invented(played, answer.direction, answer.type.getId(), answer)) return false;
            }
        }
        return true;
    }

    /** What is sent right after something else, where a step waits for it */
    private static final Map<String, List<String>> FOLLOWS = Map.of("ACCEPT_TELEPORTATION", List.of("MOVE_PLAYER_POS_ROT"), "SET_DEFAULT_SPAWN_POSITION", List.of("GAME_EVENT"),
        "OPEN_SCREEN", List.of("CONTAINER_SET_DATA"), "PLAYER_ACTION", List.of("SWING", "PUNCH", "CLIENT_TICK_END", "SWING", "PUNCH", "CLIENT_TICK_END", "CLIENT_TICK_END"));

    /** The client gets items, puts them somewhere else and clicks on them */
    private boolean inventory(final List<Packet> played) {
        final var info = session(played).getProtocolInfo();
        if (items == null || info.getServerState() != State.PLAY || info.getClientState() != State.PLAY) return true;
        final var toClient = serverProtocol().getPacketTypesProvider();
        final var toServer = clientProtocol().getPacketTypesProvider();
        final var creative = packet(toClient.unmappedClientboundType(State.PLAY, "GAME_EVENT"));
        creative.writeByte(3); // Another game mode
        creative.writeFloat(random.nextInt(4) == 0 ? 0 : 1);
        if (!record(played, new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(creative)))) return false;
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            final var set = packet(toClient.unmappedClientboundType(State.PLAY, "CONTAINER_SET_SLOT"));
            slot(set);
            items.write(set, false);
            if (set.readableBytes() > 2 * MAX_BYTES || !isWorth(played, Direction.CLIENTBOUND, ByteBufUtil.getBytes(set))) continue;
            if (!record(played, new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(set)))) return false;
            if (passed == null) continue;
            final var got = Unpooled.wrappedBuffer(passed);
            for (int values = 0; values < 3; values++) Types.VAR_INT.readPrimitive(got);
            got.readShort();
            final Item item;
            try {
                item = items.ofClient().read(got);
            } catch (final RuntimeException e) {
                continue; // Lists have a limit only where they are read, so Via writes what no client accepts
            }
            final var put = packet(toServer.unmappedServerboundType(State.PLAY, "SET_CREATIVE_MODE_SLOT"));
            put.writeShort(1);
            // A click has everything, or the flags are seen that only Java remembers
            final Item changed = items.changed(item);
            final boolean hasHashes = client.newerThanOrEqualTo(ProtocolVersion.v1_21_5);
            (hasHashes ? items.ofClientWithLengths() : items.ofClient()).write(put, changed);
            if (isWorth(played, Direction.SERVERBOUND, ByteBufUtil.getBytes(put)) && !record(played, new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(put)))) return false;
            if (!hasHashes) {
                final var click = click(toServer.unmappedServerboundType(State.PLAY, "CONTAINER_CLICK"));
                items.ofClient().write(click, item);
                items.ofClient().write(click, random.nextBoolean() ? item : items.nothing());
                if (isWorth(played, Direction.SERVERBOUND, ByteBufUtil.getBytes(click)) && !record(played, new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(click)))) return false;
                continue;
            }
            final var hashed = items.hashed(session(played), item);
            if (hashed == null) continue;
            if (random.nextInt(4) == 0) hashed.setAmount(7);
            if (random.nextInt(4) == 0) hashed.dataHashesById().put(3, 5);
            final var click = click(toServer.unmappedServerboundType(State.PLAY, "CONTAINER_CLICK"));
            Types.HASHED_ITEM.write(click, hashed);
            Types.HASHED_ITEM.write(click, random.nextBoolean() ? hashed : HashedStructuredItem.empty());
            if (!record(played, new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(click)))) return false;
        }
        return true;
    }

    /** The dialogs that a server names, their tags, and the links, which are in some of them */
    private boolean aboutDialogs(final List<Packet> played, final State state) {
        final var types = serverProtocol().getPacketTypesProvider();
        final boolean isPlaying = state == State.PLAY;
        for (int i = 0; i < TRIES && !isPlaying; i++) {
            final byte[] packet = registry(types.unmappedClientboundType(state, "REGISTRY_DATA"), random.nextBoolean() ? "dialog" : "minecraft:dialog", dialogs.registry());
            if (!isWorth(played, Direction.CLIENTBOUND, packet)) continue;
            if (!record(played, new Packet(Direction.CLIENTBOUND, packet))) return false;
            break;
        }
        for (final String name : isPlaying ? List.of("SERVER_LINKS") : List.of("UPDATE_TAGS", "SERVER_LINKS", "SHOW_DIALOG", "SHOW_DIALOG")) {
            if (!isPlaying && random.nextInt(3) == 0) continue;
            for (int i = 0; i < TRIES; i++) {
                final ByteBuf packet = packet(types.unmappedClientboundType(state, name));
                switch (name) {
                    case "UPDATE_TAGS" -> dialogs.tags(packet);
                    case "SERVER_LINKS" -> dialogs.links(packet);
                    default -> dialogs.show(packet, isPlaying);
                }
                final byte[] bytes = ByteBufUtil.getBytes(packet);
                if (!isWorth(played, Direction.CLIENTBOUND, bytes)) continue;
                if (!record(played, new Packet(Direction.CLIENTBOUND, bytes))) return false;
                valid.merge(state + " " + name, 1, Integer::sum);
                break;
            }
        }
        return true;
    }

    /** Recipes, what the player knows of them, and clicks on them */
    private boolean recipes(final List<Packet> played) {
        final var toClient = serverProtocol().getPacketTypesProvider();
        final var toServer = clientProtocol().getPacketTypesProvider();
        final boolean hasDisplays = server.newerThanOrEqualTo(ProtocolVersion.v1_21_2);
        for (final String name : hasDisplays
            ? List.of("RECIPE_BOOK_ADD", "RECIPE_BOOK_ADD", "PLACE_GHOST_RECIPE", "PLACE_RECIPE", "RECIPE_BOOK_SEEN_RECIPE")
            : List.of("UPDATE_RECIPES", "RECIPE", "RECIPE", "RECIPE", "PLACE_GHOST_RECIPE", "PLACE_RECIPE", "RECIPE_BOOK_SEEN_RECIPE")) {
            final var info = session(played).getProtocolInfo();
            if (info.getServerState() != State.PLAY || info.getClientState() != State.PLAY) return true;
            final PacketType fromServer = toClient.unmappedClientboundType(State.PLAY, name);
            final PacketType type = fromServer != null ? fromServer : toServer.unmappedServerboundType(State.PLAY, name);
            if (type != null && !invented(played, type.direction(), type.getId(), null, meant.always(name))) return false;
        }
        return true;
    }

    /** The player walks, jumps, sneaks and steers a boat. Around 1.21.2 clients began to say more about that. */
    private boolean moves(final List<Packet> played) {
        final var steps = manager.getProtocolPath(client, server).stream().map(it -> it.protocol()).toList();
        final boolean isWaited = client.equalTo(ProtocolVersion.v1_21_2) && steps.stream().anyMatch(it -> it instanceof Protocol26_3To26_2);
        if (!isWaited && steps.stream().noneMatch(it -> it instanceof Protocol1_21_2To1_21 || it instanceof Protocol1_21To1_21_2)) return true;
        final var toClient = serverProtocol().getPacketTypesProvider();
        final var toServer = clientProtocol().getPacketTypesProvider();
        final double[] at = {random.nextInt(-100, 100), 64, random.nextInt(-100, 100)};
        final float[] looks = {random.nextInt(-180, 180), 0};
        if (client.equalTo(ProtocolVersion.v1_21) && random.nextInt(20) == 0 && !clearInventory(played)) return false;
        for (int i = random.nextInt(5, 30); i > 0; i--) {
            final var info = session(played).getProtocolInfo();
            if (info.getServerState() != State.PLAY || info.getClientState() != State.PLAY) return true;
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final int player = tracker == null || !tracker.hasClientEntityId() ? -1 : tracker.clientEntityId();
            final int action = random.nextInt(29);
            if (action >= 24) {
                final boolean isAlive = switch (action) {
                    case 26 -> server.olderThan(ProtocolVersion.v1_9) ? teleport(played, at, looks) : boat(played, player);
                    case 27 -> health(played, player);
                    case 28 -> invented(played, Direction.CLIENTBOUND, toClient.unmappedClientboundType(State.PLAY, "RESPAWN").getId(), null) && answer(played, at, looks);
                    default -> teleport(played, at, looks);
                };
                if (!isAlive) return false;
                continue;
            }
            final Packet packet;
            if (action < 6) {
                packet = ticks(random.nextInt(1, 4));
            } else if (action == 6 && server.olderThan(ProtocolVersion.v1_9)) {
                final var link = packet(toClient.unmappedClientboundType(State.PLAY, "SET_ENTITY_LINK"));
                link.writeInt(player).writeInt(random.nextInt(-1, 4)).writeByte(0);
                packet = new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(link));
            } else if (action == 6) {
                final var passengers = packet(toClient.unmappedClientboundType(State.PLAY, "SET_PASSENGERS"));
                Types.VAR_INT.writePrimitive(passengers, random.nextInt(4));
                Types.VAR_INT_ARRAY_PRIMITIVE.write(passengers, random.nextBoolean() ? new int[]{player} : new int[]{random.nextInt(4), 7});
                packet = new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(passengers));
            } else {
                final String name = action < 17 ? List.of("MOVE_PLAYER_POS", "MOVE_PLAYER_POS_ROT", "MOVE_PLAYER_ROT", "MOVE_PLAYER_STATUS_ONLY", "CLIENT_TICK_END").get(random.nextInt(5))
                    : action < 20 ? "PLAYER_COMMAND" : List.of("PLAYER_INPUT", "MOVE_VEHICLE", "PADDLE_BOAT", "PLAYER_INPUT").get(action - 20);
                final var type = toServer.unmappedServerboundType(State.PLAY, name);
                if (type == null) continue;
                final var body = packet(type);
                if (name.contains("POS") || name.equals("MOVE_VEHICLE")) {
                    final double angle = Math.toRadians(looks[0] + 45 * random.nextInt(8));
                    final double speed = random.nextInt(3) * 0.2;
                    at[0] -= Math.sin(angle) * speed;
                    at[1] += random.nextInt(3) == 0 ? 0.42F : random.nextInt(4) == 0 ? -0.1 : 0;
                    at[2] += Math.cos(angle) * speed;
                    for (final double it : at) body.writeDouble(it);
                }
                if (name.contains("ROT") || name.equals("MOVE_VEHICLE")) {
                    if (random.nextBoolean()) looks[0] = random.nextFloat(-200, 200);
                    for (final float it : looks) body.writeFloat(it);
                }
                switch (name) {
                    case "MOVE_VEHICLE" -> {
                        if (client.newerThanOrEqualTo(ProtocolVersion.v1_21_4)) body.writeBoolean(random.nextBoolean());
                    }
                    case "CLIENT_TICK_END" -> {
                    }
                    case "PLAYER_COMMAND" -> {
                        Types.VAR_INT.writePrimitive(body, player);
                        Types.VAR_INT.writePrimitive(body, random.nextInt(client.newerThanOrEqualTo(ProtocolVersion.v1_21_6) ? 7 : 9));
                        Types.VAR_INT.writePrimitive(body, 0);
                    }
                    case "PLAYER_INPUT" -> {
                        if (client.olderThan(ProtocolVersion.v1_21_2)) {
                            body.writeFloat(random.nextInt(-1, 2) * 0.98F);
                            body.writeFloat(random.nextInt(-1, 2) * 0.98F);
                        }
                        body.writeByte(random.nextInt(client.olderThan(ProtocolVersion.v1_21_2) ? 4 : 128));
                    }
                    case "PADDLE_BOAT" -> body.writeBoolean(random.nextBoolean()).writeBoolean(random.nextBoolean());
                    default -> body.writeByte(random.nextInt(client.olderThan(ProtocolVersion.v1_21_2) ? 2 : 4));
                }
                packet = new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(body));
            }
            if (packet.direction != null && !isWorth(played, packet.direction, packet.bytes, false)) continue;
            if (!record(played, packet)) return false;
        }
        return true;
    }

    /** Clears all of it in creative mode, which clients say slot by slot, and a step sees that by the order */
    private boolean clearInventory(final List<Packet> played) {
        final var types = clientProtocol().getPacketTypesProvider();
        final List<ByteBuf> slots = new ArrayList<>();
        for (int slot = 1; slot <= 45; slot++) slots.add(packet(types.unmappedServerboundType(State.PLAY, "SET_CREATIVE_MODE_SLOT")).writeShort(slot).writeByte(0));
        return toServer(played, slots);
    }

    /** Both sides of a sign have a text since 1.20. A step keeps which side is open, until the client sends the text of the same or another sign. */
    private boolean signs(final List<Packet> played) {
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_20) == server.newerThanOrEqualTo(ProtocolVersion.v1_20)) return true;
        for (int i = random.nextInt(4); i > 0; i--) {
            final ByteBuf open = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "OPEN_SIGN_EDITOR"));
            open.writeLong(random.nextInt(2));
            if (server.newerThanOrEqualTo(ProtocolVersion.v1_20)) open.writeBoolean(random.nextInt(3) == 0);
            if (!all(played, Direction.CLIENTBOUND, List.of(open))) return false;
            for (int j = random.nextInt(3); j > 0; j--) {
                final ByteBuf text = packet(clientProtocol().getPacketTypesProvider().unmappedServerboundType(State.PLAY, "SIGN_UPDATE"));
                text.writeLong(random.nextInt(2));
                if (client.newerThanOrEqualTo(ProtocolVersion.v1_20)) text.writeBoolean(random.nextBoolean());
                for (int line = 0; line < 4; line++) Types.STRING.write(text, "a" + line);
                if (!all(played, Direction.SERVERBOUND, List.of(text))) return false;
            }
        }
        return true;
    }

    private boolean around1_19_4(final List<Packet> played) {
        if (!Around1_19_4.isMeant(client, server)) return true;
        final var around = new Around1_19_4(random, tags, serverProtocol(), server);
        for (int i = random.nextInt(4); i > 0; i--) {
            if (session(played).getProtocolInfo().getServerState() != State.PLAY) return true;
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            if (!toClient(played, around.packets(tracker == null || !tracker.hasClientEntityId() ? 5 : tracker.clientEntityId()))) return false;
        }
        return true;
    }

    private boolean around1_19_3(final List<Packet> played) {
        if (!Around1_19_3.isMeant(client, server)) return true;
        final var around = new Around1_19_3(random, tags, serverProtocol(), clientProtocol(), client, server);
        for (int i = random.nextInt(5); i > 0; i--) {
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_17(final List<Packet> played) {
        if (!Around1_17.isMeant(client, server)) return true;
        final var around = new Around1_17(random, serverProtocol(), client, server);
        for (int i = random.nextInt(8); i > 0; i--) {
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_16(final List<Packet> played) {
        if (!Around1_16.isMeant(client, server)) return true;
        for (int i = random.nextInt(12); i > 0; i--) {
            session(played);
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final var around = new Around1_16(random, serverProtocol(), clientProtocol(), client, server, tracker == null || !tracker.hasClientEntityId() ? 7 : tracker.clientEntityId());
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_14(final List<Packet> played) {
        if (!Around1_14.isMeant(client, server)) return true;
        for (int i = random.nextInt(12); i > 0; i--) {
            session(played);
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final var around = new Around1_14(random, serverProtocol(), clientProtocol(), client, server, tracker == null || !tracker.hasClientEntityId() ? 7 : tracker.clientEntityId());
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_13(final List<Packet> played) {
        if (!Around1_13.isMeant(client, server)) return true;
        for (int i = random.nextInt(16); i > 0; i--) {
            session(played);
            final var world = last.<com.viaversion.viaversion.api.connection.ProtocolStorables>storables(serverProtocol()).clientWorld();
            final boolean hasSky = world != null && world.getEnvironment() == com.viaversion.viaversion.api.minecraft.Environment.NORMAL;
            final var around = new Around1_13(random, serverProtocol(), clientProtocol(), client, server, hasSky);
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_9(final List<Packet> played) {
        if (!Around1_9.isMeant(client, server)) return true;
        for (int i = random.nextInt(client.olderThan(ProtocolVersion.v1_13) ? 28 : 12); i > 0; i--) {
            session(played);
            final var world = last.<com.viaversion.viaversion.api.connection.ProtocolStorables>storables(serverProtocol()).clientWorld();
            final boolean hasSky = world != null && world.getEnvironment() == com.viaversion.viaversion.api.minecraft.Environment.NORMAL;
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final var around = new Around1_9(random, serverProtocol(), clientProtocol(), client, server, tracker == null || !tracker.hasClientEntityId() ? 7 : tracker.clientEntityId(), hasSky);
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_8(final List<Packet> played) {
        if (!Around1_8.isMeant(client, server)) return true;
        for (int i = random.nextInt(24); i > 0; i--) {
            session(played);
            final var world = last.<com.viaversion.viaversion.api.connection.ProtocolStorables>storables(serverProtocol()).clientWorld();
            final boolean hasSky = world != null && world.getEnvironment() == com.viaversion.viaversion.api.minecraft.Environment.NORMAL;
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final var around = new Around1_8(random, serverProtocol(), clientProtocol(), tracker == null || !tracker.hasClientEntityId() ? 7 : tracker.clientEntityId(), hasSky);
            for (final var it : around.packets()) {
                final boolean isEqual = it.direction() == null ? record(played, new Packet(null, ByteBufUtil.getBytes(it.packet()))) : all(played, it.direction(), List.of(it.packet()));
                if (!isEqual) return false;
            }
        }
        return true;
    }

    private boolean server1_8(final List<Packet> played) {
        if (!Server1_8.isMeant(client, server)) return true;
        for (int i = random.nextInt(24); i > 0; i--) {
            session(played);
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final var made = new Server1_8(random, serverProtocol(), clientProtocol(), client, tracker == null || !tracker.hasClientEntityId() ? 7 : tracker.clientEntityId(), last.getProtocolInfo().getUsername());
            for (final var it : made.packets()) {
                final boolean isEqual = it.direction() == null ? record(played, new Packet(null, ByteBufUtil.getBytes(it.packet()))) : all(played, it.direction(), List.of(it.packet()));
                if (!isEqual) return false;
            }
        }
        return true;
    }

    private boolean around1_7(final List<Packet> played) {
        if (!Around1_7.isMeant(client, server)) return true;
        for (int i = random.nextInt(24); i > 0; i--) {
            session(played);
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            final var info = last.getProtocolInfo();
            final var made = new Around1_7(random, serverProtocol(), clientProtocol(), tracker == null || !tracker.hasClientEntityId() ? 7 : tracker.clientEntityId(), info.getUuid(), info.getUsername());
            for (final var it : made.packets()) {
                final boolean isEqual = it.direction() == null ? record(played, new Packet(null, ByteBufUtil.getBytes(it.packet()))) : all(played, it.direction(), List.of(it.packet()));
                if (!isEqual) return false;
            }
        }
        return true;
    }

    private boolean around1_18(final List<Packet> played) {
        if (!Around1_18.isMeant(client, server)) return true;
        final var around = new Around1_18(random, serverProtocol(), clientProtocol(), client, server);
        for (int i = random.nextInt(6); i > 0; i--) {
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_19(final List<Packet> played) {
        if (!Around1_19.isMeant(client, server)) return true;
        final var around = new Around1_19(random, tags, serverProtocol(), clientProtocol(), client, server);
        for (int i = random.nextInt(6); i > 0; i--) {
            for (final var it : around.packets()) if (!all(played, it.direction(), List.of(it.packet()))) return false;
        }
        return true;
    }

    private boolean around1_20_5(final List<Packet> played) {
        final var path = manager.getProtocolPath(client, server);
        final boolean isOld = path.getLast().protocol() instanceof Protocol1_20_3To1_20_5;
        if (!isOld && !(path.getLast().protocol() instanceof Protocol1_20_5To1_20_3) || items == null) return true;
        final var around = new Around1_20_5(random, tags, items, path.getLast().protocol(), path.getFirst().protocol(), isOld);
        for (int i = random.nextInt(4); i > 0; i--) {
            final var info = session(played).getProtocolInfo();
            if (info.getServerState() != State.PLAY || info.getClientState() != State.PLAY) return true;
            final var tracker = last.getEntityTracker(serverProtocol().getClass());
            for (final var it : around.packets(tracker == null || !tracker.hasClientEntityId() ? 5 : tracker.clientEntityId())) {
                if (!all(played, it.direction(), List.of(it.packet()))) return false;
            }
        }
        return true;
    }

    private boolean isBefore1_21_2() {
        return server.equalTo(ProtocolVersion.v1_21) || server.equalTo(ProtocolVersion.v1_20_5);
    }

    /** Each kind of boat has a type of its own since 1.21.2, so a step makes a new one when it gets to know the kind */
    private boolean boat(final List<Packet> played, final int player) {
        if (!isBefore1_21_2()) return true;
        final var toClient = serverProtocol().getPacketTypesProvider();
        final int id = random.nextInt(200, 203);
        final var add = packet(toClient.unmappedClientboundType(State.PLAY, "ADD_ENTITY"));
        Types.VAR_INT.writePrimitive(add, id);
        Types.UUID.write(add, new java.util.UUID(7, id));
        Types.VAR_INT.writePrimitive(add, (random.nextBoolean() ? EntityTypes1_20_5.BOAT : EntityTypes1_20_5.CHEST_BOAT).getId());
        for (int i = 0; i < 3; i++) add.writeDouble(random.nextInt(-100, 100));
        for (int i = 0; i < 3; i++) add.writeByte(random.nextInt(256));
        Types.VAR_INT.writePrimitive(add, 0);
        for (int i = 0; i < 3; i++) add.writeShort(0);
        final var passengers = packet(toClient.unmappedClientboundType(State.PLAY, "SET_PASSENGERS"));
        Types.VAR_INT.writePrimitive(passengers, id);
        Types.VAR_INT_ARRAY_PRIMITIVE.write(passengers, random.nextBoolean() ? new int[]{player} : new int[]{7, 8});
        final var data = packet(toClient.unmappedClientboundType(State.PLAY, "SET_ENTITY_DATA"));
        Types.VAR_INT.writePrimitive(data, id);
        data.writeByte(11); // Which boat it is
        Types.VAR_INT.writePrimitive(data, 1);
        Types.VAR_INT.writePrimitive(data, random.nextInt(10));
        data.writeByte(0xff);
        final var move = packet(toClient.unmappedClientboundType(State.PLAY, "TELEPORT_ENTITY"));
        Types.VAR_INT.writePrimitive(move, id);
        for (int i = 0; i < 3; i++) move.writeDouble(random.nextInt(-100, 100));
        move.writeByte(random.nextInt(256)).writeByte(random.nextInt(256)).writeBoolean(random.nextBoolean());
        return toClient(played, random.nextBoolean() ? List.of(add, passengers, move, data) : List.of(add, data, move, passengers, data));
    }

    /** How much of it the player can have, which a step has to know when the player comes back */
    private boolean health(final List<Packet> played, final int player) {
        if (!isBefore1_21_2()) return true;
        final var update = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "UPDATE_ATTRIBUTES"));
        Types.VAR_INT.writePrimitive(update, player);
        Types.VAR_INT.writePrimitive(update, 1);
        Types.VAR_INT.writePrimitive(update, random.nextInt(4) == 0 ? random.nextInt(25) : 16);
        update.writeDouble(random.nextInt(4) == 0 ? 1e4 : 20);
        final int count = random.nextInt(6);
        Types.VAR_INT.writePrimitive(update, count);
        for (int i = 0; i < count; i++) {
            Types.STRING.write(update, List.of("minecraft:armor.boots", "a:b", "test:health", "minecraft:effect.health_boost", "a:c", "x").get(random.nextInt(6)));
            update.writeDouble(random.nextInt(-30, 30) * 0.1);
            update.writeByte(random.nextInt(3));
        }
        return toClient(played, List.of(update));
    }

    private boolean toClient(final List<Packet> played, final List<ByteBuf> packets) {
        return all(played, Direction.CLIENTBOUND, packets);
    }

    private boolean toServer(final List<Packet> played, final List<ByteBuf> packets) {
        return all(played, Direction.SERVERBOUND, packets);
    }

    private boolean all(final List<Packet> played, final Direction direction, final List<ByteBuf> packets) {
        for (final ByteBuf it : packets) {
            if (session(played).getProtocolInfo().getState(direction) != State.PLAY) return true;
            final byte[] bytes = ByteBufUtil.getBytes(it);
            if (isWorth(played, direction, bytes, false) && !record(played, new Packet(direction, bytes))) return false;
        }
        return true;
    }

    /** The server puts the player somewhere, the client says that it saw it and where it is now */
    private boolean teleport(final List<Packet> played, final double[] at, final float[] looks) {
        final var toServer = clientProtocol().getPacketTypesProvider();
        final int id = random.nextInt(4);
        final int relative = random.nextBoolean() ? 0 : random.nextInt(server.olderThan(ProtocolVersion.v1_21_2) ? 32 : 512);
        final boolean hasMovement = server.newerThanOrEqualTo(ProtocolVersion.v1_21_2);
        final var put = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "PLAYER_POSITION"));
        if (hasMovement) Types.VAR_INT.writePrimitive(put, id);
        for (final double it : at) put.writeDouble(it);
        if (hasMovement) for (int i = 0; i < 3; i++) put.writeDouble(random.nextInt(-2, 3) * 0.25);
        for (final float it : looks) put.writeFloat(it);
        if (hasMovement) put.writeInt(relative);
        else if (server.olderThan(ProtocolVersion.v1_9)) put.writeByte(relative);
        else Types.VAR_INT.writePrimitive(put.writeByte(relative), id);

        if (!toClient(played, List.of(put))) return false;
        if (client.newerThanOrEqualTo(ProtocolVersion.v1_21_2)) return answer(played, at, looks);
        // Until 1.8 it only says where it is
        if (client.olderThan(ProtocolVersion.v1_9)) return toServer(played, List.of(look(toServer, at, looks)));
        return toServer(played, List.of(accept(toServer, random.nextInt(5) == 0 ? random.nextInt(4) : id), look(toServer, at, looks)));
    }

    private ByteBuf accept(final com.viaversion.viaversion.api.protocol.packet.provider.PacketTypesProvider<?, ?, ?, ?> types, final int id) {
        final var accept = packet(types.unmappedServerboundType(State.PLAY, "ACCEPT_TELEPORTATION"));
        Types.VAR_INT.writePrimitive(accept, id);
        return accept;
    }

    private ByteBuf look(final com.viaversion.viaversion.api.protocol.packet.provider.PacketTypesProvider<?, ?, ?, ?> types, final double[] at, final float[] looks) {
        final var move = packet(types.unmappedServerboundType(State.PLAY, "MOVE_PLAYER_POS_ROT"));
        for (final double it : at) move.writeDouble(it);
        for (final float it : looks) move.writeFloat(it);
        move.writeByte(random.nextInt(4));
        return move;
    }

    /** What a client since 1.21.2 says to the packets that it has just got: that it is still there, and that it is where it was put. It says the latter last. */
    private boolean answer(final List<Packet> played, final double[] at, final float[] looks) {
        if (client.olderThan(ProtocolVersion.v1_21_2)) return true;
        final var types = clientProtocol().getPacketTypesProvider();
        final int ping = types.mappedClientboundType(State.PLAY, "PING").getId();
        final int position = types.mappedClientboundType(State.PLAY, "PLAYER_POSITION").getId();
        final List<ByteBuf> answers = new ArrayList<>();
        for (final byte[] it : received) {
            final ByteBuf packet = Unpooled.wrappedBuffer(it);
            final int id = Types.VAR_INT.readPrimitive(packet);
            if (id == ping) {
                answers.add(packet(types.unmappedServerboundType(State.PLAY, "PONG")).writeInt(packet.readInt()));
            } else if (id == position) {
                answers.add(look(types, at, looks));
                answers.add(answers.size() - (random.nextInt(4) == 0 ? 1 : 0), accept(types, Types.VAR_INT.readPrimitive(packet)));
            }
        }
        return toServer(played, answers);
    }

    /** The client sees dialogs as chests and anvils, and clicks on what is in them */
    private boolean dialogs(final List<Packet> played) {
        if (dialogs == null) return true;
        if (random.nextInt(30) == 0) {
            // More than there are ids of containers for them
            final var show = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, "SHOW_DIALOG"));
            Types.VAR_INT.writePrimitive(show, 0);
            final var dialog = new CompoundTag();
            dialog.putString("type", "notice");
            Types.TRUSTED_COMPOUND_TAG.write(show, dialog);
            for (int i = 0; i < 65; i++) {
                if (session(played).getProtocolInfo().getServerState() != State.PLAY) return true;
                if (!record(played, new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(show)))) return false;
            }
        }
        for (int i = random.nextInt(8, 30); i > 0; i--) {
            final var info = session(played).getProtocolInfo();
            if (info.getServerState() != State.PLAY || info.getClientState() != State.PLAY) return true;
            final Packet packet = aboutDialog();
            // What is wrong with a dialog is seen after packets that were sent already, so more errors than elsewhere are welcome
            if (!isWorth(played, packet.direction, packet.bytes, random.nextInt(12) == 0)) continue;
            if (!record(played, packet)) return false;
        }
        return true;
    }

    private static Packet ticks(final int count) {
        return new Packet(null, new byte[]{(byte) (count >> 8), (byte) count});
    }

    private Packet aboutDialog() {
        final var storage = last.get(ChestDialogStorage.class);
        final var toClient = serverProtocol().getPacketTypesProvider();
        final var toServer = clientProtocol().getPacketTypesProvider();
        final boolean isWaiting = storage != null && storage.phase() == ChestDialogStorage.Phase.WAITING_FOR_RESPONSE;
        if (isWaiting && random.nextInt(3) > 0) return ticks(random.nextInt(6) == 0 ? 125 * 20 : random.nextInt(1, 40 * 20));
        final int action = random.nextInt(20);
        if (storage == null ? action < 10 : action == 0) {
            final var show = packet(toClient.unmappedClientboundType(State.PLAY, "SHOW_DIALOG"));
            dialogs.show(show, true);
            return new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(show));
        }
        if (action == 1) return new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(packet(toClient.unmappedClientboundType(State.PLAY, "CLEAR_DIALOG"))));
        if (action == 2) return ticks(1);
        if (action == 3) {
            final var links = packet(toClient.unmappedClientboundType(State.PLAY, "SERVER_LINKS"));
            dialogs.links(links);
            return new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(links));
        }
        final var commands = commands();
        if (action == 4 || storage == null && commands.isEmpty()) {
            final var chat = packet(toClient.unmappedClientboundType(State.PLAY, "SYSTEM_CHAT"));
            dialogs.chat(chat);
            return new Packet(Direction.CLIENTBOUND, ByteBufUtil.getBytes(chat));
        }
        if (action == 5 || storage == null) {
            final boolean isSigned = random.nextInt(8) == 0;
            final var command = packet(toServer.unmappedServerboundType(State.PLAY, isSigned ? "CHAT_COMMAND_SIGNED" : "CHAT_COMMAND"));
            Types.STRING.write(command, commands.isEmpty() || random.nextInt(8) == 0 ? "vv_a" : commands.get(random.nextInt(commands.size())));
            if (isSigned) command.writeZero(8 + 8 + 1 + 1 + 3 + 1); // Time, salt, no signatures, nothing seen
            return new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(command));
        }
        final boolean isAnvil = storage.phase() == ChestDialogStorage.Phase.ANVIL_VIEW;
        if (isAnvil ? action < 14 : action == 6) {
            final var rename = packet(toServer.unmappedServerboundType(State.PLAY, "RENAME_ITEM"));
            Types.STRING.write(rename, dialogs.entered());
            return new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(rename));
        }
        if (action == 7 || isAnvil && action < 18) {
            final var close = packet(toServer.unmappedServerboundType(State.PLAY, "CONTAINER_CLOSE"));
            Types.VAR_INT.writePrimitive(close, storage.containerId());
            return new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(close));
        }
        final var click = packet(toServer.unmappedServerboundType(State.PLAY, "CONTAINER_CLICK"));
        Types.VAR_INT.writePrimitive(click, random.nextInt(30) == 0 ? 3 : storage.containerId());
        Types.VAR_INT.writePrimitive(click, 0);
        final int[] special = {storage.confirmationYesIndex(), storage.confirmationNoIndex(), storage.actionIndex(), 26, random.nextInt(-1, 28)};
        final int widgets = Math.min(storage.dialog().widgets().size(), 27);
        click.writeShort(widgets > 0 && random.nextInt(3) > 0 ? random.nextInt(widgets) : special[random.nextInt(special.length)]);
        click.writeByte(random.nextInt(12) == 0 ? 2 : random.nextInt(4) == 0 ? 1 : 0);
        Types.VAR_INT.writePrimitive(click, random.nextInt(20) == 0 ? 1 : 0);
        Types.VAR_INT.writePrimitive(click, 0);
        Types.HASHED_ITEM.write(click, HashedStructuredItem.empty());
        return new Packet(Direction.SERVERBOUND, ByteBufUtil.getBytes(click));
    }

    /** What Via has made up for clicks on texts */
    private List<String> commands() {
        try {
            final var field = ClickEvents.class.getDeclaredField("clickEvents");
            field.setAccessible(true);
            return List.copyOf(((Map<String, CompoundTag>) field.get(last.get(ClickEvents.class))).keySet());
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Errors end a session, so most of them are left out */
    private boolean isWorth(final List<Packet> played, final Direction direction, final byte[] packet) {
        return isWorth(played, direction, packet, mayFail());
    }

    private boolean isWorth(final List<Packet> played, final Direction direction, final byte[] packet, final boolean mayFail) {
        if (direction == Direction.CLIENTBOUND && hasNoText(played, packet)) return false;
        return mayFail || session(played).play(direction, packet).stream().noneMatch(it -> it[0].equals("=error"));
    }

    /** A server that says nothing about itself, or a menu or an objective without a title, not even an empty text. That is an error for one step, but two together don't see it (decision 70). */
    private boolean hasNoText(final List<Packet> played, final byte[] packet) {
        if (client.newerThan(ProtocolVersion.v1_19_3) || server.olderThan(ProtocolVersion.v1_20_3) ) return false;
        final var types = serverProtocol().getPacketTypesProvider();
        if (client.olderThan(ProtocolVersion.v1_19_3) && session(played).getProtocolInfo().getServerState() == State.PLAY && hasNoName(packet)) return true;
        if (packet[0] == types.unmappedClientboundType(State.PLAY, "SET_OBJECTIVE").getId() && session(played).getProtocolInfo().getServerState() == State.PLAY) {
            final int mode = 2 + packet[1];
            return packet[1] >= 0 && mode + 1 < packet.length && packet[mode] != 1 && packet[mode + 1] == 0;
        }
        final int place = packet[0] == types.unmappedClientboundType(State.PLAY, "SERVER_DATA").getId() ? 1 : packet[0] == types.unmappedClientboundType(State.PLAY, "OPEN_SCREEN").getId() ? 3 : packet.length;
        return place < packet.length && packet[place] == 0 && session(played).getProtocolInfo().getServerState() == State.PLAY;
    }

    /** A message of nobody. If the kind of the message is an unknown one, a step to 1.19.1 leaves it out before anybody misses the name. */
    private boolean hasNoName(final byte[] packet) {
        final var types = serverProtocol().getPacketTypesProvider();
        final boolean isSigned = packet[0] == types.unmappedClientboundType(State.PLAY, "PLAYER_CHAT").getId();
        if (!isSigned && packet[0] != types.unmappedClientboundType(State.PLAY, "DISGUISED_CHAT").getId()) return false;
        final ByteBuf chat = Unpooled.wrappedBuffer(packet).skipBytes(1);
        try {
            if (isSigned) {
                if (server.newerThanOrEqualTo(ProtocolVersion.v1_21_5)) Types.VAR_INT.readPrimitive(chat);
                chat.skipBytes(16);
                Types.VAR_INT.readPrimitive(chat);
                Types.OPTIONAL_SIGNATURE_BYTES.read(chat);
                Types.STRING.read(chat);
                chat.skipBytes(16);
                for (int seen = Types.VAR_INT.readPrimitive(chat); seen > 0; seen--) if (Types.VAR_INT.readPrimitive(chat) == 0) chat.skipBytes(256);
                Types.TRUSTED_OPTIONAL_TAG.read(chat);
                if (Types.VAR_INT.readPrimitive(chat) == 2) {
                    if (server.newerThanOrEqualTo(ProtocolVersion.v26_3)) Types.BIT_SET.read(chat);
                    else Types.LONG_ARRAY_PRIMITIVE.read(chat);
                }
            } else if (Types.TRUSTED_TAG.read(chat) == null) {
                return true;
            }
            Types.VAR_INT.readPrimitive(chat);
            return Types.TRUSTED_TAG.read(chat) == null;
        } catch (final RuntimeException | OutOfMemoryError e) {
            // It fails anyway
            return false;
        }
    }

    /** Whether no packet is made up that fails */
    private boolean isSafe;

    private boolean mayFail() {
        return !isSafe && random.nextInt(30) == 0;
    }

    private static ByteBuf packet(final PacketType type) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, type.getId());
        return packet;
    }

    /** A click that changes the slot 1, up to the item in it */
    private static ByteBuf click(final PacketType type) {
        final ByteBuf packet = packet(type);
        slot(packet);
        packet.writeByte(0);
        Types.VAR_INT.writePrimitive(packet, 0);
        Types.VAR_INT.writePrimitive(packet, 1);
        packet.writeShort(1);
        return packet;
    }

    /** The slot 1 of a container */
    private static void slot(final ByteBuf packet) {
        Types.VAR_INT.writePrimitive(packet, 0);
        Types.VAR_INT.writePrimitive(packet, 1);
        packet.writeShort(1);
    }

    /** Entities of types that a step does something with, and data of them */
    private boolean entities(final List<Packet> played) {
        if (session(played).getProtocolInfo().getServerState() != State.PLAY || entityTypes.isEmpty()) return true;
        final var types = serverProtocol().getPacketTypesProvider();
        for (int entity = 100 + random.nextInt(1, Meant.ENTITIES + 1); entity > 100; entity--) {
            final ByteBuf spawn = Unpooled.buffer();
            Types.VAR_INT.writePrimitive(spawn, entity);
            Types.UUID.write(spawn, new java.util.UUID(1, entity));
            final boolean isMeant = !places.isEmpty() && random.nextInt(3) > 0;
            final var from = isMeant ? List.copyOf(places.keySet()) : entityTypes;
            final var chosen = !often.isEmpty() && random.nextInt(4) == 0 ? often : from;
            final int type = chosen.get(random.nextInt(chosen.size()));
            final boolean isObject = !Around1_14.isBefore(server) || Around1_14.isObject(server, type);
            if (Around1_14.isBefore(server) && isObject) Around1_14.object(server, random, spawn, type);
            else Types.VAR_INT.writePrimitive(spawn, type);
            if (!invented(played, Direction.CLIENTBOUND, types.unmappedClientboundType(State.PLAY, isObject ? "ADD_ENTITY" : "ADD_MOB").getId(), null, ByteBufUtil.getBytes(spawn))) return false;
            for (int i = 0; i < 2; i++) {
                if (often.contains(type) && server.newerThanOrEqualTo(ProtocolVersion.v1_16)) {
                    final ByteBuf worn = Unpooled.buffer();
                    Types.VAR_INT.writePrimitive(worn, entity);
                    meant.equipment(worn);
                    if (!invented(played, Direction.CLIENTBOUND, types.unmappedClientboundType(State.PLAY, "SET_EQUIPMENT").getId(), null, ByteBufUtil.getBytes(worn))) return false;
                }
                final ByteBuf data = Unpooled.buffer();
                Types.VAR_INT.writePrimitive(data, entity);
                if (!invented(played, Direction.CLIENTBOUND, types.unmappedClientboundType(State.PLAY, "SET_ENTITY_DATA").getId(), null, ByteBufUtil.getBytes(data))) return false;
            }
            if (!places.containsKey(type)) continue;
            for (int i = 0; i < MEANT_DATA; i++) {
                final ByteBuf data = Unpooled.buffer();
                Types.VAR_INT.writePrimitive(data, entity);
                final var indices = places.get(type);
                final int index = indices.get(random.nextInt(indices.size()));
                data.writeByte(index == ANYWHERE ? random.nextInt(25) : index);
                Types.VAR_INT.writePrimitive(data, dataType(index == ANYWHERE ? 2 : 4));
                final int end = data.writerIndex();
                // What an entity is, where it is a word
                if (dataTypes()[data.getByte(data.writerIndex() - 1)].type() == Types.STRING && random.nextBoolean()) Types.STRING.write(data, WORDS.get(random.nextInt(WORDS.size())));
                else if (dataTypes()[data.getByte(data.writerIndex() - 1)].type().getOutputClass() == com.viaversion.viaversion.api.minecraft.Particle.class && random.nextBoolean()) meant.particle(data);
                final Integer profile = profileType();
                if (index == ANYWHERE && profile != null && random.nextInt(3) == 0) {
                    data.writerIndex(end);
                    data.setByte(end - 2, PROFILE);
                    data.setByte(end - 1, profile);
                }
                if (!invented(played, Direction.CLIENTBOUND, types.unmappedClientboundType(State.PLAY, "SET_ENTITY_DATA").getId(), null, ByteBufUtil.getBytes(data))) return false;
            }
        }
        final var about = types.unmappedClientboundPacketTypes().get(State.PLAY).types().stream().filter(it -> Meant.ABOUT_ENTITY.contains(it.getName())).toList();
        for (int i = random.nextInt(8); i > 0; i--) {
            final var target = new Target(State.PLAY, about.get(random.nextInt(about.size())), Direction.CLIENTBOUND);
            if (!invented(played, Direction.CLIENTBOUND, target.type.getId(), target, meant.beginning(target.type.getName()))) return false;
        }
        // Who a mannequin is, after it has got equipment and passengers
        final Integer profile = profileType();
        if (profile != null && random.nextInt(3) == 0) {
            for (int entity = 101; entity <= 100 + Meant.ENTITIES; entity++) {
                final ByteBuf data = Unpooled.buffer();
                Types.VAR_INT.writePrimitive(data, entity);
                data.writeByte(PROFILE);
                Types.VAR_INT.writePrimitive(data, profile);
                if (!invented(played, Direction.CLIENTBOUND, types.unmappedClientboundType(State.PLAY, "SET_ENTITY_DATA").getId(), null, ByteBufUtil.getBytes(data))) return false;
            }
        }
        // Whether its name can be seen, by everybody
        final Integer isShown = profile == null ? null : Stream.of(dataTypes()).filter(it -> it.type() == Types.BOOLEAN).map(it -> it.typeId()).findFirst().orElse(null);
        for (int i = isShown == null ? 0 : random.nextInt(4); i > 0; i--) {
            final ByteBuf data = packet(types.unmappedClientboundType(State.PLAY, "SET_ENTITY_DATA"));
            Types.VAR_INT.writePrimitive(data, 101 + random.nextInt(Meant.ENTITIES));
            Types.VAR_INT.writePrimitive(data.writeByte(3), isShown);
            if (!toClient(played, List.of(data.writeBoolean(random.nextBoolean()).writeByte(255)))) return false;
        }
        // The teams that it is in
        for (int i = profile == null ? 0 : random.nextInt(7); i > 0; i--) {
            final ByteBuf team = Unpooled.buffer();
            final String[] entries = random.ints(random.nextInt(4), 101, 101 + Meant.ENTITIES)
                .mapToObj(it -> random.nextInt(8) == 0 ? "player" : new java.util.UUID(1, it).toString()).toArray(String[]::new);
            meant.team(team, random.nextInt(3) == 0 ? "other" : "team", entries);
            if (!toClient(played, List.of(packet(types.unmappedClientboundType(State.PLAY, "SET_PLAYER_TEAM")).writeBytes(team)))) return false;
        }
        return true;
    }

    /** The id of the type of who a mannequin is, or nothing before there were any */
    private Integer profileType() {
        return Stream.of(dataTypes()).filter(it -> it.type().getOutputClass() == com.viaversion.viaversion.api.minecraft.ResolvableProfile.class)
            .map(it -> it.typeId()).findFirst().orElse(null);
    }

    private com.viaversion.viaversion.api.minecraft.entitydata.EntityDataType[] dataTypes() {
        final var types = serverProtocol().types();
        if (types != null) return types.entityDataTypes().values();
        if (server.olderThan(ProtocolVersion.v1_12)) return com.viaversion.viaversion.api.minecraft.entitydata.types.EntityDataTypes1_9.values();
        if (server.olderThan(ProtocolVersion.v1_13)) return com.viaversion.viaversion.api.minecraft.entitydata.types.EntityDataTypes1_12.values();
        if (server.olderThan(ProtocolVersion.v1_13_2)) return com.viaversion.viaversion.api.type.types.version.Types1_13.ENTITY_DATA_TYPES.values();
        if (Around1_14.isBefore(server)) return com.viaversion.viaversion.api.type.types.version.Types1_13_2.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_16)) return com.viaversion.viaversion.api.type.types.version.Types1_14.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_17)) return com.viaversion.viaversion.api.type.types.version.Types1_16.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_18)) return com.viaversion.viaversion.api.type.types.version.Types1_17.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_19)) return com.viaversion.viaversion.api.type.types.version.Types1_18.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_19_3)) return com.viaversion.viaversion.api.type.types.version.Types1_19.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_19_4)) return com.viaversion.viaversion.api.type.types.version.Types1_19_3.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_20)) return com.viaversion.viaversion.api.type.types.version.Types1_19_4.ENTITY_DATA_TYPES.values();
        if (server.olderThan(ProtocolVersion.v1_20_2)) return com.viaversion.viaversion.api.type.types.version.Types1_20.ENTITY_DATA_TYPES.values();
        return server.olderThan(ProtocolVersion.v1_20_3) ? com.viaversion.viaversion.api.type.types.version.Types1_20_2.ENTITY_DATA_TYPES.values()
            : com.viaversion.viaversion.api.type.types.version.Types1_20_3.ENTITY_DATA_TYPES.values();
    }

    /** The id of a type of data, more often one of those that steps change */
    private int dataType(final int anyOneIn) {
        final var all = dataTypes();
        final var usual = Stream.of(all).filter(it -> USUAL.contains(it.type()) || it.type().getOutputClass() == com.viaversion.viaversion.api.minecraft.Particle.class).toList();
        return (random.nextInt(anyOneIn) == 0 ? all[random.nextInt(all.length)] : usual.get(random.nextInt(usual.size()))).typeId();
    }

    /** Chunks of the world that the client is in, and new biomes for them */
    private boolean chunks(final List<Packet> played) {
        final var session = session(played);
        if (session.getProtocolInfo().getServerState() != State.PLAY) return true;
        final var protocol = serverProtocol();
        final var types = protocol.getPacketTypesProvider();
        // The steps between 26.4 and 26.4.1 have none, and look at no chunk. The one from 1.17 to 1.17.1 has none either, and the next one has.
        final var tracker = manager.getProtocolPath(client, server).reversed().stream().<com.viaversion.viaversion.api.data.entity.EntityTracker>map(it -> session.getEntityTracker(it.protocol())).filter(Objects::nonNull).findFirst().orElse(null);
        // All worlds have 16 sections until 1.16.4
        final int sections = server.olderThan(ProtocolVersion.v1_17) ? 16 : tracker == null || tracker.currentWorld() == null ? 0 : tracker.currentWorldSectionHeight();
        if (sections <= 0) return true;
        if (server.olderThan(ProtocolVersion.v1_18)) return chunks1_17(played, new Chunks(random, tags, data, client, server, sections, tracker == null ? 0 : tracker.biomesSent()));
        for (int i = random.nextInt(3); i > 0; i--) {
            final var made = new Chunks(random, tags, data, client, server, tracker.currentWorldSectionHeight(), tracker.biomesSent());
            final boolean isWhole = random.nextBoolean() || server.olderThan(ProtocolVersion.v1_19_4);
            final var packet = packet(types.unmappedClientboundType(State.PLAY, isWhole ? "LEVEL_CHUNK_WITH_LIGHT" : "CHUNKS_BIOMES"));
            if (isWhole) made.chunk(packet);
            else made.biomes(packet);
            final byte[] bytes = ByteBufUtil.getBytes(packet);
            if (!isWorth(played, Direction.CLIENTBOUND, bytes)) continue;
            if (!record(played, new Packet(Direction.CLIENTBOUND, bytes))) return false;
            if (isWhole) valid.merge("PLAY LEVEL_CHUNK_WITH_LIGHT", 1, Integer::sum);
        }
        return true;
    }

    private ByteBuf changedBlocks(final int x, final int z) {
        final String name = List.of("BLOCK_UPDATE", "SECTION_BLOCKS_UPDATE", "EXPLODE").get(random.nextInt(3));
        final ByteBuf packet = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, name));
        final int y = random.nextInt(16);
        switch (name) {
            case "BLOCK_UPDATE" -> {
                Types.BLOCK_POSITION1_14.write(packet, new com.viaversion.viaversion.api.minecraft.BlockPosition((x << 4) + random.nextInt(16), (y << 4) + random.nextInt(16), (z << 4) + random.nextInt(16)));
                Types.VAR_INT.writePrimitive(packet, random.nextInt(17000));
            }
            case "SECTION_BLOCKS_UPDATE" -> {
                packet.writeLong((x & 0x3FFFFFL) << 42 | (z & 0x3FFFFFL) << 20 | y).writeBoolean(random.nextBoolean());
                final var changes = new com.viaversion.viaversion.api.minecraft.BlockChangeRecord[random.nextInt(5)];
                java.util.Arrays.setAll(changes, it -> new com.viaversion.viaversion.api.minecraft.BlockChangeRecord1_16_2(random.nextInt(16), random.nextInt(16), random.nextInt(16), random.nextInt(17000)));
                Types.VAR_LONG_BLOCK_CHANGE_ARRAY.write(packet, changes);
            }
            default -> {
                packet.writeFloat((x << 4) + 8).writeFloat((y << 4) + 8).writeFloat((z << 4) + 8).writeFloat(4);
                final int blocks = random.nextInt(6);
                packet.writeInt(blocks);
                for (int i = 0; i < blocks * 3; i++) packet.writeByte(random.nextInt(-8, 9));
                packet.writeFloat(0).writeFloat(1).writeFloat(0);
            }
        }
        return packet;
    }

    /** Until 1.17.1 the light of a chunk came before it, and changed later. The same chunk can also come again without it. */
    private boolean chunks1_17(final List<Packet> played, final Chunks made) {
        final var world = Around1_14.isBefore(server) ? last.<com.viaversion.viaversion.api.connection.ProtocolStorables>storables(serverProtocol()).clientWorld() : null;
        made.hasSky = world != null && world.getEnvironment() == com.viaversion.viaversion.api.minecraft.Environment.NORMAL;
        final int x = random.nextInt(-2, 2), z = random.nextInt(3) == 0 ? random.nextInt() : random.nextInt(2);
        for (int i = random.nextInt(8); i > 0; i--) {
            final String name = server.olderThan(ProtocolVersion.v1_9) ? List.of("LEVEL_CHUNK", "LEVEL_CHUNK", "MAP_BULK_CHUNK", "CHUNK_BLOCKS_UPDATE").get(random.nextInt(4)) : List.of("LIGHT_UPDATE", "LIGHT_UPDATE", "LEVEL_CHUNK", "LEVEL_CHUNK", "FORGET_LEVEL_CHUNK", "CHUNK_BLOCKS_UPDATE").get(random.nextInt(Around1_14.isBefore(server) ? 2 : 0, server.olderThan(ProtocolVersion.v1_16_2) ? 6 : 5));
            final var packet = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, name));
            if (name.equals("LEVEL_CHUNK") && server.olderThan(ProtocolVersion.v1_9)) {
                made.chunk1_8(packet, x, z);
            } else if (name.equals("MAP_BULK_CHUNK")) {
                made.chunks1_8(packet, x, z);
            } else if (name.equals("LEVEL_CHUNK")) {
                made.chunk1_17(packet, x, z);
            } else if (name.equals("CHUNK_BLOCKS_UPDATE")) {
                made.blocks1_16_1(packet, x, z);
            } else if (name.equals("LIGHT_UPDATE")) {
                com.viaversion.viaversion.api.type.Types.VAR_INT.writePrimitive(packet, x);
                com.viaversion.viaversion.api.type.Types.VAR_INT.writePrimitive(packet, z);
                if (server.newerThanOrEqualTo(ProtocolVersion.v1_16)) packet.writeBoolean(random.nextBoolean());
                made.lightParts(packet);
            } else {
                packet.writeInt(x);
                packet.writeInt(z);
            }
            final byte[] bytes = ByteBufUtil.getBytes(packet);
            if (!isWorth(played, Direction.CLIENTBOUND, bytes)) continue;
            if (!record(played, new Packet(Direction.CLIENTBOUND, bytes))) return false;
            if (!name.equals("LEVEL_CHUNK") || server.olderThan(ProtocolVersion.v1_16_2) || !server.olderThan(ProtocolVersion.v1_17)) continue;
            // Blocks change, and another part of the chunk comes after that. A step remembers a few chunks for it.
            for (int j = random.nextInt(4); j > 0; j--) if (!toClient(played, List.of(changedBlocks(x, z)))) return false;
            // Servers send the same part again after a few changes, of which the client only needs to hear what is different
            if (random.nextBoolean() && !record(played, new Packet(Direction.CLIENTBOUND, bytes))) return false;
            for (int j = random.nextInt(30) == 0 ? 34 : 0; j > 0; j--) {
                final var other = packet(serverProtocol().getPacketTypesProvider().unmappedClientboundType(State.PLAY, name));
                made.chunk1_17(other, 100 + j, 0);
                if (isWorth(played, Direction.CLIENTBOUND, ByteBufUtil.getBytes(other)) && !toClient(played, List.of(other))) return false;
            }
            valid.merge("PLAY " + name, 1, Integer::sum);
        }
        return true;
    }

    private boolean invented(final List<Packet> played, final Direction direction, final int id, final Target target) {
        return invented(played, direction, id, target, new byte[0]);
    }

    /** Tries until a packet with this beginning comes through. {@code false} if the session has ended with an error, some do. */
    private boolean invented(final List<Packet> played, final Direction direction, final int id, final Target target, final byte[] beginning) {
        final boolean mayFail = mayFail(); // Not in each try, or packets that are hard to make up would end most sessions
        for (int i = 0; i < TRIES; i++) {
            final Inventing body = new Inventing(random, MAX_BYTES + beginning.length, dictionaries, tags, direction == Direction.CLIENTBOUND ? items : null);
            body.writeBytes(beginning);
            final byte[] made = session(played).invent(direction, id, body);
            // Bytes that nobody has asked for have to stay
            final byte[] bytes = java.util.Arrays.copyOf(made, made.length + (random.nextInt(4) == 0 ? random.nextInt(4) : 0));
            final Packet packet = new Packet(direction, bytes);
            if (!isWorth(played, direction, bytes, mayFail)) continue;
            if (!record(played, packet)) return false;
            if (target != null) valid.merge(name(target), 1, Integer::sum);
            return true;
        }
        return true;
    }

    /** Writes the packet down with what Via makes of it, after everything that was played before */
    private boolean record(final List<Packet> played, final Packet packet) {
        out.line(packet.direction == null ? ">tick" : packet.direction == Direction.CLIENTBOUND ? ">to-client" : ">to-server", packet.bytes);
        final Session session = session(played);
        boolean error = false;
        passed = null;
        received.clear();
        for (final Object[] event : session.play(packet.direction, packet.bytes)) {
            out.line(event);
            error |= event[0].equals("=error");
            if (event[0].equals("=pass")) passed = (byte[]) event[1];
            if (event[0].equals("+to-client") || event[0].equals("=pass") && packet.direction == Direction.CLIENTBOUND) received.add((byte[]) event[1]);
        }
        if (error) return false;
        final var info = session.getProtocolInfo();
        out.line("state", info.getServerState(), info.getClientState());
        played.add(packet);
        return true;
    }

    /** What the client got when the last packet was recorded */
    private final List<byte[]> received = new ArrayList<>();
    private Session last;

    /** A new session in which these packets were played */
    private Session session(final List<Packet> played) {
        // Via keeps every player until the channel is closed
        if (last != null) last.close();
        final Session session = last = new Session(server);
        played.forEach(it -> session.play(it.direction, it.bytes));
        return session;
    }

    private byte[] handshake(final int intent) {
        final ByteBuf packet = Unpooled.buffer();
        Types.VAR_INT.writePrimitive(packet, 0);
        Types.VAR_INT.writePrimitive(packet, client.getVersion());
        Types.STRING.write(packet, meant.host());
        packet.writeShort(25565);
        Types.VAR_INT.writePrimitive(packet, intent);
        return ByteBufUtil.getBytes(packet);
    }
}
