import com.viaversion.nbt.tag.ByteArrayTag;
import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.FloatTag;
import com.viaversion.nbt.tag.IntArrayTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.LongArrayTag;
import com.viaversion.nbt.tag.LongTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.minecraft.RegistryEntry;
import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;
import java.util.random.RandomGenerator;

/**
 * Dialogs that a client could show, of all kinds, with texts of all kinds. Almost all of them are valid, so that a player can click on
 * what is in them. {@link Tags} makes those that aren't.
 */
final class Dialogs {
    /** In the registry, some have a namespace */
    private static final int REGISTERED = 6;
    private final RandomGenerator random;
    private final Tags tags;

    Dialogs(final RandomGenerator random, final Tags tags) {
        this.random = random;
        this.tags = tags;
    }

    private boolean oneIn(final int times) {
        return random.nextInt(times) == 0;
    }

    @SafeVarargs
    private <T> T any(final T... all) {
        return all[random.nextInt(all.length)];
    }

    private static CompoundTag compound(final Object... entries) {
        final var tag = new CompoundTag();
        for (int i = 0; i < entries.length; i += 2) {
            final Object value = entries[i + 1];
            tag.put((String) entries[i], switch (value) {
                case final String it -> new StringTag(it);
                case final Integer it -> new IntTag(it);
                case final Float it -> new FloatTag(it);
                case final Boolean it -> new ByteTag(it);
                default -> (Tag) value;
            });
        }
        return tag;
    }

    /** From none to so many */
    private ListTag<?> list(final int from, final int to, final Supplier<? extends Tag> of) {
        final List<Tag> all = new ArrayList<>();
        for (int i = random.nextInt(from, to + 1); i > 0; i--) {
            final Tag tag = of.get();
            // Java can't write a list of these that it has not read
            all.add(tag instanceof com.viaversion.nbt.tag.MixedListTag ? new StringTag("mixed") : tag);
        }
        return ListTag.of(all);
    }

    private String named(final String name) {
        return (oneIn(3) ? "minecraft:" : "") + name;
    }

    private String words() {
        return any("a", "Hello", "two\nlines", "\n", "a\n\nb\n", "", "ä€😀", "§cred", "%s");
    }

    Tag text(final int depth) {
        if (depth <= 0 || oneIn(4)) return oneIn(60) ? new IntTag(3) : new StringTag(words());
        if (oneIn(8)) return list(oneIn(10) ? 0 : 1, 3, () -> text(depth - 1));
        // Lists of numbers aren't texts, but they are lists
        if (oneIn(60)) return any(new ByteArrayTag(new byte[]{1}), new LongArrayTag(new long[]{1}), new IntArrayTag(new int[0]), new FloatTag(1));
        final CompoundTag tag = switch (random.nextInt(9)) {
            case 0, 1 -> {
                final var translation = compound("translate", any("gui.done", "a.b", "mco.a", words()));
                if (oneIn(3)) translation.put("fallback", oneIn(6) ? new IntTag(1) : new StringTag(words()));
                if (oneIn(2)) translation.put("with", list(0, 3, () -> switch (random.nextInt(6)) {
                    case 0 -> new IntTag(random.nextInt(100));
                    case 1 -> new ByteTag(true);
                    case 2 -> new LongTag(1L << 40);
                    case 3 -> new FloatTag(0.5F);
                    default -> text(depth - 1);
                }));
                yield translation;
            }
            case 2 -> compound("keybind", any("key.jump", words()));
            case 3 -> compound("score", oneIn(12) ? new StringTag("a") : compound("name", "a", oneIn(12) ? "b" : "objective", "b"));
            case 4 -> {
                final var selector = compound("selector", "@a");
                if (oneIn(2)) selector.put("separator", text(depth - 1));
                yield selector;
            }
            case 5 -> {
                final var nbt = compound("nbt", "a.b");
                if (oneIn(2)) nbt.put("interpret", new ByteTag(oneIn(2)));
                if (oneIn(2)) nbt.put("separator", text(depth - 1));
                final String source = any("entity", "block", "storage");
                nbt.putString(source, source.equals("storage") ? identifier() : "@s");
                if (oneIn(4)) nbt.putString("source", oneIn(4) ? "a" : source);
                yield nbt;
            }
            default -> compound("text", words());
        };
        if (oneIn(8)) tag.putString("type", any("text", "text", "translatable", "nbt", "selector", "keybind", "score", "object"));
        final boolean hasAll = oneIn(40);
        if (hasAll || oneIn(3)) tag.put("extra", list(oneIn(20) ? 0 : 1, 3, () -> text(depth - 1)));
        style(tag, depth, hasAll);
        return tag;
    }

    private String identifier() {
        return any("a", "test:b", "minecraft:c/d", "minecraft:default", oneIn(4) ? "A B" : "e");
    }

    private void style(final CompoundTag tag, final int depth, final boolean hasAll) {
        if (hasAll || oneIn(3)) tag.putString("color", any("red", "white", "dark_purple", "gold", "#12aBcD", "#1", oneIn(4) ? "no" : "blue", oneIn(4) ? "#1234567" : "gray"));
        if (hasAll || oneIn(12)) {
            final Supplier<Tag> part = () -> new FloatTag(random.nextInt(5) / 4F);
            tag.put("shadow_color", oneIn(2) ? new IntTag(random.nextInt()) : list(4, oneIn(8) ? 5 : 4, part));
        }
        for (final String flag : new String[]{"bold", "italic", "underlined", "strikethrough", "obfuscated"}) {
            if (hasAll || oneIn(7)) tag.put(flag, oneIn(30) ? new StringTag("true") : oneIn(8) ? new IntTag(1) : new ByteTag(oneIn(2)));
        }
        if (hasAll || oneIn(12)) tag.putString("insertion", words());
        if (hasAll || oneIn(12)) tag.putString("font", identifier());
        if (hasAll || oneIn(6)) {
            // Java makes no text of one that opens a dialog
            tag.put("click_event", oneIn(6) ? event(depth - 1, false) : event(any("open_url", "open_url", "run_command", "suggest_command", "change_page", "copy_to_clipboard"), 0, false));
        }
        if (hasAll || oneIn(6)) tag.put("hover_event", switch (random.nextInt(3)) {
            case 0 -> compound("action", oneIn(15) ? "show" : "show_text", "value", text(depth - 1));
            case 1 -> {
                final var item = compound("action", "show_item", "id", named(any("stone", "music_disc_tears", "dried_ghast", "A")));
                if (oneIn(2)) item.putInt("count", oneIn(12) ? 100 : random.nextInt(1, 100));
                // The only part of a text that stays the same object when it is taken apart, with a click that is remembered once
                if (!oneIn(3)) item.put("components", compound("minecraft:damage", 3, "minecraft:item_name", oneIn(2) ? text(depth - 1)
                    : compound("text", "a", "click_event", compound("action", "custom", "id", "test:a")), oneIn(3) ? "minecraft:lock" : "lock", 1, "!minecraft:lock", 2));
                yield item;
            }
            default -> {
                final var entity = compound("action", "show_entity", "id", named(any("cow", "happy_ghast")), "uuid",
                    oneIn(2) ? new IntArrayTag(new int[]{1, -2, 3, oneIn(5) ? 0 : 4}) : oneIn(3) ? ListTag.of(List.of(new IntTag(1), new IntTag(2), new IntTag(3), new IntTag(4)))
                        : new StringTag(any("00000001-0002-0003-0004-000000000005", "1-2-3-4-5", oneIn(3) ? "a" : "ffffffff-ffff-ffff-ffff-ffffffffffff")));
                if (oneIn(2)) entity.put("name", text(depth - 1));
                yield entity;
            }
        });
    }

    /** What a click does. In an action of a button it is called type. */
    private CompoundTag event(final int depth, final boolean isAction) {
        final String kind = any("open_url", "run_command", "suggest_command", "change_page", "copy_to_clipboard", "show_dialog", "custom", "show_dialog", "custom");
        return event(kind, depth, isAction);
    }

    private CompoundTag event(final String kind, final int depth, final boolean isAction) {
        final var event = compound(isAction ? "type" : "action", isAction || oneIn(8) ? named(kind) : kind);
        switch (kind) {
            case "open_url" -> event.putString("url", any("https://a.b/c?d=e#f", "http://localhost", "https://[::1]/%20", "https://a@b.c:80/", "http://a.b:", "HTTPS:a", "https://a_b", oneIn(3) ? any("ftp://a", "https://a b", "http:", "https://a.b/%2", "a") : "http:a#b", "https://a<b@c", "http://a:99999999999"));
            case "run_command", "suggest_command" -> event.putString("command", any("/a b", "a", "//a", oneIn(5) ? "§a" : ""));
            case "change_page" -> event.put("page", oneIn(8) ? new StringTag("1") : new IntTag(random.nextInt(oneIn(6) ? 0 : 1, 9)));
            case "copy_to_clipboard" -> event.putString("value", words());
            case "show_dialog" -> event.put("dialog", oneIn(3) ? new StringTag(registered()) : dialog(depth - 1));
            default -> {
                event.putString("id", named(any("a", "b/c")));
                if (oneIn(2)) event.put("payload", oneIn(4) ? new StringTag("a") : compound("a", 1));
            }
        }
        if (oneIn(30)) event.remove(any("url", "command", "dialog", "id", "value"));
        return event;
    }

    private String registered() {
        final int id = random.nextInt(oneIn(20) ? REGISTERED + 1 : REGISTERED);
        return (id % 2 == 0 ? any("test:", "test:") : any("minecraft:", "", ":")) + "entry_" + id;
    }

    /** What stands for what was entered */
    private String template() {
        return any("give $(a) b", "$(a)", "$(b)$(a)", "/say $(a) $(b) $(c) $5", "$(missing)a", "x$$(c)", "$()", oneIn(3) ? "none" : "$(a)", oneIn(5) ? "$(a" : "$(b)", oneIn(5) ? "$(a b)" : "$(c)");
    }

    private CompoundTag button(final int depth) {
        final var button = new CompoundTag();
        if (!oneIn(25)) button.put("label", text(1));
        if (oneIn(3)) button.put("tooltip", text(1));
        if (oneIn(8)) button.putInt("width", oneIn(8) ? 2000 : 100);
        if (oneIn(5)) return button;
        button.put("action", switch (random.nextInt(4)) {
            case 0 -> compound("type", named("dynamic/run_command"), "template", template());
            case 1 -> {
                final var action = compound("type", named("dynamic/custom"));
                if (!oneIn(12)) action.putString("id", "test:a");
                if (oneIn(2)) action.put("additions", compound("a", "b", "z", 1));
                yield action;
            }
            default -> oneIn(25) ? compound("type", "unknown") : event(depth, true);
        });
        if (oneIn(40)) button.getCompoundTag("action").remove("type");
        return button;
    }

    private CompoundTag body() {
        final CompoundTag body;
        if (oneIn(2)) {
            body = compound("type", named("plain_message"));
            if (!oneIn(25)) body.put("contents", text(2));
            if (oneIn(6)) body.putInt("width", 100);
            return body;
        }
        final var item = compound("id", oneIn(12) ? "a" : named(any("stone", "music_disc_tears", "dried_ghast", "blue_harness", "air")));
        if (oneIn(3)) item.putInt("count", random.nextInt(oneIn(6) ? 0 : 1, 65));
        body = compound("type", named("item"), "item", item);
        if (oneIn(2)) body.put("description", compound(oneIn(25) ? "a" : "contents", text(2)));
        if (oneIn(3)) body.putBoolean("show_tooltip", oneIn(2));
        if (oneIn(8)) body.putInt(any("width", "height"), any(1, 256, oneIn(4) ? 257 : 16, oneIn(4) ? 0 : 16));
        return body;
    }

    /** A text with a click deep inside of it, that must be the same one when it is shown again */
    private CompoundTag remembered() {
        final var click = compound("text", "a", "click_event", compound("action", "custom", "id", "test:a"));
        return compound("text", any("a", "a\nb"), "hover_event", compound("action", "show_item", "id", "stone", "components", compound("item_name", click)));
    }

    private CompoundTag input() {
        final var input = new CompoundTag();
        if (!oneIn(25)) input.putString("key", any("a", "b", "c", "a", "key_1"));
        if (!oneIn(25)) input.put("label", oneIn(4) ? remembered() : text(2));
        if (oneIn(4)) input.putBoolean("label_visible", oneIn(2));
        final String type = any("boolean", "number_range", "single_option", oneIn(12) ? "unknown" : "text");
        input.putString("type", named(type));
        switch (type) {
            case "boolean" -> {
                if (oneIn(2)) input.putBoolean("initial", oneIn(2));
                if (oneIn(2)) input.putString("on_true", "yes");
                if (oneIn(2)) input.putString("on_false", "no");
            }
            case "number_range" -> {
                final float start = any(0F, -1.5F, 1F, 1e-5F, 100F, Float.NaN), end = any(1F, 10F, 99.9F, 2e8F, -3F, Float.POSITIVE_INFINITY);
                input.putFloat("start", start);
                input.putFloat("end", end);
                if (oneIn(2)) input.putFloat("initial", any(start, end, 0.1F, 5F));
                if (oneIn(2)) input.putFloat("step", any(1F, 0.1F, 0.25F, 3e7F, 1e-4F, oneIn(5) ? -1F : 0F));
                if (oneIn(3)) input.putString("label_format", any("a.b", "options.percent_value"));
            }
            case "single_option" -> {
                input.put("options", list(oneIn(20) ? 0 : 1, 4, () -> {
                    final var option = new CompoundTag();
                    if (!oneIn(20)) option.putString("id", any("x", "y", "z"));
                    if (oneIn(2)) option.put("display", text(1));
                    if (oneIn(5)) option.putBoolean("initial", true);
                    return option;
                }));
            }
            default -> {
                if (oneIn(2)) input.putString("initial", any("text", "a b", "ä€😀"));
                if (oneIn(2)) input.putInt("max_length", any(1, 2, 5, 100, oneIn(4) ? 0 : 32));
                if (oneIn(3)) input.put("multiline", oneIn(2) ? compound("max_lines", 3) : list(0, 2, () -> oneIn(3) ? new CompoundTag() : compound("max_lines", oneIn(8) ? 0 : 2)));
            }
        }
        return input;
    }

    /** Buttons that take what is in the inputs with them, which random ones seldom do */
    private void form(final CompoundTag dialog, final String... buttons) {
        dialog.remove("body");
        dialog.put("inputs", list(1, 5, this::input));
        for (final String name : buttons) {
            final var action = oneIn(3)
                ? compound("type", named("dynamic/custom"), "id", "test:a", "additions", compound("a", "b", "z", 1))
                : compound("type", named("dynamic/run_command"), "template", any("say $(a)", "$(a) $(b)$(c)", "$(b)", "$(key_1)$(a)"));
            dialog.put(name, compound("label", text(1), "action", action));
        }
    }

    CompoundTag dialog(final int depth) {
        final String type = depth > 0 ? any("notice", "server_links", "dialog_list", "multi_action", "confirmation") : any("notice", "confirmation");
        final var dialog = compound("type", named(type));
        if (!oneIn(25)) dialog.put("title", text(2));
        if (oneIn(3)) dialog.put("external_title", text(1));
        if (oneIn(3)) dialog.putBoolean("can_close_with_escape", oneIn(2));
        if (oneIn(8)) dialog.putBoolean("pause", oneIn(2));
        if (oneIn(80)) dialog.putString("type", "unknown");
        if (oneIn(80)) dialog.put("body", compound("type", "unknown"));
        if (!oneIn(3)) dialog.putString("after_action", any("close", "none", "none", "wait_for_response", "wait_for_response", oneIn(8) ? "a" : "none"));
        final boolean isLong = oneIn(5);
        if (oneIn(2)) dialog.put("body", oneIn(3) ? body() : list(0, isLong ? 12 : 3, this::body));
        if (oneIn(2)) dialog.put("inputs", list(0, isLong ? 14 : 4, this::input));
        switch (type) {
            case "notice" -> {
                if (oneIn(2)) dialog.put("action", button(depth));
            }
            case "confirmation" -> {
                dialog.put("yes", button(depth));
                dialog.put("no", button(depth));
            }
            case "multi_action" -> dialog.put("actions", list(oneIn(25) ? 0 : 1, isLong ? 25 : 4, () -> button(depth)));
            case "dialog_list" -> dialog.put("dialogs", switch (random.nextInt(5)) {
                case 0 -> dialog(depth - 1);
                case 1 -> new StringTag(registered());
                case 2 -> new StringTag("#" + any("test:some", "minecraft:some", "some", oneIn(4) ? "none" : "some"));
                case 3 -> list(0, 3, () -> new StringTag(oneIn(6) ? "#some" : registered()));
                default -> list(0, isLong ? 5 : 3, () -> dialog(depth - 1));
            });
            default -> {
            }
        }
        if ((type.equals("notice") || type.equals("confirmation")) && !oneIn(3)) form(dialog, type.equals("notice") ? new String[]{"action"} : new String[]{"yes", "no"});
        if (!type.equals("notice") && !type.equals("confirmation")) {
            if (oneIn(2)) dialog.put("exit_action", button(depth));
            if (oneIn(8)) dialog.putInt("columns", oneIn(8) ? 0 : 1);
        }
        return dialog;
    }

    /** Those that others ask for by name. Some list each other. */
    RegistryEntry[] registry() {
        final var entries = new RegistryEntry[REGISTERED];
        for (int i = 0; i < REGISTERED; i++) {
            final String name = (i % 2 == 0 ? "test:" : any("minecraft:", "")) + "entry_" + i;
            entries[i] = new RegistryEntry(name, oneIn(30) ? null : oneIn(30) ? new StringTag("a") : dialog(oneIn(2) ? 1 : 0));
        }
        return entries;
    }

    /** {@code UPDATE_TAGS} */
    void tags(final ByteBuf packet) {
        final boolean hasOthers = oneIn(2);
        Types.VAR_INT.writePrimitive(packet, hasOthers ? 2 : 1);
        if (hasOthers) {
            Types.STRING.write(packet, "minecraft:item");
            Types.VAR_INT.writePrimitive(packet, 1);
            Types.STRING.write(packet, "test:a");
            Types.VAR_INT_ARRAY_PRIMITIVE.write(packet, new int[]{1, 2, 900});
        }
        Types.STRING.write(packet, any("dialog", "minecraft:dialog"));
        Types.VAR_INT.writePrimitive(packet, 2);
        for (final String name : new String[]{"some", "test:some"}) {
            Types.STRING.write(packet, name);
            Types.VAR_INT_ARRAY_PRIMITIVE.write(packet, random.ints(random.nextInt(4), 0, oneIn(20) ? 20 : REGISTERED).toArray());
        }
    }

    /** {@code SERVER_LINKS} */
    void links(final ByteBuf packet) {
        final int count = random.nextInt(oneIn(4) ? 25 : 5);
        Types.VAR_INT.writePrimitive(packet, count);
        for (int i = 0; i < count; i++) {
            final boolean isKnown = oneIn(2);
            packet.writeBoolean(isKnown);
            if (isKnown) Types.VAR_INT.writePrimitive(packet, random.nextInt(11));
            else Types.TRUSTED_TAG.write(packet, text(2));
            Types.STRING.write(packet, any("https://a.b", "a"));
        }
    }

    /** {@code SHOW_DIALOG} */
    void show(final ByteBuf packet, final boolean isPlaying) {
        if (isPlaying) {
            final int id = oneIn(3) ? random.nextInt(1, oneIn(20) ? REGISTERED + 3 : REGISTERED + 1) : 0;
            Types.VAR_INT.writePrimitive(packet, id);
            if (id != 0) return;
        }
        Types.TRUSTED_COMPOUND_TAG.write(packet, oneIn(20) && tags.any() instanceof final CompoundTag tag ? tag : dialog(2));
    }

    /** {@code SYSTEM_CHAT} with something to click on */
    void chat(final ByteBuf packet) {
        final var text = compound("text", "a", "click_event", event(2, false));
        if (oneIn(3)) text.put("extra", list(1, 2, () -> compound("text", "b", "click_event", event(1, false))));
        Types.TRUSTED_TAG.write(packet, text);
        packet.writeBoolean(false);
    }

    /** What a player writes in an anvil */
    String entered() {
        return any("", "a", "Hello World", "ä€😀ß", "12", "x".repeat(40), "$(a)", "\"\\");
    }
}
