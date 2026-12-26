import com.viaversion.viaversion.protocols.v26_3to26_4.provider.ConnectionOptionsProvider;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.protocol.version.VersionProvider;
import com.viaversion.viaversion.connection.UserConnectionImpl;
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

/** One connection of the real Via on the side of the client, that writes down what it sends */
final class Session extends UserConnectionImpl {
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

    void close() {
        channel.close();
    }

    /**
     * Takes a packet through Via. The events are the packets that were sent before it, then {@code =pass} with its bytes,
     * {@code =cancel} or {@code =error}, then those that were scheduled for later.
     */
    List<Object[]> play(final Direction direction, final byte[] packet) {
        events.clear();
        final ByteBuf buffer = Unpooled.buffer().writeBytes(packet);
        try {
            if (shouldTransformPacket()) {
                if (direction == Direction.CLIENTBOUND) transformClientbound(buffer, Cancelled::new);
                else transformServerbound(buffer, Cancelled::new);
            }
            events.add(new Object[]{"=pass", ByteBufUtil.getBytes(buffer)});
        } catch (final Cancelled e) {
            events.add(new Object[]{"=cancel"});
        } catch (final Throwable e) {
            events.add(new Object[]{"=error"});
        }
        channel.runPendingTasks();
        return List.copyOf(events);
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
