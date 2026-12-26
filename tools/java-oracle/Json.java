import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.NumberTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import java.util.Map;
import java.util.random.RandomGenerator;

/** JSON written in all the ways that Gson accepts, and in some that it doesn't */
final class Json {
    private static final String[] WORDS = {"a", "null", "NuLL", "true", "FALSE", "truely", "0", "-0", "7", "-12", "01", "1.", "1.50", "-2e5", "3E+07", "1e", "+1",
        "9223372036854775807", "9223372036854775808", "-9223372036854775808", "12345678901234567890.5", "NaN", "-Infinity", "0x1f", "it's", "a\"b", "é", "😀", "1é",
        "9".repeat(1023), "9".repeat(1024), "\uFEFF"};
    private static final String[] PARTS = {"a", "b ", "<&='>", "é", "ß😀", "\\n", "\\t\\b\\f\\r", "\\u00e9", "\\ud83d\\ude00", "\\ud83d", "\\uDE00", "\\\"", "\\'", "\\/", "\\\\",
        "\\\n", "\n", "\t", "\u0001", "\u007f", "\u2028", "\\u2029", "\\u0000", "\u0000", "/* no comment */", "#", "{", "]", "'", "\""};
    private static final String[] SPACES = {" ", "\n", "\t", "\r\n", "/* a, * / ] */", "/**/", "// b }\n", "# c \" \r"};
    private static final String[] MISTAKES = {"", "", "\\", "\"", "'", "/", "*/", "/*", "//", "#", ",", ";", ":", "=", ">", "[", "]", "{", "}", " ", "\f", "\u00a0", "\\x", "\\u12", "null", "a", "\uFEFF",
        ")]}'\n"};
    private final RandomGenerator random;
    private final StringBuilder out = new StringBuilder();

    Json(final RandomGenerator random) {
        this.random = random;
    }

    private boolean oneIn(final int count) {
        return random.nextInt(count) == 0;
    }

    private <T> T any(final T[] all) {
        return all[random.nextInt(all.length)];
    }

    /** Anything, often with a mistake */
    String any() {
        if (oneIn(8)) out.append(any(new String[]{"\uFEFF", "\uFEFF\uFEFF", ")]}'\n", " )]}'\n", "\uFEFF)]}'\n", ")]}'"}));
        if (oneIn(30)) {
            final int depth = random.nextInt(253, 258);
            out.append("[".repeat(depth - 1)).append(random.nextBoolean() ? "{a:1}" : "[]").append("]".repeat(depth - 1));
        } else if (!oneIn(12)) value(random.nextInt(4));
        space(4);
        if (oneIn(3)) {
            for (int i = random.nextInt(1, 3); i > 0; i--) {
                final int at = random.nextInt(out.length() + 1);
                out.replace(at, Math.min(out.length(), at + random.nextInt(2)), any(MISTAKES));
            }
        }
        // More than a buffer of Gson, so that its borders are somewhere else
        if (oneIn(8)) out.insert(0, " ".repeat(random.nextInt(1000, 1030)));
        return out.toString();
    }

    /** A text to show, as a server could have sent it */
    String of(final Tag tag) {
        tag(tag);
        return out.toString();
    }

    /** What a server says about itself */
    String status(final Tag description, final int protocol) {
        final String[] numbers = {"0", "1", "-1", "47", "true", "null", "'+0'", "\"12\"", "'x'", "[" + protocol + "]", "[]", "[1, 2]", "{}", "1e2", "0.9", "-0", "-0.0", protocol + ".75",
            protocol + "00e-2", "1e64", "1e65", "1e9999", "1e10000", "1e-9999", "1.5e-9999", "18446744073709551616", "-18446744073709551617.5", "4294967296", "-" + ((1L << 32) - protocol) + ".5", (protocol + (1L << 32)) + "",
            "123456789012345678901234567890e-10", "1e99999999999"};
        out.append("{\"description\":");
        tag(description);
        separator();
        final String version = oneIn(3) ? any(numbers) : String.valueOf(protocol);
        if (!oneIn(8)) out.append("\"version\":").append(oneIn(12) ? any(WORDS) : oneIn(8) ? "{name: \"<x>\"}" : "{\"name\":\"1.x\",\"protocol\":" + version + ",\"other\":[null,{}]}").append(',');
        out.append("\"players\":{\"max\":20,\"online\":").append(any(WORDS)).append("},\"favicon\":\"data:image/png;base64,iVBORw0KGgo=\",nothing:").append(oneIn(2) ? "null}" : "'&'}");
        return out.toString();
    }

    private void space(final int often) {
        while (oneIn(often)) out.append(any(SPACES));
    }

    private void separator() {
        space(8);
        out.append(oneIn(8) ? ';' : ',');
    }

    private void colon() {
        space(8);
        out.append(oneIn(8) ? "=" : oneIn(8) ? "=>" : ":");
    }

    private void value(final int depth) {
        space(6);
        if (depth == 0) {
            if (random.nextBoolean()) out.append(any(WORDS));
            else quoted(null);
        } else if (random.nextBoolean()) {
            out.append('[');
            for (int i = random.nextInt(4); i > 0; i--) {
                if (!oneIn(8)) value(random.nextInt(depth));
                if (i > 1 || oneIn(8)) separator();
            }
            space(6);
            out.append(']');
        } else {
            out.append('{');
            for (int i = random.nextInt(5); i > 0; i--) {
                space(6);
                if (oneIn(3)) out.append(any(WORDS));
                else if (random.nextBoolean()) out.append(any(new String[]{"\"a\"", "'b'", "c", "a", "\"\\u0061\"", "\"\\ud83d\"", "\"?\""}));
                else quoted(null);
                colon();
                value(random.nextInt(depth));
                if (i > 1) separator();
            }
            space(6);
            out.append('}');
        }
    }

    private void quoted(final String text) {
        final char quote = oneIn(4) ? '\'' : '"';
        out.append(quote);
        if (text != null) out.append(text.replace("\\", "\\\\").replace(String.valueOf(quote), "\\" + quote));
        else for (int i = random.nextInt(4); i > 0; i--) {
            final String part = any(PARTS);
            if (!part.equals(String.valueOf(quote))) out.append(part);
        }
        out.append(quote);
    }

    private void tag(final Tag tag) {
        space(40);
        switch (tag) {
            case final StringTag it when !it.getValue().isEmpty() && it.getValue().chars().allMatch(Character::isLetterOrDigit) && oneIn(8) -> out.append(it.getValue());
            case final StringTag it -> quoted(it.getValue());
            case final NumberTag it -> out.append(it.getValue());
            case final ListTag<?> it -> {
                out.append('[');
                for (int i = 0; i < it.size(); i++) {
                    if (i > 0) separator();
                    tag(it.get(i));
                }
                out.append(']');
            }
            case final CompoundTag it -> {
                out.append('{');
                boolean isFirst = true;
                for (final Map.Entry<String, Tag> entry : it.entrySet()) {
                    if (!isFirst) separator();
                    isFirst = false;
                    if (oneIn(8) && entry.getKey().matches("[a-z_]+")) out.append(entry.getKey());
                    else quoted(entry.getKey());
                    colon();
                    // What should be a text can be a number, and Gson makes a text of it
                    if (oneIn(entry.getKey().equals("id") ? 4 : 20)) out.append(any(new String[]{"5", "true", "null", "[]", "{}", "zombie"}));
                    else tag(entry.getValue());
                }
                out.append('}');
            }
            default -> out.append("null");
        }
    }
}
