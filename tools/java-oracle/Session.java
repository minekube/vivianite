import com.viaversion.viabackwards.protocol.v1_21_2to1_21.storage.PlayerStorage;
import com.viaversion.viabackwards.protocol.v1_21_2to1_21.task.PlayerPacketsTickTask;
import com.viaversion.viabackwards.protocol.v1_21_6to1_21_5.storage.ChestDialogStorage;
import com.viaversion.viabackwards.protocol.v26_4to26_3.Protocol26_4To26_3;
import com.viaversion.viarewind.protocol.v1_9to1_8.data.WitherBossBar;
import com.viaversion.viarewind.protocol.v1_9to1_8.task.CooldownIndicatorTask;
import com.viaversion.viarewind.protocol.v1_9to1_8.task.LevitationUpdateTask;
import com.viaversion.viaversion.protocols.v26_3to26_4.crypto.SessionKeys26_4;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.KeyExchangeProvider;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.LegacyKeyExchangeProvider;
import java.lang.reflect.Field;
import java.security.GeneralSecurityException;
import java.security.KeyPair;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.ConnectionOptionsProvider;
import com.viaversion.viaversion.protocols.v1_8to1_9.provider.CompressionProvider;
import com.viaversion.viaversion.protocols.v1_8to1_9.task.IdlePacketTask;
import com.viaversion.viarewind.protocol.v1_8to1_7_6_10.provider.CompressionHandlerProvider;
import com.viaversion.viarewind.protocol.v1_8to1_7_6_10.task.WorldBorderUpdateTask;
import com.viaversion.viabackwards.protocol.v1_20_5to1_20_3.provider.TransferProvider;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.data.entity.EntityTracker;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.protocol.version.VersionProvider;
import com.viaversion.viaversion.connection.UserConnectionImpl;
import com.viaversion.viaversion.data.entity.EntityTrackerBase;
import com.viaversion.viaversion.exception.CancelException;
import com.viaversion.viaversion.protocol.ProtocolPipelineImpl;
import com.viaversion.viaversion.protocol.packet.PacketWrapperImpl;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import io.netty.channel.ChannelFuture;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.handler.codec.DecoderException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** One connection of the real Via on the side of the client, that writes down what it sends */
final class Session extends UserConnectionImpl {
    private static final Field ENTITIES = entities();
    /**
     * {@code +to-client}, {@code +to-server} and the bytes, for each packet that a step sent in addition, and
     * {@code +read-from-server} or {@code +write-to-server} with the options and the threshold of the compression
     */
    private final List<Object[]> events = new ArrayList<>();
    private final EmbeddedChannel channel;
    private final ProtocolVersion server;

    Session(final ProtocolVersion server) {
        this(server, new EmbeddedChannel());
    }

    private Session(final ProtocolVersion server, final EmbeddedChannel channel) {
        super(channel, true);
        this.server = server;
        this.channel = channel;
        new ProtocolPipelineImpl(this);
        resetContainers();
        resetBossBars();
        FixedRandom.ticks = 0;
    }

    /** When all entities go, they go in the order of their ids, decision 39. Via has the order of a hash map there. */
    @SuppressWarnings("unchecked")
    private void sortEntities() {
        try {
            for (final EntityTracker tracker : getEntityTrackers()) {
                if (!(tracker instanceof EntityTrackerBase)) continue;
                var all = (Map<Integer, Object>) ENTITIES.get(tracker);
                if (all.size() < 2) continue;
                // One by one, as the linked map says that it is a sorted one already
                final var sorted = new TreeMap<Integer, Object>();
                all.forEach(sorted::put);
                if (!all.getClass().getSimpleName().contains("Linked")) {
                    all = (Map<Integer, Object>) Class.forName(ENTITIES.getType().getPackageName() + ".Int2ObjectLinkedOpenHashMap").getConstructor().newInstance();
                    ENTITIES.set(tracker, all);
                }
                all.clear();
                all.putAll(sorted);
            }
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static Field entities() {
        try {
            final var field = EntityTrackerBase.class.getDeclaredField("entities");
            field.setAccessible(true);
            return field;
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Has to be the provider of Via, it asks the session for the version of its server */
    static final class Versions implements VersionProvider {
        @Override
        public ProtocolVersion getClosestServerProtocol(final UserConnection connection) {
            return ((Session) connection).server;
        }
    }

    /** Has to be the provider of Via too */
    static final class Options implements ConnectionOptionsProvider {
        @Override
        public void applyInbound(final UserConnection connection, final byte options, final int threshold) {
            ((Session) connection).events.add(new Object[]{"+read-from-server", options, threshold});
        }

        @Override
        public void applyOutbound(final UserConnection connection, final byte options, final int threshold) {
            ((Session) connection).events.add(new Object[]{"+write-to-server", options, threshold});
        }
    }

    /** The platform would tell the client and close the connection */
    @Override
    public void disconnect(final String reason) {
        events.add(new Object[]{"+disconnect", com.viaversion.viaversion.util.ChatColorUtil.translateAlternateColorCodes(reason).getBytes(java.nio.charset.StandardCharsets.UTF_8)});
    }

    /**
     * The platform that answers a server for the client, always with the same. It is written down as {@code +exchange-keys}, whether to
     * authenticate, and both parts of the answer.
     */
    static final class Keys implements KeyExchangeProvider {
        @Override
        public void handleKeyExchange(final UserConnection connection, final KeyExchange asked) {
            final KeyPair own = LoginKeys.x25519();
            final SessionKeys26_4 keys;
            try {
                keys = SessionKeys26_4.create(false, own, "a", own.getPublic(), "b", 1, 2, true);
            } catch (final GeneralSecurityException e) {
                throw new IllegalStateException(e);
            }
            ((Session) connection).events.add(new Object[]{"+exchange-keys", asked.shouldAuthenticate(), own.getPublic().getEncoded(), keys.integrityDigest()});
            new KeyExchange(Protocol26_4To26_3.class, connection, keys, own.getPublic(), asked.shouldAuthenticate()).sendResponse();
        }
    }

    static final class LegacyKeys implements LegacyKeyExchangeProvider {
        @Override
        public void handleKeyExchange(final UserConnection connection, final LegacyKeyExchange asked) {
            final byte[] secret = {1, 2, 3}, challenge = {4, 5};
            ((Session) connection).events.add(new Object[]{"+exchange-keys", asked.shouldAuthenticate(), secret, challenge});
            new LegacyKeyExchange(connection, asked.serverHash(), asked.secretKey(), secret, challenge, asked.shouldAuthenticate()).sendResponse();
        }
    }

    /** The platform would change its channel */
    static final class Compression extends CompressionProvider {
        @Override
        public void handlePlayCompression(final UserConnection connection, final int threshold) {
            final Options options = new Options();
            options.applyInbound(connection, COMPRESSION, threshold);
            options.applyOutbound(connection, COMPRESSION, threshold);
        }
    }

    /** Here too. A client of 1.7 can't compress, so it is only about the server. */
    static final class CompressionOfServer extends CompressionHandlerProvider {
        @Override
        public void setCompressionThreshold(final UserConnection connection, final int threshold) {
            new Compression().handlePlayCompression(connection, threshold);
        }

        @Override
        public void onTransformPacket(final UserConnection connection) {
        }
    }

    /** The bit of {@link ConnectionOptionsProvider} */
    private static final byte COMPRESSION = 2;

    /** The platform would send the player there: {@code +transfer}, the host and the port */
    static final class Transfers implements TransferProvider {
        @Override
        public void connectToServer(final UserConnection connection, final String host, final int port) {
            ((Session) connection).events.add(new Object[]{"+transfer", host.getBytes(java.nio.charset.StandardCharsets.UTF_8), port});
        }
    }

    void close() {
        channel.close();
    }

    /**
     * Takes a packet through Via. The events are the packets that were sent before it, then {@code =pass} with its bytes,
     * {@code =cancel} or {@code =error}, then those that were scheduled for later.
     */
    List<Object[]> play(final Direction direction, final byte[] packet) {
        events.clear();
        if (direction == null) return ticks(Byte.toUnsignedInt(packet[0]) << 8 | Byte.toUnsignedInt(packet[1]));
        sortEntities();
        ByteBuf buffer = Unpooled.buffer().writeBytes(packet);
        try {
            if (shouldTransformPacket()) {
                // It is the connection of a client, where packets to it come in
                buffer = direction == Direction.CLIENTBOUND ? transformIncoming(buffer.alloc(), buffer, Cancelled::new)
                    : transformOutgoing(buffer.alloc(), buffer, Cancelled::new);
            }
            events.add(new Object[]{"=pass", ByteBufUtil.getBytes(buffer)});
        } catch (final Cancelled e) {
            events.add(new Object[]{"=cancel"});
        } catch (final Throwable e) {
            // The connection is over, so nobody gets what was scheduled
            events.add(new Object[]{"=error"});
            return List.copyOf(events);
        }
        channel.runPendingTasks();
        final ChestDialogStorage storage = get(ChestDialogStorage.class);
        if (storage == null || storage.phase() != ChestDialogStorage.Phase.WAITING_FOR_RESPONSE) waiting = 0;
        return List.copyOf(events);
    }

    /** ViaBackwardsPlatform.enable: its task for dialogs runs every so many ticks */
    private static final int DIALOG_PERIOD = 20;
    /** How many ticks a dialog has waited for the server */
    private int waiting;

    /** So many ticks of the game, for those that wait for one. Via has a task for that, but it runs whenever it wants. */
    private List<Object[]> ticks(final int count) {
        try {
            for (int i = 0; i < count; i++) {
                FixedRandom.ticks++;
                final PlayerStorage player = get(PlayerStorage.class);
                new IdlePacketTask().run();
                if (player != null) new PlayerPacketsTickTask().run(this, player);
                final ChestDialogStorage storage = get(ChestDialogStorage.class);
                if (storage == null || storage.phase() != ChestDialogStorage.Phase.WAITING_FOR_RESPONSE) waiting = 0;
                else if (waiting++ % DIALOG_PERIOD == 0) storage.tick(this);
                // As ViaRewindPlatform.init starts them
                new WorldBorderUpdateTask().run();
                new LevitationUpdateTask().run();
                new CooldownIndicatorTask().run();
                channel.runPendingTasks();
            }
            events.add(new Object[]{"=cancel"});
        } catch (final Throwable e) {
            events.add(new Object[]{"=error"});
        }
        channel.runPendingTasks();
        return List.copyOf(events);
    }

    /** All sessions have one counter for the ids of dialogs in Via */
    private static void resetContainers() {
        try {
            final var field = ChestDialogStorage.class.getDeclaredField("FAKE_ID_COUNTER");
            field.setAccessible(true);
            ((java.util.concurrent.atomic.AtomicInteger) field.get(null)).set(Byte.MAX_VALUE / 2 + 1);
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /** All sessions also have one for the withers of 1.8 */
    private static void resetBossBars() {
        try {
            final var field = WitherBossBar.class.getDeclaredField("highestId");
            field.setAccessible(true);
            field.setInt(null, Integer.MAX_VALUE - 10000);
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The bytes that a packet needs to be read, made up on the way. This changes the session. */
    byte[] invent(final Direction direction, final int id, final Inventing body) {
        final var wrapper = new PacketWrapperImpl(id, body, this);
        try {
            final State state = getProtocolInfo().getState(direction);
            getProtocolInfo().getPipeline().transform(direction, state, wrapper);
            wrapper.writeToBuffer(Unpooled.buffer());
        } catch (final CancelException | RuntimeException | StackOverflowError | OutOfMemoryError e) {
            // What was made up until here is a packet that fails, and that is worth a question too
        } catch (final Exception e) {
            // The same
        }
        final ByteBuf packet = Unpooled.buffer();
        com.viaversion.viaversion.api.type.Types.VAR_INT.writePrimitive(packet, id);
        packet.writeBytes(body.bytes());
        return ByteBufUtil.getBytes(packet);
    }

    private static final class Cancelled extends DecoderException {
        Cancelled(final Throwable cause) {
            super(cause);
        }
    }

    private void sent(final String to, final ByteBuf packet) {
        events.add(new Object[]{to, ByteBufUtil.getBytes(packet)});
        packet.release();
    }

    @Override
    public void sendRawPacket(final ByteBuf packet) {
        sent("+to-client", packet);
    }

    @Override
    public ChannelFuture sendRawPacketFuture(final ByteBuf packet) {
        sent("+to-client", packet);
        return channel.newSucceededFuture();
    }

    @Override
    public void scheduleSendRawPacket(final ByteBuf packet) {
        channel.eventLoop().execute(() -> sent("+to-client", packet));
    }

    @Override
    public void sendRawPacketToServer(final ByteBuf packet) {
        sent("+to-server", packet);
    }

    @Override
    public void scheduleSendRawPacketToServer(final ByteBuf packet) {
        channel.eventLoop().execute(() -> sent("+to-server", packet));
    }
}
