import com.viaversion.viaversion.api.data.entity.EntityTracker;
import com.viaversion.viaversion.api.minecraft.codec.CodecContext;
import com.viaversion.viaversion.codec.hash.HashFunction;
import com.viaversion.viaversion.api.minecraft.data.StructuredData;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataContainer;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataKey;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.types.version.VersionedTypesHolder;
import com.viaversion.viaversion.codec.CodecRegistryContext;
import com.viaversion.viaversion.codec.hash.HashOps;
import com.viaversion.viaversion.rewriter.StructuredItemRewriter;
import com.viaversion.viaversion.util.KeyMappings;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Path;
import java.util.List;
import java.util.SplittableRandom;
import java.util.stream.IntStream;

/** Reads, writes, hashes and changes made up values of each component of an item */
final class Components {
    /** What a server has sent with these names, eight each: {@code instrument_0} to {@code instrument_7} */
    static final List<String> REGISTRIES = List.of("damage_type", "enchantment", "banner_pattern", "trim_material", "trim_pattern",
        "instrument", "jukebox_song", "painting_variant", "block_transformer", "decorated_pot_pattern", "wolf_variant", "wolf_sound_variant",
        "pig_variant", "cow_variant", "chicken_variant", "zombie_nautilus_variant", "frog_variant", "cat_variant", "pig_sound_variant",
        "cow_sound_variant", "chicken_sound_variant", "cat_sound_variant");

    /** Names in them that steps before 1.21 know, and others that they don't */
    static final java.util.Map<String, List<String>> KNOWN = java.util.Map.of(
        "enchantment", List.of("soul_speed", "minecraft:sharpness", "efficiency", "mending", "wind_burst", "protection"),
        "painting_variant", List.of("aztec", "minecraft:kebab", "wither", "backyard", "earth", "tides"),
        "jukebox_song", List.of("13", "minecraft:cat", "relic", "creator"));

    /**
     * {@code registries <names>}, {@code value <client> <server> <from|to> <id> <name> <input> <output or "error"> <hash, "error", "-" if there can't be one or "?" if nobody asks>}, and
     * {@code change <client> <server> <to-client|to-server> <id> <input> <output or "error">}
     */
    static void write(final Path file, final ProtocolManager manager, final String[][] pairs, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            out.line("registries", String.join(" ", REGISTRIES));
            for (final String[] pair : pairs) {
                final var client = ProtocolVersion.getClosest(pair[0]);
                final var server = ProtocolVersion.getClosest(pair[1]);
                final var path = manager.getProtocolPath(client, server);
                if (path == null || path.size() != 1) continue;
                final Protocol<?, ?, ?, ?> protocol = path.get(0).protocol();
                if (protocol.types() == null || protocol.mappedTypes() == null) continue;
                final var session = new Session(server);
                protocol.init(session);
                final EntityTracker tracker = protocol.getEntityRewriter().tracker(session);
                for (final String registry : REGISTRIES) {
                    tracker.addRegistryKeys(registry, new KeyMappings(IntStream.range(0, 8).mapToObj(it -> registry + "_" + it).toArray(String[]::new)));
                }
                final var access = CodecContext.RegistryAccess.of(protocol, session);
                for (final boolean isMapped : new boolean[]{false, true}) {
                    final VersionedTypesHolder types = isMapped ? protocol.mappedTypes() : protocol.types();
                    // Clients send hashes since 1.21.5, so nobody asks for that of an older format
                    final boolean isHashed = (isMapped ? client : server).newerThanOrEqualTo(ProtocolVersion.v1_21_5);
                    final var context = new CodecRegistryContext(protocol, access, isMapped);
                    for (int id = 0; types.structuredData().key(id) != null; id++) {
                        final StructuredDataKey<?> key = types.structuredData().key(id);
                        for (int i = 0; i < effort; i++) {
                            final Inventing input = new Inventing(new SplittableRandom(i * 1000L + id), 2000, List.of());
                            final Object[] value = value(key.type(), input, context);
                            if (value[0] == null && i % 8 != 0) continue;
                            final Object bytes = value[0] == null ? "error" : value[0];
                            final Object hash = !isHashed ? "?" : !types.structuredDataKeys().supportsOps(key) ? "-" : value[1];
                            out.line("value", pair[0], pair[1], isMapped ? "to" : "from", id, key.identifier(), input.bytes(), bytes, hash);
                            if (value[0] == null) continue;
                            final byte[] changed = change(key, id, (byte[]) value[0], protocol, session, !isMapped);
                            out.line("change", pair[0], pair[1], isMapped ? "to-server" : "to-client", id, value[0], changed == null ? "error" : changed);
                        }
                    }
                }
            }
        }
    }

    /** The bytes and the hash */
    private static <T> Object[] value(final Type<T> type, final ByteBuf input, final CodecContext context) {
        final ByteBuf output = Unpooled.buffer();
        final T value;
        try {
            value = type.readTrackingDepth(input);
            type.write(output, value);
        } catch (final Exception e) {
            return new Object[]{null, "error"};
        }
        final var hasher = new HashOps(context, HashFunction.crc32c());
        try {
            type.write(hasher, value);
        } catch (final Exception e) {
            return new Object[]{ByteBufUtil.getBytes(output), "error"};
        }
        return new Object[]{ByteBufUtil.getBytes(output), hasher.hash()};
    }

    private static <T> byte[] change(final StructuredDataKey<T> key, final int id, final byte[] bytes, final Protocol<?, ?, ?, ?> protocol,
                                     final Session session, final boolean isToClient) throws Exception {
        final var container = new StructuredDataContainer(new StructuredData<?>[]{StructuredData.of(key, key.type().read(Unpooled.wrappedBuffer(bytes)), id)});
        final Method method = StructuredItemRewriter.class.getDeclaredMethod(isToClient ? "handleRewritablesToClient" : "handleRewritablesToServer",
            isToClient ? new Class<?>[]{com.viaversion.viaversion.api.connection.UserConnection.class, StructuredDataContainer.class, com.viaversion.viaversion.api.data.item.ItemHasher.class}
                : new Class<?>[]{com.viaversion.viaversion.api.connection.UserConnection.class, StructuredDataContainer.class});
        method.setAccessible(true);
        final ByteBuf output = Unpooled.buffer();
        try {
            if (isToClient) method.invoke(protocol.getItemRewriter(), session, container, null);
            else method.invoke(protocol.getItemRewriter(), session, container);
            container.data().values().iterator().next().write(output);
        } catch (final InvocationTargetException | RuntimeException e) {
            return null;
        }
        return ByteBufUtil.getBytes(output);
    }
}
