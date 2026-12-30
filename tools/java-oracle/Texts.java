import com.viaversion.nbt.tag.ByteArrayTag;
import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.DoubleTag;
import com.viaversion.nbt.tag.FloatTag;
import com.viaversion.nbt.tag.IntArrayTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.LongArrayTag;
import com.viaversion.nbt.tag.LongTag;
import com.viaversion.nbt.tag.MixedListTag;
import com.viaversion.nbt.tag.ShortTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonParser;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.libs.mcstructs.text.serializer.TextComponentSerializer;
import com.viaversion.viaversion.libs.mcstructs.text.utils.TextUtils;
import com.viaversion.viaversion.util.ComponentUtil;
import com.viaversion.viaversion.util.SerializerVersion;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufUtil;
import io.netty.buffer.Unpooled;
import java.io.ByteArrayOutputStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import java.util.random.RandomGenerator;
import java.util.regex.Pattern;

/**
 * What Via makes of texts in every version that it knows.
 *
 * {@code <operation> <version> <input>} and what comes out. A text begins with {@code =} and has a {@code %} and two digits for what isn't
 * plain, also for half of a surrogate pair. A tag is hexadecimal. What is done with two versions, or with none, has both in front of the input.
 */
final class Texts {
    private static final SerializerVersion[] VERSIONS = SerializerVersion.values();

    /** As it is written in JSON */
    private record Raw(String json) {
    }

    private interface Action {
        Object run() throws Throwable;
    }

    /** {@code null}, a text or a tag */
    private static String answer(final Action action) {
        try {
            final Object result = action.run();
            return switch (result) {
                case null -> "null";
                case final Tag tag -> HexFormat.of().formatHex(bytes(tag));
                default -> plain(result.toString());
            };
        } catch (final Throwable e) {
            return "error";
        }
    }

    private static byte[] bytes(final Tag tag) {
        final ByteBuf output = Unpooled.buffer();
        Types.TAG.write(output, tag);
        return ByteBufUtil.getBytes(output);
    }

    /** As it comes out of a packet */
    private static Tag sent(final Tag tag) {
        return Types.TAG.read(Unpooled.wrappedBuffer(bytes(tag)));
    }

    /** UTF-8, and three bytes for half of a surrogate pair */
    private static String plain(final String text) {
        final var bytes = new ByteArrayOutputStream();
        text.codePoints().forEach(it -> {
            if (it >= 0xD800 && it < 0xE000) bytes.writeBytes(new byte[]{(byte) (0xE0 | it >> 12), (byte) (0x80 | it >> 6 & 0x3F), (byte) (0x80 | it & 0x3F)});
            else bytes.writeBytes(Character.toString(it).getBytes(StandardCharsets.UTF_8));
        });
        final var out = new StringBuilder("=");
        for (final byte it : bytes.toByteArray()) {
            if (it > ' ' && it < 127 && it != '%') out.append((char) it);
            else out.append(String.format("%%%02x", it & 0xFF));
        }
        return out.toString();
    }

    private static final Field SERIALIZER = field(SerializerVersion.class, "jsonSerializer"), GSON = field(TextComponentSerializer.class, "gson");

    private static Field field(final Class<?> of, final String name) {
        try {
            final Field field = of.getDeclaredField(name);
            field.setAccessible(true);
            return field;
        } catch (final NoSuchFieldException e) {
            throw new IllegalStateException(e);
        }
    }

    /** From 1.16 to 1.19.4 Java counts translations in entities as long as it runs, so that at some time none works. Here each text begins anew. */
    private static void forget() throws IllegalAccessException {
        for (final SerializerVersion version : VERSIONS) GSON.set(SERIALIZER.get(version), null);
    }

    static void write(final Path file, final int effort) throws Exception {
        try (var out = new Answers(file)) {
            tooLong(out);
            for (int i = 0; i < effort * 200; i++) {
                forget();
                new Texts(new SplittableRandom(i * 104729L + 1)).convert(out);
            }
            for (int i = 0; i < effort * 200; i++) {
                final var random = new SplittableRandom(i * 7919L);
                final var made = new Texts(random);
                final SerializerVersion from = VERSIONS[random.nextInt(VERSIONS.length)];
                // Mostly as the version writes it itself
                made.isNew = made.oneIn(8) ? random.nextBoolean() : from.ordinal() >= SerializerVersion.V1_21_6.ordinal();
                made.isOld = made.oneIn(3) ? random.nextBoolean() : from.ordinal() < SerializerVersion.V1_16.ordinal();
                final Object text = made.text(random.nextInt(4));
                final String operation = made.any("text", "text", "json", "tag");
                final Tag tag = operation.equals("tag") ? sent(made.tag(text)) : null;
                final String json = tag != null ? null : made.json(text);
                forget();
                final TextComponent component;
                final List<Object> line = new ArrayList<>(List.of(operation, from, tag != null ? bytes(tag) : plain(json)));
                try {
                    component = switch (operation) {
                        case "text" -> from.toComponent(json);
                        case "json" -> from.toComponent(JsonParser.parseString(json));
                        default -> from.toComponent(tag);
                    };
                } catch (final Throwable e) {
                    // Errors are most of it otherwise
                    if (i % 3 == 0) out.line(operation, from, line.get(2), "error");
                    continue;
                }
                if (component == null) {
                    out.line(operation, from, line.get(2), "null");
                    continue;
                }
                final SerializerVersion to = random.nextBoolean() ? from : VERSIONS[random.nextInt(VERSIONS.length)];
                line.addAll(List.of(to, answer(() -> to.toString(component)), answer(() -> to.toTag(component))));
                out.line(line.toArray());
            }
        }
    }

    /** Each of these has a limit in bytes or in UTF-16 units */
    private static void tooLong(final Answers out) throws Exception {
        for (final String unit : new String[]{"a", "é", "\u2028", "😀", "\uD83D"}) {
            for (final int length : new int[]{21844, 32767, 65533, 65535, 65536, 98304}) {
                final int count = length / unit.length();
                final String text = unit.repeat(count);
                final var json = new com.viaversion.viaversion.libs.gson.JsonObject();
                json.addProperty("text", text);
                json.addProperty("color", "red");
                final var tag = new CompoundTag();
                tag.put("a", new ListTag<>(List.of(new StringTag(text))));
                final Map<String, Action> actions = new LinkedHashMap<>();
                actions.put("trim", () -> ((CompoundTag) ComponentUtil.trimStrings(tag)).getListTag("a", StringTag.class).get(0).getValue());
                actions.put("plain", () -> SerializerVersion.V1_12.toComponent(json).asUnformattedString());
                actions.put("tolegacy", () -> ComponentUtil.jsonToLegacy(json));
                for (final var it : actions.entrySet()) out.line("long", it.getKey(), "-", plain(unit) + "*" + count, answer(() -> ((String) it.getValue().run()).length()));
            }
        }
    }

    /** SNBT of 1.7 with a comma at the start of a list keeps Java busy for ever */
    private static final Pattern ENDLESS = Pattern.compile("[\\[,\"{}\\]],");

    static final Map<String, String> TRANSLATIONS = Map.of("a", "%s and %2$s", "text", "%1$s%1$s", "b c", "§c%s", "%s", "", "%s %s", "%s%%%s", "true", "%d");

    /** What is done with texts besides reading and writing them */
    private void convert(final Answers out) throws Exception {
        final String operation = any("snbt", "snbt", "snbt", "tosnbt", "convert", "convert", "converttext", "convertorempty", "stringtotag", "tagtojson", "jsontotag", "tagtostring", "legacytojson", "legacytostring", "legacytoitem",
            "stringtolegacy", "jsontolegacy", "translated", "olditem", "showitem", "plain", "split");
        SerializerVersion from = any(VERSIONS), to = any(VERSIONS);
        switch (operation) {
            case "snbt", "tosnbt", "olditem" -> {
                if (oneIn(2)) from = VERSIONS[random.nextInt(1, SerializerVersion.V1_14.ordinal())];
            }
            // Where the events change
            case "convert", "converttext" -> {
                if (oneIn(2)) from = VERSIONS[random.nextInt(SerializerVersion.V1_16.ordinal(), VERSIONS.length)];
                if (oneIn(2)) to = VERSIONS[random.nextInt(SerializerVersion.V1_16.ordinal())];
            }
            case "stringtotag" -> {
                if (oneIn(2)) from = SerializerVersion.V1_20_3;
                if (!oneIn(8)) to = VERSIONS[random.nextInt(SerializerVersion.V1_20_3.ordinal(), VERSIONS.length)];
            }
            case "tagtojson" -> from = SerializerVersion.V1_20_3;
            case "tagtostring" -> from = SerializerVersion.V1_20_5;
            case "jsontotag" -> from = SerializerVersion.V1_19_4;
            case "stringtolegacy", "jsontolegacy" -> from = SerializerVersion.V1_12;
            // The others can have an event without a text, which setTranslator doesn't take
            case "translated" -> {
                if (from.ordinal() >= SerializerVersion.V1_16.ordinal() && from.ordinal() < SerializerVersion.V1_20_3.ordinal()) from = SerializerVersion.V1_12;
            }
            case "showitem" -> from = VERSIONS[random.nextInt(SerializerVersion.V1_20_3.ordinal(), VERSIONS.length)];
            default -> {
            }
        }
        final SerializerVersion one = from, other = to;
        isNew = one.ordinal() >= SerializerVersion.V1_21_6.ordinal();
        isOld = one.ordinal() < SerializerVersion.V1_16.ordinal();
        final int depth = 1 + random.nextInt(3);
        final Object input = switch (operation) {
            case "snbt" -> oldSnbt(one);
            case "tosnbt" -> sent(tag(some(depth, !oneIn(4))));
            case "tagtojson", "tagtostring" -> sent(tag(text(depth)));
            case "split" -> one.ordinal() < SerializerVersion.V1_20_3.ordinal() ? json(text(depth)) : sent(tag(text(depth)));
            case "showitem" -> sent(tag(spread(oldSnbt(one))));
            case "olditem" -> json(spread(oldSnbt(one)));
            case "legacytojson", "legacytostring", "legacytoitem" -> legacy();
            case "convert" -> json(oneIn(4) ? counted(2) : text(depth));
            case "translated", "jsontolegacy", "plain" -> json(oneIn(8) ? manyParts() : text(depth));
            default -> json(text(depth));
        };
        final String text = input instanceof final String it ? it : null;
        final Tag tag = input instanceof final Tag it ? it : null;
        final boolean isSnbt = operation.equals("snbt") || operation.equals("olditem");
        if (one == SerializerVersion.V1_7 && isSnbt && ENDLESS.matcher(text).find()) return;
        final String answer = answer(() -> switch (operation) {
            case "snbt" -> one.toTag(text);
            case "tosnbt" -> one.toSNBT(tag);
            case "convert" -> ComponentUtil.convertJson(JsonParser.parseString(text), one, other);
            case "converttext" -> ComponentUtil.convertJson(text, one, other);
            case "convertorempty" -> ComponentUtil.convertJsonOrEmpty(text, one, other);
            case "stringtotag" -> ComponentUtil.jsonStringToTag(text, one, other);
            case "tagtojson" -> ComponentUtil.tagToJson(tag);
            case "jsontotag" -> ComponentUtil.jsonToTag(JsonParser.parseString(text));
            case "tagtostring" -> ComponentUtil.tagToJsonString(tag);
            case "legacytojson" -> ComponentUtil.legacyToJson(text);
            case "legacytostring" -> ComponentUtil.legacyToJsonString(text);
            case "legacytoitem" -> ComponentUtil.legacyToJsonString(text, true);
            case "stringtolegacy" -> ComponentUtil.jsonToLegacy(text);
            case "jsontolegacy" -> ComponentUtil.jsonToLegacy(JsonParser.parseString(text));
            case "translated" -> {
                final TextComponent component = one.toComponent(JsonParser.parseString(text));
                TextUtils.setTranslator(component, TRANSLATIONS::get);
                yield component.asLegacyFormatString();
            }
            case "olditem" -> ComponentUtil.deserializeLegacyShowItem(JsonParser.parseString(text), one);
            case "showitem" -> ComponentUtil.deserializeShowItem(tag, one);
            case "plain" -> one.toComponent(JsonParser.parseString(text)).asUnformattedString();
            default -> {
                if (tag == null) {
                    final var lines = new ListTag<>(StringTag.class);
                    for (final TextComponent line : TextUtils.split(one.toComponent(JsonParser.parseString(text)), "a", false)) lines.add(new StringTag(one.toString(line)));
                    yield lines;
                }
                final var lines = new ListTag<>(CompoundTag.class);
                for (final TextComponent line : TextUtils.split(one.toComponent(tag), "a", false)) {
                    final var map = new CompoundTag();
                    map.put("", one.toTag(line));
                    lines.add(map);
                }
                yield lines;
            }
        });
        if (answer.equals("error") && !oneIn(3)) return;
        out.line(operation, from, to, tag != null ? bytes(tag) : plain(text), answer);
    }

    /** With the order that it is written in, which Map.of has not */
    private static Map<String, Object> map(final Object... entries) {
        final Map<String, Object> map = new LinkedHashMap<>();
        for (int i = 0; i < entries.length; i += 2) map.put((String) entries[i], entries[i + 1]);
        return map;
    }

    /** Around the limit for parts of translations */
    private Object manyParts() {
        final int first = random.nextInt(20), second = 30 - first + random.nextInt(5);
        final Object inner = map("translate", "%%".repeat(second), "color", "red");
        final Map<String, Object> outer = map("translate", "%s".repeat(first + 1), "with", List.of(inner));
        return oneIn(2) ? outer : new ArrayList<>(List.of("a", outer));
    }

    /** Old entities with translations, whose parts are counted together */
    private Object counted(final int depth) {
        final List<Object> texts = new ArrayList<>();
        for (int i = random.nextInt(1, 5); i > 0; i--) {
            final String item = "{id:a,Count:2b,count:3,tag:" + snbt(some(1, true)) + ",components:" + snbt(some(1, true)) + "}";
            final String name = depth > 0 && oneIn(2) ? json(counted(depth - 1))
                : oneIn(3) ? json(map("text", "b", "hoverEvent", map("action", "show_item", "value", item))) : "b";
            final String entity = "{type:a,id:'5f3a1b2c-0000-4000-8000-123456789abc',name:'" + name.replace("\\", "\\\\").replace("'", "\\'") + "'}";
            final List<Object> parts = new ArrayList<>();
            final int count = random.nextInt(1, 20);
            for (int part = 0; part < count; part++) parts.add(entity.substring(entity.length() * part / count, entity.length() * (part + 1) / count));
            final Object value = oneIn(4) ? entity : map("translate", "%s".repeat(count), "with", parts);
            texts.add(map("text", "a", "hoverEvent", map("action", "show_entity", "value", value)));
        }
        return texts;
    }

    /** With codes of all kinds */
    private String legacy() {
        final var text = new StringBuilder();
        for (int i = random.nextInt(8); i > 0; i--) {
            text.append(oneIn(2) ? "§" + any("a", "c", "0", "f", "k", "l", "l", "m", "n", "o", "r", "K", "z", "§", "😀", "", " ") : word());
        }
        return text.toString();
    }

    /** SNBT as the version writes it, or parts of it in any order */
    private String oldSnbt(final SerializerVersion version) {
        if (oneIn(4)) return snbt(some(2, !oneIn(8)));
        String text = null;
        try {
            if (oneIn(2)) text = version.toSNBT(tag(some(3, !oneIn(8))));
        } catch (final RuntimeException e) {
            // Not all can be written
        }
        if (text == null) {
            final var parts = new StringBuilder();
            for (int i = random.nextInt(10); i > 0; i--) {
                parts.append(any("{", "}", "[", "]", "{}", "[]", ":", ",", ",", "\"", "\"", "\\", "\\\"", "\\\\", "\"a\\\\\"", "\"a\\\\\"b\"", "\"a\\\"b\"", "a:", "b:", "0:", "1:", "a", "1", "-2b", "+3", "1.5", "2.5f", "7|", "3s", "4L", ".5d", "300b", " ", "\u2003", "\"a\"", "\"b:c,d\"",
                    "true", "FALSE", "[1,2,]", "[-1, 2]", "[+1,2]", "[1|2]", "[,1]", "[1,,2]", "[1]", "[ ]", "[99999999999,1]", "{a:1}", "é", "99999999999"));
            }
            text = oneIn(6) ? parts.toString() : any("{a:" + parts, "{a:" + parts + "}", "{a:[" + parts + "]}", "{" + parts + "}");
        }
        if (oneIn(5)) {
            final int at = random.nextInt(text.length() + 1);
            text = text.substring(0, at) + any("", "\\", "\"", "{", "}", "[", "]", ",", ":", " ", "a") + text.substring(Math.min(text.length(), at + random.nextInt(2)));
        }
        return text;
    }

    private final RandomGenerator random;
    /** How many maps there can be */
    private int left = 30;
    /** Names of 1.21.5, and events of up to 1.15 */
    private boolean isNew, isOld;

    private Texts(final RandomGenerator random) {
        this.random = random;
    }

    private boolean oneIn(final int times) {
        return random.nextInt(times) == 0;
    }

    @SafeVarargs
    private <T> T any(final T... all) {
        return all[random.nextInt(all.length)];
    }

    private String word() {
        return any("a", "b c", "text", "", " ", "1", "true", "é ß", "😀", "\uD83D", "\uDE00x", "<&='>", "\"'", "'", "\\", "\n\t\r\b\f", "\u2028\u2029", "\0\u0001\u007f", "{a:1}", "§cred §l§nbold §rnone",
            "§", "a§", "§zb", "§Kc", "§0§a§1", "http://a.b/c?d=e#f", "%s", "a".repeat(random.nextInt(20)));
    }

    private Object odd() {
        return any(number(), true, null, "x", new ArrayList<>(), new LinkedHashMap<>(), new ArrayList<>(List.of("a")), 0, 1);
    }

    /** One of these numbers, as any kind of tag */
    private Object number() {
        return any(0, 1, -1, 5, 64, 99, 100, 127, 128, -129, 32767, 32768, 2147483647, 2147483648L, Long.MAX_VALUE, Long.MIN_VALUE, (byte) 1, (byte) 0, (short) 3, 1.0F, 0.5F, 0.1F, 0.1, 1.5, -0.0, 1e7, 1.234e-5,
            Float.MAX_VALUE, 1e300, new Raw("1e2"), new Raw("-0"), new Raw("1.0"), new Raw("1.50"), new Raw("12345678901234567890"), new Raw("1e400"), new Raw("1e9999"), new Raw("1e10000"),
            new Raw("0.1e-9999"), new Raw("9223372036854775807"), new Raw("-9223372036854775809"), new Raw("10e-1"), new Raw("16777217.0"), new Raw("4294967297"), new Raw("0e5"));
    }

    private Object bool() {
        return oneIn(8) ? any(0, 1, (byte) 1, 256, new Raw("1.5"), "true", "a") : (Object) random.nextBoolean();
    }

    private Object string() {
        return oneIn(12) ? any(5, true, new Raw("1.50"), List.of("a"), List.of(1)) : word();
    }

    /** Often there, and sometimes something else */
    private void put(final Map<String, Object> map, final int oneIn, final String name, final java.util.function.Supplier<Object> value) {
        if (!oneIn(oneIn)) return;
        map.put(name, oneIn(50) ? odd() : value.get());
    }

    private Object text(final int depth) {
        if (depth <= 0 || left <= 0 || oneIn(8)) return oneIn(12) ? odd() : word();
        if (oneIn(8)) return texts(depth - 1);
        left--;
        final Map<String, Object> map = new LinkedHashMap<>();
        if (random.nextBoolean()) style(map, depth);
        content(map, depth);
        if (oneIn(12)) content(map, depth);
        put(map, 12, "type", () -> any("text", "translatable", "keybind", "score", "selector", "nbt", "nothing"));
        put(map, 4, "extra", () -> texts(depth - 1));
        if (!map.containsKey("color") && random.nextBoolean()) style(map, depth);
        put(map, 20, any("unknown", "Text", "bold ", ""), this::odd);
        return map;
    }

    private Object texts(final int depth) {
        final List<Object> texts = new ArrayList<>();
        for (int i = random.nextInt(oneIn(6) ? 1 : 2, 4); i > 0; i--) texts.add(text(depth));
        return texts;
    }

    private void content(final Map<String, Object> map, final int depth) {
        switch (any("text", "text", "translate", "translate", "keybind", "score", "selector", "nbt")) {
            case "text" -> map.put("text", oneIn(12) ? texts(depth - 1) : string());
            case "translate" -> {
                map.put("translate", oneIn(3) ? string() : pattern());
                put(map, 5, "fallback", () -> oneIn(3) ? string() : pattern());
                put(map, 2, "with", () -> arguments(depth - 1));
                put(map, 10, "using", () -> oneIn(4) ? string() : arguments(depth - 1));
            }
            case "keybind" -> map.put("keybind", string());
            case "score" -> put(map, 1, "score", () -> {
                final Map<String, Object> score = new LinkedHashMap<>();
                put(score, 1, "name", this::string);
                put(score, 1, "objective", this::string);
                put(score, 3, "value", this::string);
                return score;
            });
            case "selector" -> {
                map.put("selector", string());
                put(map, 3, "separator", () -> text(depth - 1));
            }
            default -> {
                map.put("nbt", string());
                put(map, 3, "interpret", this::bool);
                put(map, 3, "separator", () -> text(depth - 1));
                put(map, 2, "entity", this::string);
                put(map, 3, "block", this::string);
                put(map, 3, "storage", this::identifier);
                put(map, 12, "source", () -> any("entity", "block", "storage", "a"));
            }
        }
    }

    private String pattern() {
        return any("%s", "%s %s", "a %2$s b %1$s c", "%%", "100%", "%d", "%0$s", "%3$s", "%5%", "%-3%|", "%5%|", "%1$5%", "% s", "%s %1$s %s", "%99999999999$s", "%1$d", "%\n", "a%s%s%s%s%sb", "%$s", "§c%s§r!", "%5%%s");
    }

    private Object arguments(final int depth) {
        final List<Object> arguments = new ArrayList<>();
        for (int i = random.nextInt(4); i > 0; i--) arguments.add(oneIn(4) ? any(number(), bool()) : oneIn(20) ? List.of(1, 2) : text(depth));
        return oneIn(15) ? any(new int[]{1, 2, 3}, new long[]{4, 5}, new byte[]{6, -7}) : arguments;
    }

    private Object identifier() {
        return oneIn(6) ? string() : any("a", "minecraft:a", "b:c/d.e", ":x", "a:", "A:b", "a:b:c", "minecraft:air", "air", "minecraft:default", "minecraft:uniform", "stone", "minecraft:stone");
    }

    private void style(final Map<String, Object> map, final int depth) {
        put(map, 3, "color", () -> any("red", "red", "dark_blue", "white", "GOLD", "#ff0000", "#FF00aa", "#1", "#-1", "#+f", "#1234567", "#fffffffff", "#", "reset", "bold", "Red ", "", "§c", 5));
        put(map, 8, "shadow_color", () -> oneIn(3) ? number() : any(List.of(1.0F, 0.5F, 0.25F, 1.0F), List.of(1, 0, 0.1, true), List.of(-1.0, 1e10, 0.999, 2.5), List.of(1L, 0L, 1L, 1L), List.of(1.0F, 1.0F, 1.0F), new int[]{1, 0, 1, 0}, -1));
        for (final String name : new String[]{"obfuscated", "bold", "strikethrough", "underlined", "italic"}) put(map, 6, name, this::bool);
        put(map, 4, (oneIn(20) != isNew) ? "click_event" : "clickEvent", this::click);
        put(map, 2, (oneIn(20) != isNew) ? "hover_event" : "hoverEvent", () -> hover(depth - 1));
        put(map, 8, "insertion", this::string);
        put(map, 8, "font", this::identifier);
    }

    private Object click() {
        final Map<String, Object> event = new LinkedHashMap<>();
        final String action = any("open_url", "open_url", "run_command", "suggest_command", "change_page", "copy_to_clipboard", "open_file", "twitch_user_info", "show_dialog", "custom", "OPEN_URL", "Run_Command", "nothing");
        put(event, 1, "action", () -> action);
        final java.util.function.Supplier<Object> value = () -> switch (action) {
            case "open_url" -> link();
            case "change_page" -> any(1, 5, 0, -3, "5", "+7", "a", "0", "99999999999", new Raw("2.9"));
            default -> string();
        };
        put(event, isNew ? 8 : 1, "value", value);
        put(event, isNew ? 1 : 8, switch (action) {
            case "open_url" -> "url";
            case "change_page" -> "page";
            case "open_file" -> "path";
            case "copy_to_clipboard" -> "value";
            default -> "command";
        }, value);
        return event;
    }

    private String link() {
        if (oneIn(3)) return any("http://a.b/c?d=e#f", "https://a", "ftp://a", "a", "");
        final var link = new StringBuilder(any("http:", "https:", "HTTP:", "file:", "", ":", "1a:", "a+b-c.d:", "a b:"));
        link.append(any("//", "//", "//", "/", ""));
        link.append(any("", "a.b", "a.b:80", "a:b@c", "a_b", "a b", "[::1]", "[1:2:3:4:5:6:7:8]:80", "[1:2:3:4:5:6:1.2.3.4]", "[::1.2.3.256]", "[1::2::3]", "[::1%eth0]", "[::1%]", "x@[::]:", "[12345::]",
            "[::1", "a:99999999999", "[::1]:99999999999", "%41", "%4", "é", "\u00a0", "😀", "[1:2:3:4:5:6:7::]", "[1:2:3:4:5:6:7:8::]", "[::1.2.3]", "[1:2:3:4:5:6:7:8:9]", "[::01.002.0.0003]", "[a::b]c", "[]"));
        link.append(any("", "/", "/a;b/../c", "/a b", "//", "/%zz", "/[a]", "/ä", "/\"")).append(any("", "?", "?a=[b]", "?a b", "?a?b", "?a%20")).append(any("", "", "#", "#a", "#a#b", "#[/?]", "#\u0085"));
        return link.toString();
    }

    private Object uuid() {
        return any("5f3a1b2c-0000-4000-8000-123456789abc", "1-2-3-4-5", "5f3a1b2c0000400080001234567890ab", "a", new int[]{1, -2, 3, 4}, new int[]{1, 2, 3}, List.of(1, 2.5, 3, 4), List.of(1, "2", 3, true), List.of(1, "2", List.of(3), 4),
            List.of("1", "2", "3", "4"), "1234567890-1234567890-1-1-1", "-1-2-3-4-5", "+1-2-3-4-5");
    }

    private Object item(final int depth) {
        if (oneIn(8)) return identifier();
        final Map<String, Object> item = new LinkedHashMap<>();
        put(item, 1, "id", this::identifier);
        put(item, 2, "count", () -> oneIn(3) ? any(number(), bool()) : any(1, 2, 99));
        put(item, isOld || !isNew && oneIn(2) ? 1 : 6, "tag", () -> oneIn(10) ? string() : snbt(some(depth, true)));
        put(item, 2, "components", () -> some(depth, true));
        return item;
    }

    private Object entity(final int depth, final boolean isNew) {
        final Map<String, Object> entity = new LinkedHashMap<>();
        put(entity, 1, isNew ? "id" : "type", this::identifier);
        put(entity, 1, isNew ? "uuid" : "id", this::uuid);
        put(entity, 2, "name", () -> text(depth));
        return entity;
    }

    private Object hover(final int depth) {
        final Map<String, Object> event = new LinkedHashMap<>();
        final String action = any("show_text", "show_text", "show_item", "show_item", "show_entity", "show_entity", "show_achievement", "SHOW_TEXT", "Show_Item", "nothing");
        put(event, 1, "action", () -> action);
        final String kind = action.toLowerCase(java.util.Locale.ROOT);
        if (isNew && !oneIn(10)) {
            switch (kind) {
                case "show_item" -> event.putAll(item(depth) instanceof final Map<?, ?> map ? cast(map) : Map.of("id", "a"));
                case "show_entity" -> event.putAll(cast((Map<?, ?>) entity(depth, true)));
                default -> put(event, 1, "value", () -> text(depth));
            }
            return event;
        }
        put(event, isOld ? 10 : 1, "contents", () -> switch (kind) {
            case "show_item" -> item(depth);
            case "show_entity" -> entity(depth, false);
            default -> text(depth);
        });
        put(event, isOld ? 1 : 10, "value", () -> {
            final Object value = switch (kind) {
                case "show_item" -> {
                    final Map<String, Object> item = new LinkedHashMap<>();
                    put(item, 1, "id", this::identifier);
                    put(item, 2, any("Count", "Count", "count"), () -> any((byte) 1, (byte) 64, (byte) 0, 5, (short) 3));
                    put(item, 2, "tag", () -> some(depth, true));
                    put(item, 4, "components", () -> some(depth, true));
                    yield snbt(item);
                }
                case "show_entity" -> {
                    final Map<String, Object> entity = new LinkedHashMap<>();
                    put(entity, 1, "type", this::identifier);
                    put(entity, 1, "id", () -> oneIn(5) ? uuid() : "5f3a1b2c-0000-4000-8000-123456789abc");
                    put(entity, 1, "name", () -> json(text(depth)));
                    yield snbt(entity);
                }
                default -> text(depth);
            };
            return value instanceof final String text ? spread(text) : value;
        });
        return event;
    }

    /** The text is what is in all of these */
    private Object spread(final String text) {
        if (text.isEmpty() || !oneIn(6)) return text;
        final int half = text.length() / 2;
        final Map<String, Object> first = new LinkedHashMap<>(Map.of("text", text.substring(0, half)));
        first.put("extra", new ArrayList<>(List.of(any(text.substring(half), map("translate", "%s", "with", List.of(text.substring(half)))))));
        return first;
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> cast(final Map<?, ?> map) {
        return (Map<String, Object>) map;
    }

    /** Whatever can be in the components of an item */
    private Object some(final int depth, final boolean isMap) {
        if (isMap || depth > 0 && oneIn(3)) {
            final Map<String, Object> map = new LinkedHashMap<>();
            for (int i = random.nextInt(5); i > 0; i--) {
                map.put(any("a", "b", "minecraft:lore", "damage", "Unbreakable", "", "with space", "é", "Aa", "BB", "c", "d1", "zz-9", "\"", "'\""), some(depth - 1, false));
            }
            return map;
        }
        if (depth > -1 && oneIn(3)) {
            final Object first = some(depth - 1, false);
            final List<Object> list = new ArrayList<>();
            final boolean isSame = random.nextBoolean();
            for (int i = random.nextInt(4); i > 0; i--) list.add(isSame ? first : oneIn(3) ? new LinkedHashMap<>(Map.of("", 1)) : some(depth - 1, false));
            return list;
        }
        return any(number(), number(), bool(), word(), word(), new int[]{1, 2}, new long[]{3}, new byte[]{4, -5}, oneIn(6) ? null : "x");
    }

    private Tag tag(final Object value) {
        return switch (value) {
            case null -> new CompoundTag();
            case final String it -> new StringTag(it);
            case final Raw it -> new DoubleTag(Double.parseDouble(it.json));
            case final Boolean it -> new ByteTag(it);
            case final Byte it -> new ByteTag(it);
            case final Short it -> new ShortTag(it);
            case final Integer it -> new IntTag(it);
            case final Long it -> new LongTag(it);
            case final Float it -> new FloatTag(it);
            case final Double it -> new DoubleTag(it);
            case final int[] it -> new IntArrayTag(it);
            case final long[] it -> new LongArrayTag(it);
            case final byte[] it -> new ByteArrayTag(it);
            case final List<?> it -> {
                final List<Tag> tags = new ArrayList<>();
                for (final Object one : it) {
                    final Tag tag = tag(one);
                    // Java can't write a list of these that it has not read
                    tags.add(tag instanceof MixedListTag ? new StringTag("mixed") : tag);
                }
                yield ListTag.of(tags);
            }
            case final Map<?, ?> it -> {
                final var tag = new CompoundTag();
                it.forEach((name, one) -> tag.put((String) name, tag(one)));
                yield tag;
            }
            default -> throw new IllegalArgumentException(value.toString());
        };
    }

    private String json(final Object value) {
        final var out = new StringBuilder();
        json(value, out, oneIn(6) ? 6 : 1000);
        if (oneIn(20)) {
            final int at = random.nextInt(out.length() + 1);
            out.replace(at, Math.min(out.length(), at + random.nextInt(2)), any("", "", "\\", "\"", "'", "{", "}", "[", "]", ",", ":", " ", "a", "#", "\\u12", "\\x", "/**/"));
        }
        return out.toString();
    }

    /** One in so many has something that only Gson takes */
    private void json(final Object value, final StringBuilder out, final int often) {
        if (oneIn(often)) out.append(any(" ", "\n", "/* a */", "\t"));
        switch (value) {
            case null -> out.append(oneIn(often) ? "NULL" : "null");
            case final String it -> {
                if (oneIn(often) && it.matches("[a-z]+")) {
                    out.append(it);
                    return;
                }
                final char quote = oneIn(often) ? '\'' : '"';
                out.append(quote);
                for (final char c : it.toCharArray()) {
                    if (c == quote || c == '\\') out.append('\\').append(c);
                    else if (oneIn(often) || c < ' ' && !oneIn(8)) out.append(String.format("\\u%04x", (int) c));
                    else out.append(c);
                }
                out.append(quote);
            }
            case final Raw it -> out.append(it.json);
            case final int[] it -> json(java.util.Arrays.stream(it).boxed().toList(), out, often);
            case final long[] it -> json(java.util.Arrays.stream(it).boxed().toList(), out, often);
            case final byte[] it -> json(List.of(it[0], it[1]), out, often);
            case final List<?> it -> {
                out.append('[');
                for (int i = 0; i < it.size(); i++) {
                    if (i > 0) out.append(oneIn(often) ? ';' : ',');
                    json(it.get(i), out, often);
                }
                out.append(']');
            }
            case final Map<?, ?> it -> {
                out.append('{');
                boolean isFirst = true;
                for (final var entry : it.entrySet()) {
                    if (!isFirst) out.append(oneIn(often) ? ';' : ',');
                    isFirst = false;
                    json(entry.getKey(), out, often);
                    out.append(oneIn(often) ? '=' : ':');
                    json(entry.getValue(), out, often);
                }
                out.append('}');
            }
            default -> out.append(value);
        }
    }

    private String snbt(final Object value) {
        final var out = new StringBuilder();
        snbt(value, out);
        if (oneIn(25)) {
            final int at = random.nextInt(out.length() + 1);
            out.replace(at, Math.min(out.length(), at + random.nextInt(2)), any("", "", "\\", "\"", "'", "{", "}", "[", "]", ",", ":", " ", "a", ";", "§"));
        }
        return out.toString();
    }

    private void snbt(final Object value, final StringBuilder out) {
        if (oneIn(20)) out.append(any(" ", "\n", "\u2003", "\u00a0", "\u205f", "\u3000"));
        switch (value) {
            case null -> out.append("null");
            case final String it -> {
                if (oneIn(4) && it.matches("[a-zA-Z0-9._+-]+")) {
                    out.append(it);
                    return;
                }
                final char quote = oneIn(4) ? '\'' : '"';
                out.append(quote).append(it.replace("\\", "\\\\").replace(quote + "", "\\" + quote)).append(quote);
            }
            case final Raw it -> out.append(it.json);
            case final Boolean it -> out.append(oneIn(2) ? it : it ? "1b" : "0B");
            case final Byte it -> out.append(it).append(any("b", "B"));
            case final Short it -> out.append(it).append(any("s", "S"));
            case final Long it -> out.append(it).append(any("l", "L", ""));
            case final Float it -> out.append(it).append(any("f", "F"));
            case final Double it -> out.append(it).append(any("d", "D", ""));
            case final Integer it -> out.append(oneIn(12) ? any("007", "+7", "7b", "300b", "7.", ".5", ".", "5.f", "1e5", "1.0e-3d", "-", "2147483648", "TRUE") : it);
            case final int[] it -> array("[I;", it.length, i -> it[i] + "", out);
            case final long[] it -> array("[L;", it.length, i -> it[i] + "L", out);
            case final byte[] it -> array("[B;", it.length, i -> it[i] + "b", out);
            case final List<?> it -> {
                out.append('[');
                for (int i = 0; i < it.size(); i++) {
                    if (i > 0) out.append(',');
                    snbt(it.get(i), out);
                }
                out.append(oneIn(12) ? ",]" : "]");
            }
            case final Map<?, ?> it -> {
                out.append('{');
                boolean isFirst = true;
                for (final var entry : it.entrySet()) {
                    if (!isFirst) out.append(',');
                    isFirst = false;
                    final String name = (String) entry.getKey();
                    if (name.matches("[a-zA-Z0-9._+-]+") && !oneIn(6)) out.append(name);
                    else snbt(name, out);
                    out.append(':');
                    snbt(entry.getValue(), out);
                }
                out.append(oneIn(12) ? ",}" : "}");
            }
            default -> throw new IllegalArgumentException(value.toString());
        }
    }

    private void array(final String start, final int length, final java.util.function.IntFunction<String> number, final StringBuilder out) {
        out.append(start);
        for (int i = 0; i < length; i++) out.append(i > 0 ? "," : "").append(oneIn(12) ? any("1", "a", "{}") : number.apply(i));
        out.append(']');
    }

    /** {@code Texts <folder for Via> <file> <effort>}, only these */
    public static void main(final String[] args) throws Exception {
        ViaHost.start(new java.io.File(args[0]));
        write(Path.of(args[1]), Integer.parseInt(args[2]));
        System.exit(0);
    }
}
