import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.FloatTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.minecraft.RegistryEntry;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import java.util.ArrayList;
import java.util.List;

/**
 * Sounds and colors of biomes, and what enchantments ask for and do: an entry for each way in which a server can write them, so that none is
 * left to chance. One that an old client can't read would be enough for it to leave.
 */
final class Registries {
    /** A registry of one session. With `mayFail` something in it is wrong, and then nothing has to come after it. */
    record Registry(String name, RegistryEntry[] entries, boolean mayFail) {
    }

    /** Names that no client has changed, one that none has, and then those that change on the way */
    private static final int MAX_SOUNDS = 24;
    private final List<String> sounds = new ArrayList<>(List.of("minecraft:ambient.cave", "test:unknown"));
    private final boolean hasTypes;
    private final List<RegistryEntry> entries = new ArrayList<>();
    private int next;

    Registries(final Tags tags, final ProtocolVersion server) {
        final var changed = tags.sounds.changed.stream().distinct().sorted().toList();
        // From all over the list, so that each step of a long chain has some
        for (int i = 0; i < Math.min(MAX_SOUNDS, changed.size()); i++) sounds.add(changed.get(i * changed.size() / Math.min(MAX_SOUNDS, changed.size())));
        hasTypes = server.newerThanOrEqualTo(ProtocolVersion.getClosest("26.3"));
    }

    /** For each session what the server sends in it */
    List<List<Registry>> sessions() {
        final var biomes = biomes();
        final var enchantments = enchantments();
        return List.of(
            List.of(new Registry("minecraft:worldgen/biome", biomes, false), new Registry("minecraft:enchantment", enchantments, false)),
            List.of(one(particles("particle", tag("color", 1)))),
            List.of(one(term("value_check", "value", tag("type", "No name")))),
            List.of(one(term("value_check", "value", tag("value", 1, "a", tag("type", "No name"))))),
            List.of(new Registry("worldgen/biome", new RegistryEntry[]{biome("test:a", tag("visual/sky_color", ""))}, true)));
    }

    private static Registry one(final CompoundTag effects) {
        return new Registry("enchantment", new RegistryEntry[]{new RegistryEntry("test:a", tag("effects", effects))}, true);
    }

    private static Tag value(final Object value) {
        return switch (value) {
            case final Tag it -> it;
            case final String it -> new StringTag(it);
            case final Float it -> new FloatTag(it);
            default -> new IntTag((Integer) value);
        };
    }

    private static CompoundTag tag(final Object... entries) {
        final var tag = new CompoundTag();
        for (int i = 0; i < entries.length; i += 2) tag.put((String) entries[i], value(entries[i + 1]));
        return tag;
    }

    private static Tag list(final Object... values) {
        final List<Tag> tags = new ArrayList<>();
        for (final Object it : values) tags.add(value(it));
        return ListTag.of(tags);
    }

    private String sound() {
        return sounds.get(next++ % sounds.size());
    }

    private CompoundTag music() {
        return tag("sound", sound(), "min_delay", 12000, "max_delay", 24000);
    }

    private CompoundTag mood() {
        return tag("sound", sound(), "tick_delay", 6000, "block_search_extent", 8);
    }

    private CompoundTag addition() {
        return tag("sound", sound(), "tick_chance", 0.25F);
    }

    // Biomes

    private static RegistryEntry biome(final String name, final CompoundTag attributes, final Object... effects) {
        final var all = tag("water_color", 4159204, "sky_color", 1, "fog_color", 2, "water_fog_color", 3);
        all.putAll(tag(effects));
        final var tag = tag("has_precipitation", 1, "temperature", 0.5F, "downfall", 0.5F, "effects", all);
        if (attributes != null) tag.put("attributes", attributes);
        return new RegistryEntry(name, tag);
    }

    private void biome(final CompoundTag attributes, final Object... effects) {
        entries.add(biome("test:biome_" + entries.size(), attributes, effects));
    }

    private RegistryEntry[] biomes() {
        entries.clear();
        biome(null);
        // As each name is another sound, a few rounds have all of them everywhere
        for (int round = 0; round * 4 < sounds.size(); round++) {
            final String prefix = round % 2 == 0 ? "minecraft:" : "";
            biome(null, "music", music(), "mood_sound", mood(), "additions_sound", addition(), "ambient_sound", sound());
            biome(null, "music", list(tag("data", music(), "weight", 1), tag("data", music(), "weight", 2)));
            biome(tag(prefix + "audio/background_music", tag("default", music(), "creative", music(), "underwater", music())));
            biome(tag(prefix + "audio/ambient_sounds", tag("loop", sound(), "mood", mood(), "additions", addition())));
            biome(tag(prefix + "audio/ambient_sounds", tag("additions", list(addition(), addition()))));
        }
        biome(null, "music", list());
        biome(null, "music", list(tag("data", "a"), tag("weight", 1)), "mood_sound", "a", "additions_sound", list(addition()));
        biome(null, "music", list("minecraft:ambient.cave"));
        biome(tag("audio/background_music", tag("creative", music())));
        biome(tag("audio/background_music", tag("underwater", music(), "default", "a")));
        biome(tag("audio/ambient_sounds", tag("mood", mood())));
        // A sound can have a name and how far it is heard, and a text was never one of these
        biome(tag("audio/ambient_sounds", tag("loop", tag("sound_id", sound()), "mood", tag("sound", tag("sound_id", sound())), "additions", list(tag("sound", tag("sound_id", sound()))))));
        biome(tag("audio/ambient_sounds", tag("mood", sound(), "additions", sound())));
        biome(tag("audio/ambient_sounds", tag("additions", list())));
        biome(tag("audio/ambient_sounds", tag("additions", list(sound(), sound()))));
        biome(tag("audio/ambient_sounds", tag("additions", list(addition(), 1))));
        biome(tag("audio/background_music", list(music()), "audio/ambient_sounds", "a"));
        final Object[] colors = {tag("modifier", "multiply", "argument", "#ff8040"), new CompoundTag(), "#78a7ff", list(0.25F, 0.5F, 1F), 7};
        for (final String name : List.of("the_end", "minecraft:the_end", "test:the_end", "the_void")) {
            for (int i = 0; i < colors.length; i++) {
                // Java doesn't ask whether a name comes twice
                final Object color = colors[i], other = colors[(i + 1) % colors.length];
                entries.add(biome(name, tag("visual/sky_color", color, "minecraft:visual/water_fog_color", color, "visual/fog_color", color)));
                if (i < 2) {
                    entries.add(biome(name, tag("minecraft:visual/sky_color", color)));
                    entries.add(biome(name, tag("visual/water_fog_color", color, "visual/fog_color", other)));
                    entries.add(biome(name, tag("minecraft:visual/fog_color", color, "visual/sky_color", other)));
                }
            }
        }
        return entries.toArray(new RegistryEntry[0]);
    }

    // Enchantments

    private CompoundTag term(final String kind, final Object... entries) {
        final var tag = tag(hasTypes ? "type" : "condition", kind);
        tag.putAll(tag(entries));
        return tag("minecraft:damage", list(tag("effect", tag("type", "minecraft:add", "value", 1), "requirements", tag)));
    }

    private CompoundTag requirement(final String kind, final Object... entries) {
        return (CompoundTag) ((CompoundTag) ((ListTag<?>) term(kind, entries).get("minecraft:damage")).get(0)).get("requirements");
    }

    private static CompoundTag particles(final Object... entries) {
        final var tag = tag("type", "minecraft:spawn_particles", "speed", 1F);
        tag.putAll(tag(entries));
        return tag("minecraft:tick", list(tag("effect", tag)));
    }

    private void enchantment(final CompoundTag effects) {
        entries.add(new RegistryEntry("test:enchantment_" + entries.size(), tag("description", "a", "supported_items", "#minecraft:a", "weight", 1, "slots", list("any"), "effects", effects)));
    }

    /** A number that is made of others, {@code depth} of them around the one that matters */
    private static CompoundTag nested(final int depth, final Object inside) {
        return depth == 0 ? (CompoundTag) inside : tag("type", "minecraft:uniform", "min", 0, "max", nested(depth - 1, inside));
    }

    private RegistryEntry[] enchantments() {
        entries.clear();
        for (final String kind : List.of("environment_attribute_check", "minecraft:environment_attribute_check")) {
            enchantment(term(kind, "attribute", "minecraft:gameplay/water_evaporates", "value", 1));
        }
        final Object[] numbers = {
            1, tag("type", "minecraft:constant", "value", 1), nested(3, tag("type", "enchantment_level", "amount", 2)),
            tag("type", "sum", "summands", list(1, 2)), tag("type", "minecraft:sum", "summands", list(1)), tag("type", "test:sum", "summands", list(1)),
            tag("type", "environment_attribute", "attribute", "a"), nested(1, tag("type", "minecraft:environment_attribute", "attribute", "a")),
            nested(5, tag("type", "minecraft:sum", "summands", list(1))), nested(40, tag("type", "environment_attribute", "attribute", "a")),
            // What a server of 26.3 calls a sum
            tag("type", "minecraft:add", "inputs", list(1, 2)), nested(2, tag("type", "add", "inputs", 1)),
            // Java doesn't look into lists
            tag("type", "minecraft:binomial", "n", list(tag("type", "minecraft:sum", "summands", list(1)))), tag("type", 1, "a", "sum"), tag("min", 1, "max", tag("type", "sum", "summands", list())),
        };
        for (final Object number : numbers) {
            enchantment(term("value_check", "value", number, "range", tag("min", 1)));
            enchantment(term("minecraft:random_chance", "chance", number));
            enchantment(term("time_check", "value", tag("min", number, "max", 9), "period", 24000));
            enchantment(term("minecraft:entity_scores", "entity", "this", "scores", tag("a", 1, "b", tag("min", number))));
            // Nobody asks for those
            enchantment(term("killed_by_player", "a", number));
        }
        // Where the client knows it under another name
        for (final String kind : List.of("int_value_check", "float_value_check")) enchantment(term(kind, "value", numbers[3], "test", tag("min", 1)));
        final var check = requirement("environment_attribute_check", "attribute", "a");
        final var sum = requirement("random_chance", "chance", numbers[3]);
        final var chance = requirement("random_chance", "chance", 1F);
        enchantment(term("inverted", "term", check));
        enchantment(term("minecraft:inverted", "term", requirement("inverted", "term", sum)));
        enchantment(term("all_of", "terms", list(chance, check, sum)));
        enchantment(term("any_of", "terms", list(requirement("all_of", "terms", list(sum, chance)), chance)));
        enchantment(term("value_check", "value", 1, "terms", list(check, sum)));
        // The one of these that the server doesn't use
        final var other = new CompoundTag();
        other.putString(hasTypes ? "condition" : "type", "environment_attribute_check");
        enchantment(tag("minecraft:damage", list(tag("effect", tag("type", "add"), "requirements", other))));
        enchantment(tag("minecraft:damage", list(tag("effect", tag("type", "add"), "requirements", new CompoundTag()))));

        final List<CompoundTag> particles = List.of(
            tag("type", "minecraft:dust", "color", 0xff8040, "scale", 1F), tag("type", "dust", "color", list(1F, 0.5F, 0.25F), "scale", 1F), tag("type", "dust"), tag("type", "dust", "color", 1F),
            tag("type", "dust_color_transition", "from_color", 0xff8040, "to_color", -1, "scale", 1F), tag("type", "minecraft:dust_color_transition", "to_color", 255),
            tag("type", "minecraft:block", "block_state", tag(hasTypes ? "id" : "Name", "minecraft:stone")), tag("type", "test:unknown", "color", 1), tag("type", "flame"));
        for (final CompoundTag it : particles) enchantment(particles("particle", it));
        enchantment(particles());
        enchantment(particles("particle", "minecraft:dust"));
        final var inside = tag("type", "spawn_particles", "particle", tag("type", "dust", "color", 0x102030));
        enchantment(tag("minecraft:tick", list(tag("effect", tag("type", "all_of", "effects", list(inside, tag("type", "minecraft:change_item_damage", "amount", 1)))))));
        enchantment(tag("minecraft:location_changed", tag("effect", inside)));
        return entries.toArray(new RegistryEntry[0]);
    }
}
