import com.viaversion.nbt.tag.*;
import com.viaversion.viaversion.api.data.entity.EntityTracker;
import com.viaversion.viaversion.api.minecraft.codec.CodecContext;
import com.viaversion.viaversion.codec.hash.HashFunction;
import com.viaversion.viaversion.api.minecraft.data.StructuredData;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataContainer;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataKey;
import com.viaversion.viaversion.api.minecraft.item.data.DebugStickState;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.types.version.VersionedTypes;
import com.viaversion.viaversion.api.type.types.version.VersionedTypesHolder;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.Protocol1_20_3To1_20_5;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.rewriter.ComponentRewriter1_20_5;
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
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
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
        "trim_pattern", List.of("flow", "minecraft:bolt", "coast"),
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
                if (protocol instanceof Protocol1_20_3To1_20_5 first) { // The one that makes components
                    final var session = new Session(server);
                    first.init(session);
                    tags(out, first, session, effort);
                    continue;
                }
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

    /**
     * What the items in texts look like: {@code totag <client> <server> <id> <input> <compound with the component, or "error">}, and
     * {@code fromtag <client> <server> <id> <compound with the component> <output or "error">}
     */
    private static void tags(final Answers out, final Protocol1_20_3To1_20_5 protocol, final Session session, final int effort) {
        final var types = VersionedTypes.V1_20_5;
        final var rewriter = (ComponentRewriter1_20_5<?>) protocol.getComponentRewriter();
        for (int id = 0; types.structuredData().key(id) != null; id++) {
            final StructuredDataKey<?> key = types.structuredData().key(id);
            final var random = new SplittableRandom(id);
            int wanted = effort * 8;
            for (int i = 0; i < effort * 200 && wanted > 0; i++) {
                final byte[] bytes;
                final Map<StructuredDataKey<?>, StructuredData<?>> data = new LinkedHashMap<>();
                try {
                    final Object value = i == 0 ? null : key.type().readTrackingDepth(new Inventing(random.split(), 300, List.of()));
                    // Not even Java writes a tag that isn't there within something else, except for these. We refuse it.
                    if (value instanceof DebugStickState stick && stick.tag() == null || value instanceof Tag[] lore && Arrays.asList(lore).contains(null)) continue;
                    data.put(key, i == 0 ? StructuredData.empty(key, id) : StructuredData.of((StructuredDataKey) key, value, id));
                    final var output = Unpooled.buffer();
                    if (i > 0) ((Type) key.type()).write(output, value);
                    bytes = ByteBufUtil.getBytes(output);
                    if (i > 0) data.put(key, StructuredData.of((StructuredDataKey) key, key.type().read(Unpooled.wrappedBuffer(bytes)), id));
                } catch (final Exception e) {
                    continue;
                }
                wanted--;
                if (i < 40) meant(out, rewriter, session, id, key.identifier(), random);
                CompoundTag tag = null;
                try {
                    tag = rewriter.toTag(session, data);
                    out.line("totag", "1.20.5", "1.20.3", id, i == 0 ? "removed" : bytes, written(tag));
                } catch (final RuntimeException e) {
                    out.line("totag", "1.20.5", "1.20.3", id, bytes, "error");
                    continue;
                }
                fromTag(out, rewriter, session, id, tag);
                if (i == 0) continue;
                for (int change = 0; change < 3; change++) {
                    final var changed = tag.copy();
                    for (int times = random.nextInt(1, 3); times > 0; times--) changed(changed, random);
                    fromTag(out, rewriter, session, id, changed);
                }
            }
        }
    }

    /** Those that have to have something in them, which bytes seldom have */
    private static void meant(final Answers out, final ComponentRewriter1_20_5<?> rewriter, final Session session, final int id, final String name, final SplittableRandom random) {
        final var effect = new CompoundTag();
        effect.putString("id", List.of("minecraft:speed", "luck", "a").get(random.nextInt(3)));
        for (final String one : List.of("amplifier", "duration")) if (random.nextBoolean()) effect.putInt(one, random.nextInt(300));
        for (final String one : List.of("ambient", "show_particles", "show_icon")) if (random.nextBoolean()) effect.putBoolean(one, random.nextBoolean());
        if (random.nextInt(3) == 0) effect.put("hidden_effect", effect.copy());
        final var known = new CompoundTag();
        known.putString("id", "minecraft:pig");
        final Tag value = switch (name) {
            case "food" -> {
                final var one = new CompoundTag();
                one.put("effect", effect);
                if (random.nextBoolean()) one.putFloat("probability", random.nextInt(-1, 6) / 4F);
                final var food = new CompoundTag();
                food.putInt("nutrition", 3);
                food.putFloat("saturation", 1.5F);
                food.put("effects", new ListTag<>(List.of(one, one.copy())));
                yield food;
            }
            case "entity_data", "block_entity_data" -> known;
            case "bees" -> {
                final var bee = new CompoundTag();
                if (random.nextInt(4) > 0) bee.put("entity_data", known);
                if (random.nextInt(4) > 0) bee.putInt("ticks_in_hive", random.nextInt(50));
                if (random.nextInt(4) > 0) bee.putInt("min_ticks_in_hive", random.nextInt(50));
                yield new ListTag<>(List.of(bee));
            }
            case "potion_contents" -> {
                final var contents = new CompoundTag();
                contents.putString("potion", "minecraft:water");
                contents.put("custom_effects", new ListTag<>(List.of(effect)));
                yield contents;
            }
            case "written_book_content" -> {
                final var page = new CompoundTag();
                page.putString("raw", "\"a\"");
                if (random.nextBoolean()) page.putString("filtered", "{\"text\":\"b\"}");
                final var title = new CompoundTag();
                title.putString("raw", "title");
                final var book = new CompoundTag();
                book.put("title", title);
                book.putString("author", "a");
                book.put("pages", new ListTag<>(List.of(page)));
                yield book;
            }
            default -> null;
        };
        if (value == null) return;
        final var tag = new CompoundTag();
        tag.put(name, value);
        fromTag(out, rewriter, session, id, tag);
    }

    private static byte[] written(final CompoundTag tag) {
        final var output = Unpooled.buffer();
        Types.TRUSTED_COMPOUND_TAG.write(output, tag);
        return ByteBufUtil.getBytes(output);
    }

    private static void fromTag(final Answers out, final ComponentRewriter1_20_5<?> rewriter, final Session session, final int id, final CompoundTag tag) {
        final var bytes = written(tag);
        final var output = Unpooled.buffer();
        Object result;
        try {
            // Of a number that is none only one kind arrives
            final var read = Types.TRUSTED_COMPOUND_TAG.read(Unpooled.wrappedBuffer(bytes));
            for (final var data : rewriter.toData(session, read)) {
                if (!data.isEmpty()) data.write(output);
            }
            result = ByteBufUtil.getBytes(output);
        } catch (final RuntimeException e) {
            result = "error";
        }
        out.line("fromtag", "1.20.5", "1.20.3", id, bytes, result);
    }

    /** Something of it is gone or something else. The name of the component itself stays. */
    private static void changed(final Tag tag, final SplittableRandom random) {
        if (tag instanceof CompoundTag compound && !compound.isEmpty()) {
            final var names = List.copyOf(compound.keySet());
            final var name = names.get(random.nextInt(names.size()));
            final var value = compound.get(name);
            if (random.nextInt(3) > 0) changed(value, random);
            else if (random.nextInt(3) == 0) compound.remove(name);
            else compound.put(name, other(value, random));
        } else if (tag instanceof ListTag<?> list && !list.isEmpty()) {
            changed(list.get(random.nextInt(list.size())), random);
        }
    }

    private static Tag other(final Tag value, final SplittableRandom random) {
        return switch (random.nextInt(9)) {
            case 0 -> new StringTag("minecraft:" + value.asRawString());
            case 1 -> new IntTag(value instanceof NumberTag number ? -number.asInt() : 3);
            case 2 -> new FloatTag(1.5F);
            case 3 -> new ByteTag((byte) random.nextInt(2));
            case 4 -> new CompoundTag();
            case 5 -> new ListTag<>(StringTag.class);
            case 6 -> new StringTag("mainhand");
            case 7 -> new IntTag(random.nextInt(20));
            default -> new StringTag("");
        };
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
