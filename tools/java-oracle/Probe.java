import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolPathEntry;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.connection.UserConnectionImpl;
import com.viaversion.viaversion.exception.CancelException;
import com.viaversion.viaversion.protocol.ProtocolPipelineImpl;
import com.viaversion.viaversion.protocol.packet.PacketWrapperImpl;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import java.io.File;
import java.util.*;

/** How many kinds of packets get a valid invented packet through one pair of versions? */
public final class Probe {
    public static void main(final String[] args) throws Exception {
        final var manager = ViaHost.start(new File(args[0]));
        for (int a = 1; a + 1 < args.length; a += 2) {
            final ProtocolVersion client = ProtocolVersion.getClosest(args[a]), server = ProtocolVersion.getClosest(args[a + 1]);
            final List<ProtocolPathEntry> path = manager.getProtocolPath(client, server);
            for (final Direction direction : Direction.values()) {
                final Protocol<?, ?, ?, ?> first = (direction == Direction.CLIENTBOUND ? path.getLast() : path.getFirst()).protocol();
                final var types = (direction == Direction.CLIENTBOUND ? first.getPacketTypesProvider().unmappedClientboundPacketTypes()
                    : first.getPacketTypesProvider().unmappedServerboundPacketTypes()).get(State.PLAY).types();
                int packets = 0, valid = 0, tries = 0; final List<String> never = new ArrayList<>(); final Map<String, Integer> why = new TreeMap<>();
                final long start = System.nanoTime();
                for (final PacketType type : types) {
                    int ok = 0; String last = "";
                    for (int i = 0; i < 30; i++) {
                        tries++;
                        final var user = new UserConnectionImpl(new EmbeddedChannel(), true);
                        new ProtocolPipelineImpl(user);
                        user.getProtocolInfo().setProtocolVersion(client); user.getProtocolInfo().setServerProtocolVersion(server);
                        user.getProtocolInfo().setClientState(State.PLAY); user.getProtocolInfo().setServerState(State.PLAY);
                        user.getProtocolInfo().getPipeline().add(path.stream().map(it -> (Protocol) it.protocol()).toList());
                        final var in = new Inventing(new SplittableRandom(type.getId() * 1000L + i));
                        final var wrapper = new PacketWrapperImpl(type.getId(), in, user);
                        try {
                            user.getProtocolInfo().getPipeline().transform(direction, State.PLAY, wrapper);
                            wrapper.writeToBuffer(Unpooled.buffer());
                            ok++;
                        } catch (final CancelException e) { ok++;
                        } catch (final Throwable e) { Throwable c = e; while (c.getCause() != null) c = c.getCause(); last = c.toString().split("\n")[0]; }
                    }
                    packets++; valid += ok;
                    if (ok == 0) never.add(type.getName() + " (" + (last.length() > 90 ? last.substring(0, 90) : last) + ")");
                }
                System.out.printf("%s -> %s %s: %d kinds, %.0f%% of %d tries valid, never valid: %d, %.1f s%n", client.getName(), server.getName(), direction, packets, 100.0 * valid / tries, tries, never.size(), (System.nanoTime() - start) / 1e9);
                never.forEach(it -> System.out.println("    " + it));
            }
        }
        System.exit(0);
    }
}
