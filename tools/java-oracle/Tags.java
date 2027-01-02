import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.DoubleTag;
import com.viaversion.nbt.tag.FloatTag;
import com.viaversion.nbt.tag.IntArrayTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.LongTag;
import com.viaversion.nbt.tag.MixedListTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viabackwards.api.BackwardsProtocol;
import com.viaversion.viabackwards.api.data.TranslatableMappings;
import com.viaversion.viaversion.api.data.FullMappings;
import com.viaversion.viaversion.api.data.MappingData;
import com.viaversion.viaversion.api.minecraft.RegistryEntry;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.util.SerializerVersion;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;
import java.util.random.RandomGenerator;

/**
 * Tags as a server sends them: texts that show items, dialogs, and entries of registries. Random bytes would never be one.
 *
 * Each part is there or not, names are often those that change in a step, and now and then something has the wrong type.
 */
final class Tags {
    private static final String[] MATERIALS = {"amethyst", "copper", "diamond", "emerald", "gold", "iron", "lapis", "netherite", "quartz", "redstone", "resin", "test"};
    static final List<String> REGISTRIES = List.of("enchantment", "trim_material", "trim_pattern", "jukebox_song", "instrument", "painting_variant",
        "worldgen/biome", "worldgen/block_state_provider", "dimension_type", "timeline", "dialog", "wolf_sound_variant", "block_sound_set",
        "wolf_variant", "frog_variant", "cat_variant", "cow_variant", "pig_variant", "chicken_variant", "zombie_nautilus_variant", "banner_pattern", "test_environment");
    /** How many compounds a tag may have. Without it some would be larger than any packet. */
    private static final int BUDGET = 40;
    private static final String[] VARIANTS = {"cold", "temperate", "warm", "tabby", "black", "red", "siamese", "british_shorthair", "calico", "persian", "ragdoll", "white", "jellie", "all_black"};
    private final RandomGenerator random;
    private int left;
    private final Supplier<Tag> effects = plain("minecraft:freezing", "freezing", "speed", "minecraft:oozing", "wind_charged", "breath_of_the_nautilus", "a");
    private boolean isOld;
    final Names items = new Names(), blocks = new Names(), entities = new Names(), sounds = new Names(), particles = new Names(),
        attributes = new Names(), blockEntities = new Names(), components = new Names(), translations = new Names(), environment = new Names();

    /** What something can be called, and what of it changes */
    static final class Names {
        final List<String> all = new ArrayList<>(), changed = new ArrayList<>();

        void add(final FullMappings mappings) {
            if (mappings == null) return;
            for (int id = 0; id < mappings.size(); id++) {
                final String name = mappings.identifier(id);
                if (name == null) continue;
                all.add(name);
                if (!name.equals(mappings.mappedIdentifier(name))) changed.add(name);
            }
        }
    }

    Tags(final RandomGenerator random, final List<? extends Protocol<?, ?, ?, ?>> protocols) {
        this.random = random;
        for (final var protocol : protocols) {
            final MappingData data = protocol.getMappingData();
            if (data == null) continue;
            items.add(data.getFullItemMappings());
            blocks.add(data.getFullBlockMappings());
            entities.add(data.getEntityMappings());
            sounds.add(data.getFullSoundMappings());
            particles.add(data.getParticleMappings());
            attributes.add(data.getAttributeMappings());
            blockEntities.add(data.getBlockEntityMappings());
            components.add(data.getDataComponentSerializerMappings());
            if (data.changedEnvironmentAttributes() != null) environment.changed.addAll(data.changedEnvironmentAttributes());
            if (data.changedBlocks() != null) data.changedBlocks().forEach(it -> blocks.changed.add(data.getFullBlockMappings().identifier(it)));
            if (protocol instanceof com.viaversion.viaversion.protocols.v1_19_1to1_19_3.Protocol1_19_1To1_19_3) translations.changed.addAll(List.of("commands.locate.poi.invalid",
                "commands.locate.biome.invalid", "multiplayer.disconnect.missing_public_key", "multiplayer.disconnect.invalid_public_key"));
            if (protocol instanceof BackwardsProtocol<?, ?, ?, ?> backwards) translations.changed.addAll(TranslatableMappings.translatablesFor(backwards).keySet());
        }
        environment.all.addAll(List.of("visual/sky_color", "visual/has_sky_occluder", "audio/background_music"));
        // Named in the code of 1.21.2 itself
        translations.all.addAll(List.of("commands.drop.no_loot_table", "commands.advancement.advancementNotFound", "commands.function.success.single",
            "commands.function.success.single.result", "commands.function.success.multiple", "commands.function.success.multiple.result",
            "commands.fillbiome.success", "commands.publish.success"));
        translations.all.addAll(List.of("commands.time.set", "commands.time.query", "chat.type.text", "block.minecraft.stone"));
    }

    /** Items that make up their name since 1.21.2, whatever {@code item_name} says */
    static final String[] OWN_NAMES = {"compass", "minecraft:player_head", "shield", "potion", "splash_potion", "lingering_potion", "tipped_arrow"};

    boolean oneIn(final int times) {
        return random.nextInt(times) == 0;
    }

    @SafeVarargs
    final <T> T any(final T... all) {
        return all[random.nextInt(all.length)];
    }

    private String name(final Names names) {
        final List<String> from = !names.changed.isEmpty() && (names.all.isEmpty() || random.nextBoolean()) ? names.changed : names.all;
        if (from.isEmpty() || oneIn(20)) return any("test:unknown", "unknown", "", ":stone");
        final String name = from.get(random.nextInt(from.size()));
        return name.startsWith("minecraft:") && random.nextBoolean() ? name.substring("minecraft:".length()) : name;
    }

    Supplier<Tag> of(final Names names) {
        return () -> new StringTag(name(names));
    }

    Supplier<Tag> word(final String... words) {
        return () -> new StringTag((oneIn(4) ? "minecraft:" : "") + any(words));
    }

    Supplier<Tag> plain(final String... words) {
        return () -> new StringTag(any(words));
    }

    Tag number() {
        final int number = oneIn(4) ? random.nextInt(-10, 5000) : random.nextInt(0, 70);
        return any(new IntTag(number), new IntTag(number), new IntTag(number), new ByteTag((byte) number), new LongTag(number), new FloatTag(number / 2F), new DoubleTag(number));
    }

    /** Names and what they have. Most are there, and a name after {@code ~} has its namespace or not. */
    CompoundTag compound(final Object... entries) {
        final var tag = new CompoundTag();
        left--;
        for (int i = 0; i < entries.length; i += 2) {
            if (left <= 0 || oneIn(4)) continue;
            put(tag, (String) entries[i], entries[i + 1]);
        }
        return tag;
    }

    @SuppressWarnings("unchecked")
    void put(final CompoundTag tag, final String key, final Object value) {
        final Tag made = oneIn(80) ? any(number(), new StringTag("a"), new CompoundTag(), new ListTag<>(CompoundTag.class)) : ((Supplier<Tag>) value).get();
        if (!key.startsWith("~")) {
            tag.put(key, made);
            return;
        }
        final String name = key.substring(1);
        if (oneIn(30)) tag.put("!minecraft:" + name, new CompoundTag());
        if (oneIn(30)) tag.put("!" + name, new CompoundTag());
        // Java can have a component whose value is null, and only sees it if no other one replaces it (decision 70)
        if (oneIn(15) && !name.endsWith("enchantments")) tag.put(name, ((Supplier<Tag>) value).get());
        tag.put((random.nextBoolean() ? "minecraft:" : "") + name, made);
    }

    /** With a type, without which much would be ignored */
    private CompoundTag typed(final String key, final Supplier<Tag> type, final Object... entries) {
        final CompoundTag tag = compound(entries);
        if (!oneIn(25)) tag.put(key, type.get());
        return tag;
    }

    Supplier<Tag> list(final Supplier<Tag> of) {
        return () -> {
            final List<Tag> tags = new ArrayList<>();
            for (int i = random.nextInt(3); i >= 0 && !oneIn(6); i--) {
                final Tag tag = of.get();
                // Java can't write a list of these that it has not read
                tags.add(tag instanceof MixedListTag ? new StringTag("mixed") : tag);
            }
            return ListTag.of(tags);
        };
    }

    Supplier<Tag> either(final Supplier<Tag> one, final Supplier<Tag> other) {
        return () -> (random.nextBoolean() ? one : other).get();
    }

    private Supplier<Tag> text(final int depth) {
        return () -> text(depth, oneIn(6));
    }

    /** A text as it was sent before 1.20.3 */
    String json() {
        left = BUDGET;
        return new Json(random).of(text(2, false));
    }

    /** Texts have old names in them, and are JSON in some places */
    void before1_21_5() {
        isOld = true;
    }

    private Before1_20_5 before1_20_5;

    /** Items in texts and in blocks have a tag instead of components */
    void before1_20_5(final Before1_20_5 before) {
        before1_20_5 = before;
    }

    private Supplier<CompoundTag> whole;

    /** Items whose components are all right, as one that is wrong is enough for a step to leave them all */
    void wholeItems(final Supplier<CompoundTag> items) {
        whole = items;
    }

    /** Whether there is something left of what a tag can have */
    boolean hasRoom() {
        return left > 0;
    }

    void fill() {
        left = BUDGET;
    }

    static CompoundTag dimension(final int minY, final int height) {
        final var tag = new CompoundTag();
        tag.putInt("height", height);
        tag.putInt("min_y", minY);
        return tag;
    }

    private static final String[] COLORS = {"white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black", "a"};

    /** Whether monsters come at a number, or somewhere between two */
    CompoundTag dimensionWithLight(final int minY, final int height) {
        final var tag = dimension(minY, height);
        if (oneIn(2)) return tag;
        final var light = new CompoundTag();
        light.putString("type", "minecraft:uniform");
        if (!oneIn(4)) light.putInt("min_inclusive", 0);
        if (!oneIn(4)) light.putInt("max_inclusive", 7);
        tag.put("monster_spawn_light_level", oneIn(4) ? new IntTag(7) : light);
        return tag;
    }

    /** With a particle that flies around, which was written in another way before 1.20.5 */
    CompoundTag biomeEffects() {
        left = BUDGET;
        final var options = new CompoundTag();
        options.putString("type", any("minecraft:block", "block_marker", "falling_dust", "item", "dust_color_transition", "minecraft:entity_effect", "ash"));
        final Supplier<Tag> color = either((Supplier<Tag>) this::number, () -> ListTag.of(List.of(new FloatTag(1), new FloatTag(0.5F), new FloatTag(0.25F), new FloatTag(random.nextFloat()))));
        put(options, "block_state", either(plain("minecraft:stone"), () -> compound("Name", plain("minecraft:stone"))));
        put(options, "item", either(plain("minecraft:stone"), () -> compound("id", plain("minecraft:stone"))));
        for (final String name : new String[]{"color", "from_color", "to_color"}) put(options, name, color);
        final var particle = new CompoundTag();
        particle.put("options", options);
        particle.putFloat("probability", 0.5F);
        final var effects = new CompoundTag();
        effects.put("particle", particle);
        return effects;
    }

    /** Names of texts that a step looks for */
    void addTranslations(final List<String> words) {
        words.stream().filter(it -> it.startsWith("filled_map.") && it.length() > "filled_map.".length()).forEach(translations.changed::add);
    }

    String soundName() {
        return name(sounds);
    }

    Tag text(final int depth, final boolean isList) {
        if (left <= 0 || depth <= 0 || oneIn(8)) return new StringTag("text");
        if (isList) return list(text(depth - 1)).get();
        if (isOld && !oneIn(12)) {
            return compound("text", plain("a"), "translate", of(translations), "with", list(text(depth - 1)), "extra", list(text(depth - 1)),
                "hoverEvent", oldHover(depth - 1), "clickEvent", oldClick());
        }
        final var event = typed("action", plain("show_text", "show_entity", "show_item", "show_item"),
            "value", text(depth - 1), "name", text(depth - 1), "components", components(depth - 1));
        if (oneIn(3)) event.put("uuid", new IntArrayTag(new int[]{1, 2, 3, 4}));
        if (!oneIn(12)) event.putString("id", name(random.nextInt(3) == 0 ? entities : items));
        if (oneIn(5)) {
            return compound("type", plain("object", "object", "text"), "sprite", plain("item/a", "minecraft:block/a", "trims/items/a", "a"), "atlas", word("items", "blocks"),
                "player", (Supplier<Tag>) () -> compound("name", plain("a")), "fallback", plain("b"), "extra", list(text(depth - 1)));
        }
        return compound("text", plain("a"), "translate", of(translations), "with", list(text(depth - 1)), "extra", list(text(depth - 1)),
            "hover_event", (Supplier<Tag>) () -> event,
            "click_event", (Supplier<Tag>) () -> typed("action", plain("show_dialog", "show_dialog", "custom", "open_url", "change_page", "run_command", "suggest_command"), "id", plain("test:a"),
                "dialog", dialog(depth - 2), "url", plain("https://example.com"), "page", (Supplier<Tag>) this::number, "command", plain("say a", "/say a")));
    }

    private Supplier<Tag> oldClick() {
        return () -> typed("action", plain("open_url", "open_url", "run_command", "suggest_command", "change_page", "change_page", "copy_to_clipboard", "open_file", "a"), "value",
            plain("https://example.com/a", "http://example.com", "HTTP://a b", "ftp://example.com", "example.com", "/say a", "say \n\u00a7a\u007f", "3", "0", "-1", "+4", "a"));
    }

    private Supplier<Tag> oldHover(final int depth) {
        final Supplier<Tag> id = either(plain("dd12be42-52a9-4a91-a8a1-11c01849e498", "a"), () -> new IntArrayTag(new int[]{1, 2, 3, 4}));
        return () -> {
            final String action = any("show_text", "show_entity", "show_entity", "show_item", "show_item", "show_item", "a");
            final Supplier<Tag> contents = switch (action) {
                case "show_entity" -> () -> typed("type", of(entities), "id", id, "name", text(depth));
                case "show_item" -> () -> oneIn(6) ? new StringTag(name(items)) : before1_20_5 != null ? before1_20_5.shown(depth) : whole != null && !oneIn(4) ? wholeItem(depth) : oldItem(depth).get();
                default -> text(depth);
            };
            final CompoundTag event = new CompoundTag();
            if (!oneIn(25)) event.putString("action", action);
            final Tag made = contents.get();
            if (action.equals("show_text")) event.put(oneIn(2) ? "value" : "contents", made);
            else if (!oneIn(6)) event.put("contents", made);
            else if (made instanceof final CompoundTag tag) event.putString("value", SerializerVersion.V1_20_3.toSNBT(legacy(tag)));
            return event;
        };
    }

    private CompoundTag wholeItem(final int depth) {
        final var made = whole.get();
        return made == null ? (CompoundTag) oldItem(depth).get() : made;
    }

    /** As it was before contents */
    private CompoundTag legacy(final CompoundTag contents) {
        final Tag name = contents.remove("name");
        if (name != null) contents.putString("name", new Json(random).of(name));
        final Tag components = contents.remove("components");
        if (components != null) contents.put("tag", components);
        if (contents.remove("tag") instanceof final StringTag tag && before1_20_5 != null) {
            try {
                contents.put("tag", SerializerVersion.V1_20_3.toTag(tag.getValue()));
            } catch (final RuntimeException ignored) {
                // Not all of them are right
            }
        }
        return contents;
    }

    /** An item in a text, from 1.20.5 to 1.21.4 */
    private Supplier<Tag> oldItem(final int depth) {
        if (depth <= 0) return () -> compound("id", of(items), "count", (Supplier<Tag>) this::number);
        final Supplier<Tag> json = () -> new StringTag(oneIn(12) ? "{" : new Json(random).of(text(depth).get()));
        final Supplier<Tag> levels = () -> compound("minecraft:sharpness", (Supplier<Tag>) this::number, "a", (Supplier<Tag>) this::number);
        final Supplier<Tag> enchantments = either(levels, () -> compound("levels", levels, "show_in_tooltip", bool()));
        final Supplier<Tag> predicate = () -> compound("predicates", list(() -> compound("blocks", of(blocks))), "show_in_tooltip", bool());
        final Object[] all = {
            "~custom_name", json, "~item_name", json, "~lore", list(json),
            "~written_book_content", (Supplier<Tag>) () -> compound("pages", list(() -> compound("raw", json, "filtered", json))),
            "~hide_tooltip", (Supplier<Tag>) CompoundTag::new, "~hide_additional_tooltip", (Supplier<Tag>) CompoundTag::new,
            "~unbreakable", (Supplier<Tag>) () -> compound("show_in_tooltip", bool()), "~can_place_on", predicate, "~can_break", predicate,
            "~dyed_color", (Supplier<Tag>) () -> compound("rgb", (Supplier<Tag>) this::number, "show_in_tooltip", bool()),
            "~attribute_modifiers", (Supplier<Tag>) () -> compound("modifiers", list(() -> compound("type", of(attributes), "amount", (Supplier<Tag>) this::number,
                "id", plain("minecraft:armor.helmet", "effect.speed", "a", "a:b"), "name", plain("Weapon modifier", "a"), "uuid", (Supplier<Tag>) () -> new IntArrayTag(new int[]{oneIn(2) ? 1 : 0, 2, 3, 4}))), "show_in_tooltip", bool()),
            "~trim", (Supplier<Tag>) () -> compound("material", plain("a"), "pattern", plain("b"), "show_in_tooltip", bool()),
            "~enchantments", enchantments, "~stored_enchantments", enchantments,
            "~jukebox_playable", (Supplier<Tag>) () -> compound("song", plain("cat"), "show_in_tooltip", bool()), "~instrument", plain("a"),
            "~container", list(() -> typed("item", oldItem(depth - 1), "slot", (Supplier<Tag>) this::number)),
            "~food", (Supplier<Tag>) () -> compound("nutrition", (Supplier<Tag>) this::number, "using_converts_to", oldItem(depth - 1), "eat_seconds", (Supplier<Tag>) this::number,
                "effects", list(() -> compound("probability", (Supplier<Tag>) this::number))),
            "~instrument", (Supplier<Tag>) () -> compound("sound_event", of(sounds), "range", (Supplier<Tag>) this::number),
            "~potion_contents", either(plain("minecraft:freezing", "long_freezing", "swiftness", "minecraft:oozing", "a"), () -> compound("potion", plain("minecraft:freezing", "long_freezing", "swiftness", "minecraft:oozing", "a"), "custom_effects", list(() -> compound("id", effects)))), "~suspicious_stew_effects", list(() -> compound("id", effects)), "~death_protection", (Supplier<Tag>) CompoundTag::new,
            "~use_remainder", oldItem(depth - 1), "~bundle_contents", list(oldItem(depth - 1)),
        };
        return () -> {
            final var components = new CompoundTag();
            for (int i = random.nextInt(7); i > 0 && left > 0; i--) {
                final int place = random.nextInt(all.length / 2) * 2;
                put(components, (String) all[place], all[place + 1]);
            }
            final CompoundTag tag = compound("count", (Supplier<Tag>) this::number);
            tag.put("components", components);
            if (oneIn(5)) {
                tag.putString("id", any(OWN_NAMES));
                if (!oneIn(4)) components.keySet().removeIf(it -> it.endsWith("custom_name"));
                put(components, "~item_name", json);
            } else if (!oneIn(25)) {
                tag.putString("id", name(items));
            }
            return tag;
        };
    }

    private Supplier<Tag> item(final int depth) {
        return () -> {
            final CompoundTag tag = compound("count", (Supplier<Tag>) this::number, "components", components(depth - 1));
            if (!oneIn(25)) tag.putString("id", name(items));
            return tag;
        };
    }

    private Supplier<Tag> components(final int depth) {
        if (depth <= 0) return CompoundTag::new;
        final Supplier<Tag> sound = either(of(sounds), () -> compound("sound_id", of(sounds), "range", (Supplier<Tag>) this::number));
        final Object[] all = {
            "~item_name", text(depth), "~custom_name", text(depth), "~lore", list(text(depth - 1)),
            "~written_book_content", (Supplier<Tag>) () -> compound("pages", list(() -> compound("raw", text(depth - 1), "filtered", text(depth - 1)))),
            "~attribute_modifiers", list(() -> compound("type", of(attributes), "amount", (Supplier<Tag>) this::number)),
            "~container", list(() -> typed("item", item(depth - 1), "slot", (Supplier<Tag>) this::number)),
            "~bundle_contents", list(item(depth - 1)), "~charged_projectiles", list(item(depth - 1)),
            "~use_remainder", item(depth - 1), "~sulfur_cube_content", item(depth - 1),
            "~jukebox_playable", either(plain("cat"), () -> compound("sound_event", sound)), "~instrument", (Supplier<Tag>) () -> compound("sound_event", sound),
            "~entity_data", (Supplier<Tag>) () -> compound("id", of(entities)), "~block_entity_data", (Supplier<Tag>) () -> compound("id", of(blockEntities)),
            "~tooltip_display", (Supplier<Tag>) () -> compound("hidden_components", list(of(components)), "hide_tooltip", (Supplier<Tag>) this::number),
            "~potion_contents", either(plain("minecraft:freezing", "long_freezing", "swiftness", "minecraft:oozing", "a"), () -> compound("potion", plain("minecraft:freezing", "long_freezing", "swiftness", "minecraft:oozing", "a"), "custom_effects", list(() -> compound("id", effects)))), "~suspicious_stew_effects", list(() -> compound("id", effects)), "~death_protection", (Supplier<Tag>) CompoundTag::new,
            "~lock", (Supplier<Tag>) CompoundTag::new, "~debug_stick_state", (Supplier<Tag>) CompoundTag::new, "~equippable", (Supplier<Tag>) CompoundTag::new,
            "~consumable", (Supplier<Tag>) CompoundTag::new, "~tool", (Supplier<Tag>) CompoundTag::new, "~block_transformer", plain("a"),
            "~note_block_sound", of(sounds), "~dispense_behavior", list(CompoundTag::new), "~damage", (Supplier<Tag>) this::number, "~damage", (Supplier<Tag>) this::number,
            "~max_damage", (Supplier<Tag>) this::number, "~unbreakable", (Supplier<Tag>) CompoundTag::new, "~dyed_color", (Supplier<Tag>) this::number,
            "~can_place_on", list(() -> compound("blocks", of(blocks))), "~can_break", list(() -> compound("blocks", of(blocks))), "~trim", (Supplier<Tag>) () -> compound("material", plain("a")),
            "~custom_model_data", (Supplier<Tag>) this::number, "~enchantments", (Supplier<Tag>) () -> compound("minecraft:sharpness", (Supplier<Tag>) this::number), "~stored_enchantments", (Supplier<Tag>) () -> compound("a", (Supplier<Tag>) this::number),
        };
        return () -> {
            final var tag = new CompoundTag();
            for (int i = random.nextInt(6); i > 0 && left > 0; i--) {
                final int place = random.nextInt(all.length / 2) * 2;
                put(tag, (String) all[place], all[place + 1]);
            }
            return tag;
        };
    }

    Supplier<Tag> dialog(final int depth) {
        if (depth <= 0) return () -> typed("type", word("notice"), "title", text(0));
        final Supplier<Tag> action = () -> compound("label", text(depth - 1), "tooltip", text(depth - 1));
        final Supplier<Tag> body = () -> typed("type", word("plain_message", "item", "item"), "contents", text(depth - 1),
            "description", either(text(depth - 1), () -> compound("contents", text(depth - 1))), "item", either(of(items), item(depth)));
        return () -> typed("type", word("confirmation", "dialog_list", "multi_action", "notice", "server_links", "unknown"),
            "title", text(depth - 1), "external_title", text(depth - 1),
            "inputs", list(() -> typed("type", word("single_option", "text"), "label", text(depth - 1), "options", list(() -> compound("display", text(depth - 1))))),
            "yes", action, "no", action, "exit_action", action, "action", action, "actions", list(action),
            "dialogs", either(either(dialog(depth - 1), plain("a")), list(dialog(depth - 1))), "body", either(body, list(body)));
    }

    private Supplier<Tag> particle() {
        return () -> compound("type", either(of(particles), word("dust", "dust_color_transition")), "block_state", block(), "color", (Supplier<Tag>) this::number,
            "from_color", (Supplier<Tag>) this::number, "to_color", (Supplier<Tag>) this::number);
    }

    private Supplier<Tag> block() {
        return either(of(blocks), () -> compound("id", of(blocks), "properties", (Supplier<Tag>) CompoundTag::new, "Name", of(blocks), "Properties", (Supplier<Tag>) CompoundTag::new));
    }

    private Supplier<Tag> provider(final int depth) {
        if (depth <= 0) return () -> compound("id", of(blocks), "Name", of(blocks));
        return () -> typed("type", word("simple", "rotated", "weighted", "noise_threshold", "noise", "dual_noise", "randomized_int_state", "rule_based_state", "copy_properties", "a"),
            "state", block(), "entries", list(() -> compound("data", block())), "default_state", block(), "low_states", list(block()), "high_states", list(block()),
            "states", list(block()), "source", provider(depth - 1), "fallback", provider(depth - 1), "rules", list(CompoundTag::new), "source_block_state_provider", provider(depth - 1),
            "id", of(blocks), "Name", of(blocks));
    }

    private Supplier<Tag> sound() {
        return either(of(sounds), () -> compound("sound_id", of(sounds)));
    }

    private Supplier<Tag> attributes() {
        final Supplier<Tag> ambient = list(() -> compound("particle", particle()));
        return () -> {
            final CompoundTag tag = compound("~visual/ambient_particles", either(ambient, () -> compound("argument", ambient)),
                "~visual/default_dripstone_particle", either(particle(), () -> compound("argument", particle())),
                "~audio/background_music", (Supplier<Tag>) () -> compound("default", (Supplier<Tag>) () -> compound("sound", sound())),
                "~audio/ambient_sounds", (Supplier<Tag>) () -> compound("loop", sound(), "mood", sound(), "additions", sound()));
            for (int i = random.nextInt(3); i > 0; i--) tag.put(name(environment), number());
            if (oneIn(3)) {
                for (final Tag entry : tag.values()) {
                    if (entry instanceof final ListTag<?> list) list.forEach(it -> ((CompoundTag) it).putFloat("probability", 0.5F));
                }
                tag.putAll(compound("~visual/cloud_color", color(), "~visual/sky_color", color(), "~visual/water_fog_color", color(), "~visual/fog_color", color(),
                    "~visual/cloud_height", (Supplier<Tag>) this::number, "~gameplay/piglins_zombify", (Supplier<Tag>) this::number,
                    "~gameplay/a", (Supplier<Tag>) () -> compound("modifier", plain("append", "overlay", "add"), "argument", (Supplier<Tag>) this::number),
                    "~gameplay/bed_rule", (Supplier<Tag>) () -> compound("can_sleep", bool(), "can_set_spawn", bool())));
            }
            return tag;
        };
    }

    Supplier<Tag> bool() {
        return () -> new ByteTag((byte) random.nextInt(2));
    }

    private Supplier<Tag> color() {
        final Supplier<Tag> part = () -> new FloatTag(random.nextInt(9) / 8F);
        return () -> switch (random.nextInt(4)) {
            case 0 -> new IntTag(random.nextInt());
            case 1 -> ListTag.of(List.of(part.get(), part.get(), part.get()));
            default -> new StringTag(any("#78a7ff", "#ccffffff", "#0", "#7Fabcdef"));
        };
    }

    /** What an entity has to be, with others inside */
    private Supplier<Tag> entityPredicate(final int depth) {
        if (depth <= 0) return CompoundTag::new;
        final Supplier<Tag> type = either(of(entities), either(plain("#a", "#minecraft:b"), list(of(entities)))), inside = entityPredicate(depth - 1);
        return () -> compound("type", type, "entity_type", type, "vehicle", inside, "passenger", inside, "targeted_entity", inside, "source_entity", inside, "direct_entity", inside,
            "tags", list(() -> compound("id", plain("#a", "#minecraft:b"), "expected", bool())),
            "~effects", (Supplier<Tag>) () -> compound("minecraft:freezing", (Supplier<Tag>) CompoundTag::new, "speed", (Supplier<Tag>) CompoundTag::new, "oozing", (Supplier<Tag>) CompoundTag::new), "type_specific", (Supplier<Tag>) () -> compound("type", word("player", "slime", "sheep", "lightning", "a"), "size", (Supplier<Tag>) this::number));
    }

    private Supplier<Tag> effect(final int depth) {
        return () -> typed("type", word("attribute", "spawn_particles", "replace_disk", "replace_block", "play_sound", "all_of", "apply_mob_effect", "a"),
            "to_apply", either(effects, list(effects)),
            "attribute", of(attributes), "particle", particle(), "block_state", provider(1), "sound", either(of(sounds), list(of(sounds))),
            "effects", depth > 0 ? list(effect(depth - 1)) : (Supplier<Tag>) CompoundTag::new);
    }

    private Supplier<Tag> term(final int depth) {
        if (depth <= 0) return CompoundTag::new;
        final Supplier<Tag> range = either(provider(), () -> compound("min", provider(), "max", provider())), inside = term(depth - 1);
        return () -> {
            final String kind = any("inverted", "entity_properties", "entity_properties", "damage_source_properties", "block_state_property", "match_block", "match_block",
                "all_of", "time_check", "value_check", "int_value_check", "float_value_check", "random_chance");
            return typed(oneIn(4) ? "condition" : "type", word(kind), switch (kind) {
                case "inverted" -> new Object[]{"term", inside};
                case "all_of" -> new Object[]{"terms", either(list(inside), inside)};
                case "entity_properties", "damage_source_properties" -> new Object[]{"predicate", entityPredicate(1)};
                case "random_chance" -> new Object[]{"chance", provider()};
                case "block_state_property", "match_block" -> new Object[]{"block", of(blocks), "blocks", either(of(blocks), either(plain("#a"), list(of(blocks)))),
                    "properties", (Supplier<Tag>) CompoundTag::new, "state", (Supplier<Tag>) CompoundTag::new};
                default -> new Object[]{"value", either(provider(), range), "range", range, "test", range};
            });
        };
    }

    /** A number or how there is one */
    private Supplier<Tag> provider() {
        final Supplier<Tag> inside = () -> left <= 0 || oneIn(2) ? number() : provider().get();
        return () -> {
            if (oneIn(5)) return oneIn(4) ? new StringTag("a") : number();
            final String kind = any("constant", "enchantment_level", "storage", "score", "uniform", "binomial", "sum", "add", "from_int", "from_float", "round", "environment_attribute", "mul");
            return typed("type", word(kind), switch (kind) {
                case "uniform" -> new Object[]{"min", inside, "max", inside};
                case "binomial" -> new Object[]{"n", inside, "p", inside};
                case "sum", "add", "mul" -> new Object[]{"summands", either(list(inside), inside), "inputs", either(list(inside), inside)};
                default -> new Object[]{"value", inside, "scale", (Supplier<Tag>) this::number, "fallback", inside, "input", inside};
            });
        };
    }

    private Tag tag(final String registry) {
        final Supplier<Tag> nested = () -> {
            left = BUDGET; // Requirements are deep
            return typed("requirements", term(3), "effect", effect(1));
        };
        return switch (registry) {
            case "enchantment" -> {
                final var tag = compound("description", text(1), "supported_items", either(list(of(items)), plain("#a")), "primary_items", list(of(items)),
                    "slots", list(plain("saddle", "hand", "armor")));
                left = BUDGET;
                tag.put("effects", compound("a", nested, "b", list(nested), "c", nested, "d", list(nested), "e", nested, "f", list(nested), "~attributes", list(() -> compound("attribute", of(attributes)))));
                yield tag;
            }
            case "trim_material" -> {
                final var tag = compound("description", text(2), "ingredient", of(items));
                final Supplier<Tag> palette = plain("quartz", "resin", "minecraft:iron", "trims/color_palettes/gold", "minecraft:trims/color_palettes/gold");
                if (!oneIn(12)) tag.put("palette_id", palette.get());
                if (!oneIn(12)) tag.put("asset_name", palette.get());
                yield tag;
            }
            case "jukebox_song" -> compound("description", text(2), "sound_event", sound());
            case "trim_pattern", "instrument" -> {
                final var tag = compound("description", text(3));
                if (!oneIn(12)) tag.put("template_item", of(items).get()); // Not looked at if it isn't there, but by one step
                yield tag;
            }
            case "painting_variant" -> compound("title", text(3), "author", text(3));
            case "worldgen/biome" -> typed("effects", () -> compound("particle", (Supplier<Tag>) () -> {
                final CompoundTag particle = typed("options", particle());
                if (!oneIn(8)) particle.putFloat("probability", 0.5F);
                return particle;
            }, "sky_color", color(), "water_color", color(), "grass_color", color(), "ambient_sound", sound(),
                "mood_sound", (Supplier<Tag>) () -> compound("sound", sound()), "additions_sound", (Supplier<Tag>) () -> compound("sound", sound()),
                "music", either(() -> compound("sound", sound()),
                    list(() -> compound("data", (Supplier<Tag>) () -> compound("sound", sound(), "min_delay", (Supplier<Tag>) this::number), "weight", (Supplier<Tag>) this::number)))), "attributes", attributes());
            case "worldgen/block_state_provider" -> provider(3).get();
            case "dimension_type" -> {
                final var tag = compound("attributes", attributes(), "skybox", plain("overworld", "end"),
                    "effects", word("the_nether", "the_end", "overworld"), "fixed_time", (Supplier<Tag>) this::number, "natural", bool(), "ultrawarm", bool(),
                    "piglin_safe", bool(), "has_raids", bool(), "respawn_anchor_works", bool(), "cloud_height", (Supplier<Tag>) this::number);
                tag.putInt("height", 16 * random.nextInt(1, 5));
                if (!oneIn(25)) tag.put("min_y", new IntTag(16 * random.nextInt(-4, 4)));
                yield tag;
            }
            case "timeline" -> compound("tracks", (Supplier<Tag>) () -> {
                final CompoundTag tag = compound("~visual/ambient_particles", (Supplier<Tag>) () ->
                    compound("keyframes", list(() -> compound("value", list(() -> compound("particle", particle()))))));
                tag.put(name(environment), new CompoundTag());
                if (oneIn(2)) tag.put("a", compound("modifier", word("append", "overlay")));
                return tag;
            });
            case "dialog" -> dialog(3).get();
            case "wolf_sound_variant" -> compound("adult_sounds", (Supplier<Tag>) () -> compound("a", sound(), "b", sound(), "sound_id", sound()), "c", of(sounds));
            case "wolf_variant", "frog_variant", "cat_variant", "cow_variant", "pig_variant", "chicken_variant", "zombie_nautilus_variant" -> {
                final String kind = registry.replace("_variant", "");
                final Supplier<Tag> asset = plain("entity/" + kind + "/a", "entity/" + kind + "/" + kind + "_a", "minecraft:entity/" + kind + "/a_" + kind, "test:a", "");
                if (isOld) yield compound("wild_texture", asset, "tame_texture", asset, "angry_texture", asset, "biomes", plain("a"));
                yield compound("asset_id", asset, "baby_asset_id", asset, "model", plain("cold", "normal"),
                    "assets", (Supplier<Tag>) () -> compound("wild", asset, "tame", asset, "angry", asset),
                    "baby_assets", (Supplier<Tag>) () -> compound("wild", asset, "tame", asset, "angry", asset), "spawn_conditions", list(CompoundTag::new));
            }
            default -> compound("a", (Supplier<Tag>) this::number);
        };
    }

    RegistryEntry[] entries(final String registry) {
        final var entries = new RegistryEntry[random.nextInt(1, 5)];
        for (int i = 0; i < entries.length; i++) {
            left = BUDGET;
            final String name = registry.equals("jukebox_song") ? any("flurry", "13", "cat") : registry.equals("trim_material") ? any(MATERIALS) : registry.equals("dimension_type") ? any("overworld", "the_end", "test:flat")
                : registry.equals("enchantment") || registry.equals("painting_variant") ? any(Components.KNOWN.get(registry).get(random.nextInt(4)), "entry_" + i)
                : registry.equals("frog_variant") || registry.equals("cat_variant") ? any(VARIANTS) + (oneIn(4) ? "_" : "") : "entry_" + i;
            entries[i] = new RegistryEntry(oneIn(3) ? "minecraft:" + name.replace("test:", "") : name, oneIn(5) && !name.startsWith("test") ? null : tag(registry));
        }
        return entries;
    }

    /** What a block has beside its state, by the name of its type */
    CompoundTag blockEntity(final String type) {
        left = BUDGET;
        if (before1_20_5 != null && random.nextBoolean()) return (CompoundTag) before1_20_5.block(2).get();
        final Supplier<Tag> text = isOld ? () -> new StringTag(new Json(random).of(text(2).get())) : text(2);
        final var side = (Supplier<Tag>) () -> compound("messages", list(text), "filtered_messages", list(text), "color", word("black"), "has_glowing_text", bool());
        // Servers before 1.20 also have lines with nothing in them
        final Supplier<Tag> line = isOld ? either(text, plain("", "null", " ", "null ", "\"\"")) : text;
        return switch (type.substring(type.indexOf(':') + 1)) {
            case "sign", "hanging_sign" -> oneIn(2) ? compound("front_text", side, "back_text", side) // Before 1.20 only one side had a text
                : compound("Text1", text, "Text2", line, "Text3", text, "Text4", line, "FilteredText1", text, "FilteredText3", line, "Color", word("black"), "GlowingText", bool());
            case "beacon" -> { // Numbers before 1.20.2
                final CompoundTag tag = compound("primary_effect", word("speed", "haste", "luck"), "secondary_effect", word("regeneration", "a"), "Levels", (Supplier<Tag>) this::number);
                if (oneIn(2)) tag.put("Primary", oneIn(4) ? number() : new com.viaversion.nbt.tag.IntTag(random.nextInt(36)));
                if (oneIn(2)) tag.put("Secondary", oneIn(4) ? number() : new com.viaversion.nbt.tag.IntTag(random.nextInt(36)));
                yield tag;
            }
            case "decorated_pot" -> compound("sherds", either(list(of(items)), () -> compound("back", item(0), "left", item(0), "right", item(0), "front", item(0))));
            case "shelf", "campfire" -> compound("Items", list(item(2)));
            case "vault" -> compound("shared_data", (Supplier<Tag>) () -> compound("display_item", item(2)));
            case "skull" -> compound("custom_name", text, "profile", either(plain("name"), () -> compound("name", plain("name"), "id", (Supplier<Tag>) () -> new IntArrayTag(new int[]{1, 2, 3, 4}),
                "properties", list(() -> compound("name", plain("textures", "a"), "value", plain("dGV4dHVyZXM="), "signature", plain("signature"))))));
            case "banner" -> compound("CustomName", text, "patterns", list(() -> compound("pattern", plain("minecraft:flower", "stripe_bottom", "flow", "a:b"), "color", plain(COLORS))));
            default -> compound("CustomName", text, "Items", list(item(2)), "item", item(2));
        };
    }

    /** Of a map: what is shown at which place */
    CompoundTag mapDecorations(final List<String> words) {
        final var tag = new CompoundTag();
        for (int i = random.nextInt(4); i > 0; i--) {
            final var type = oneIn(3) ? "player" : words.get(random.nextInt(words.size()));
            tag.put("a" + i, compound("x", (Supplier<Tag>) this::number, "z", (Supplier<Tag>) this::number, "rotation", (Supplier<Tag>) this::number));
            if (!oneIn(20)) tag.getCompoundTag("a" + i).putString("type", oneIn(2) ? "minecraft:" + type : type);
        }
        return tag;
    }

    /** Whatever could be meant where any tag can be */
    Tag any() {
        left = BUDGET;
        return switch (random.nextInt(4)) {
            case 0 -> dialog(3).get();
            case 1 -> item(3).get();
            default -> text(3, false);
        };
    }
}
