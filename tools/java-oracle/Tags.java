import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.DoubleTag;
import com.viaversion.nbt.tag.FloatTag;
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
    static final List<String> REGISTRIES = List.of("enchantment", "trim_material", "trim_pattern", "jukebox_song", "instrument", "painting_variant",
        "worldgen/biome", "worldgen/block_state_provider", "dimension_type", "timeline", "dialog", "wolf_sound_variant", "block_sound_set");
    /** How many compounds a tag may have. Without it some would be larger than any packet. */
    private static final int BUDGET = 40;
    private final RandomGenerator random;
    private int left;
    private final Names items = new Names(), blocks = new Names(), entities = new Names(), sounds = new Names(), particles = new Names(),
        attributes = new Names(), blockEntities = new Names(), components = new Names(), translations = new Names(), environment = new Names();

    /** What something can be called, and what of it changes */
    private static final class Names {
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
            if (protocol instanceof BackwardsProtocol<?, ?, ?, ?> backwards) translations.changed.addAll(TranslatableMappings.translatablesFor(backwards).keySet());
        }
        environment.all.addAll(List.of("visual/sky_color", "visual/has_sky_occluder", "audio/background_music"));
        translations.all.addAll(List.of("chat.type.text", "block.minecraft.stone"));
    }

    private boolean oneIn(final int times) {
        return random.nextInt(times) == 0;
    }

    @SafeVarargs
    private <T> T any(final T... all) {
        return all[random.nextInt(all.length)];
    }

    private String name(final Names names) {
        final List<String> from = !names.changed.isEmpty() && (names.all.isEmpty() || random.nextBoolean()) ? names.changed : names.all;
        if (from.isEmpty() || oneIn(20)) return any("test:unknown", "unknown", "", ":stone");
        final String name = from.get(random.nextInt(from.size()));
        return name.startsWith("minecraft:") && random.nextBoolean() ? name.substring("minecraft:".length()) : name;
    }

    private Supplier<Tag> of(final Names names) {
        return () -> new StringTag(name(names));
    }

    private Supplier<Tag> word(final String... words) {
        return () -> new StringTag((oneIn(4) ? "minecraft:" : "") + any(words));
    }

    private Supplier<Tag> plain(final String... words) {
        return () -> new StringTag(any(words));
    }

    private Tag number() {
        final int number = oneIn(4) ? random.nextInt(-10, 5000) : random.nextInt(0, 70);
        return any(new IntTag(number), new IntTag(number), new IntTag(number), new ByteTag((byte) number), new LongTag(number), new FloatTag(number / 2F), new DoubleTag(number));
    }

    /** Names and what they have. Most are there, and a name after {@code ~} has its namespace or not. */
    private CompoundTag compound(final Object... entries) {
        final var tag = new CompoundTag();
        left--;
        for (int i = 0; i < entries.length; i += 2) {
            if (left <= 0 || oneIn(4)) continue;
            put(tag, (String) entries[i], entries[i + 1]);
        }
        return tag;
    }

    @SuppressWarnings("unchecked")
    private void put(final CompoundTag tag, final String key, final Object value) {
        final Tag made = oneIn(80) ? any(number(), new StringTag("a"), new CompoundTag(), new ListTag<>(CompoundTag.class)) : ((Supplier<Tag>) value).get();
        if (!key.startsWith("~")) {
            tag.put(key, made);
            return;
        }
        final String name = key.substring(1);
        if (oneIn(30)) tag.put("!minecraft:" + name, new CompoundTag());
        if (oneIn(30)) tag.put("!" + name, new CompoundTag());
        if (oneIn(15)) tag.put(name, ((Supplier<Tag>) value).get());
        tag.put((random.nextBoolean() ? "minecraft:" : "") + name, made);
    }

    /** With a type, without which much would be ignored */
    private CompoundTag typed(final String key, final Supplier<Tag> type, final Object... entries) {
        final CompoundTag tag = compound(entries);
        if (!oneIn(25)) tag.put(key, type.get());
        return tag;
    }

    private Supplier<Tag> list(final Supplier<Tag> of) {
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

    private Supplier<Tag> either(final Supplier<Tag> one, final Supplier<Tag> other) {
        return () -> (random.nextBoolean() ? one : other).get();
    }

    private Supplier<Tag> text(final int depth) {
        return () -> text(depth, oneIn(6));
    }

    Tag text(final int depth, final boolean isList) {
        if (left <= 0 || depth <= 0 || oneIn(8)) return new StringTag("text");
        if (isList) return list(text(depth - 1)).get();
        final var event = typed("action", plain("show_text", "show_entity", "show_item", "show_item"),
            "value", text(depth - 1), "name", text(depth - 1), "components", components(depth - 1));
        if (!oneIn(12)) event.putString("id", name(random.nextInt(3) == 0 ? entities : items));
        return compound("text", plain("a"), "translate", of(translations), "with", list(text(depth - 1)), "extra", list(text(depth - 1)),
            "hover_event", (Supplier<Tag>) () -> event,
            "click_event", (Supplier<Tag>) () -> typed("action", plain("show_dialog", "open_url"), "dialog", dialog(depth - 2)));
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
            "~lock", (Supplier<Tag>) CompoundTag::new, "~debug_stick_state", (Supplier<Tag>) CompoundTag::new, "~equippable", (Supplier<Tag>) CompoundTag::new,
            "~consumable", (Supplier<Tag>) CompoundTag::new, "~tool", (Supplier<Tag>) CompoundTag::new, "~block_transformer", plain("a"),
            "~note_block_sound", of(sounds), "~dispense_behavior", list(CompoundTag::new), "~damage", (Supplier<Tag>) this::number, "~damage", (Supplier<Tag>) this::number,
            "~max_damage", (Supplier<Tag>) this::number, "~unbreakable", (Supplier<Tag>) CompoundTag::new,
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
        return () -> compound("type", of(particles), "block_state", block());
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
            return tag;
        };
    }

    private Supplier<Tag> effect(final int depth) {
        return () -> typed("type", word("attribute", "spawn_particles", "replace_disk", "replace_block", "play_sound", "all_of", "a"),
            "attribute", of(attributes), "particle", particle(), "block_state", provider(1), "sound", either(of(sounds), list(of(sounds))),
            "effects", depth > 0 ? list(effect(depth - 1)) : (Supplier<Tag>) CompoundTag::new);
    }

    private Supplier<Tag> term(final int depth) {
        if (depth <= 0) return CompoundTag::new;
        final Supplier<Tag> entity = either(of(entities), either(plain("#a", "#minecraft:b"), list(of(entities))));
        return () -> typed(random.nextBoolean() ? "condition" : "type", word("inverted", "entity_properties", "block_state_property", "match_block", "all_of"),
            "term", term(depth - 1), "terms", list(term(depth - 1)), "block", of(blocks), "predicate", (Supplier<Tag>) () -> compound("type", entity, "entity_type", entity));
    }

    private Tag tag(final String registry) {
        final Supplier<Tag> nested = () -> compound("effect", effect(1), "requirements", term(3));
        return switch (registry) {
            case "enchantment" -> compound("description", text(2), "supported_items", either(list(of(items)), plain("#a")), "primary_items", list(of(items)),
                "effects", (Supplier<Tag>) () -> compound("a", nested, "b", list(nested), "~attributes", list(() -> compound("attribute", of(attributes)))));
            case "trim_material" -> compound("description", text(2), "ingredient", of(items));
            case "jukebox_song" -> compound("description", text(2), "sound_event", sound());
            case "trim_pattern", "instrument" -> compound("description", text(3));
            case "painting_variant" -> compound("title", text(3), "author", text(3));
            case "worldgen/biome" -> typed("effects", () -> compound("particle", (Supplier<Tag>) () -> typed("options", particle()), "ambient_sound", sound(),
                "mood_sound", (Supplier<Tag>) () -> compound("sound", sound()), "additions_sound", (Supplier<Tag>) () -> compound("sound", sound()),
                "music", (Supplier<Tag>) () -> compound("sound", sound())), "attributes", attributes());
            case "worldgen/block_state_provider" -> provider(3).get();
            case "dimension_type" -> {
                final var tag = compound("attributes", attributes(), "skybox", plain("overworld", "end"));
                tag.putInt("height", 16 * random.nextInt(1, 5));
                if (!oneIn(25)) tag.put("min_y", new IntTag(16 * random.nextInt(-4, 4)));
                yield tag;
            }
            case "timeline" -> compound("tracks", (Supplier<Tag>) () -> {
                final CompoundTag tag = compound("~visual/ambient_particles", (Supplier<Tag>) () ->
                    compound("keyframes", list(() -> compound("value", list(() -> compound("particle", particle()))))));
                tag.put(name(environment), new CompoundTag());
                return tag;
            });
            case "dialog" -> dialog(3).get();
            case "wolf_sound_variant" -> compound("adult_sounds", (Supplier<Tag>) () -> compound("a", sound(), "b", sound(), "sound_id", sound()), "c", of(sounds));
            default -> compound("a", (Supplier<Tag>) this::number);
        };
    }

    RegistryEntry[] entries(final String registry) {
        final var entries = new RegistryEntry[random.nextInt(1, 5)];
        for (int i = 0; i < entries.length; i++) {
            left = BUDGET;
            final String name = registry.equals("jukebox_song") ? any("flurry", "13", "cat") : registry.equals("dimension_type") ? any("overworld", "the_end", "test:flat") : "entry_" + i;
            entries[i] = new RegistryEntry(oneIn(3) ? "minecraft:" + name.replace("test:", "") : name, oneIn(5) && !name.startsWith("test") ? null : tag(registry));
        }
        return entries;
    }

    /** Whatever could be meant where any tag can be */
    /** What a block has beside its state, by the name of its type */
    CompoundTag blockEntity(final String type) {
        left = BUDGET;
        final var side = (Supplier<Tag>) () -> compound("messages", list(text(2)), "filtered_messages", list(text(2)), "color", word("black"));
        return switch (type.substring(type.indexOf(':') + 1)) {
            case "sign", "hanging_sign" -> compound("front_text", side, "back_text", side);
            case "shelf", "campfire" -> compound("Items", list(item(2)));
            case "vault" -> compound("shared_data", (Supplier<Tag>) () -> compound("display_item", item(2)));
            default -> compound("CustomName", text(2), "Items", list(item(2)));
        };
    }

    Tag any() {
        left = BUDGET;
        return switch (random.nextInt(4)) {
            case 0 -> dialog(3).get();
            case 1 -> item(3).get();
            default -> text(3, false);
        };
    }
}
