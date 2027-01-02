import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.FloatTag;
import com.viaversion.nbt.tag.IntArrayTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.util.SerializerVersion;
import java.util.List;
import java.util.function.Supplier;
import java.util.random.RandomGenerator;

/** What an item was before it had components, a tag with anything in it, and the one packet in which all registries came. */
final class Before1_20_5 {
    private static final List<String> REGISTRIES = List.of("chat_type", "damage_type", "trim_material", "trim_pattern", "worldgen/biome", "dimension_type");
    private static final List<String> DIMENSIONS = List.of("minecraft:overworld", "the_nether", "test:flat");
    private static final String[] ENCHANTMENTS = {"sharpness", "sweeping", "protection", "unbreaking", "mending", "density", "swift_sneak"};
    private static final String[] EFFECTS = {"speed", "luck", "darkness", "jump_boost", "wind_charged"};
    private final RandomGenerator random;
    private final Tags tags;

    Before1_20_5(final RandomGenerator random, final Tags tags) {
        this.random = random;
        this.tags = tags;
    }

    /** No world is higher, and a component that is read again has only 12 bits for it */
    /** As in {@link Items}: the item 0 is the one that we give back */
    boolean knowsTrimItems = true;

    private Supplier<Tag> height() {
        return () -> new com.viaversion.nbt.tag.IntTag(((com.viaversion.nbt.tag.NumberTag) tags.number()).asInt() % 2048);
    }

    private Supplier<Tag> number() {
        return tags::number;
    }

    private Supplier<Tag> text(final int depth) {
        return () -> new StringTag(tags.oneIn(12) ? "{" : new Json(random).of(tags.text(depth, tags.oneIn(6))));
    }

    private Supplier<Tag> numbers(final int most) {
        return () -> new IntArrayTag(random.ints(random.nextInt(most + 1), -5, 0x1000000).toArray());
    }

    private Supplier<Tag> uuid() {
        return () -> new IntArrayTag(new int[]{tags.oneIn(2) ? 1 : 0, 2, 3, 4});
    }

    /** With the number that hides parts of it */
    Supplier<Tag> item(final int depth) {
        final Supplier<Tag> enchantments = tags.list(() -> tags.compound("id", tags.word(ENCHANTMENTS), "lvl", number()));
        final Supplier<Tag> explosion = () -> tags.compound("Type", number(), "Colors", numbers(3), "FadeColors", numbers(3), "Trail", tags.bool(), "Flicker", tags.bool());
        final Supplier<Tag> predicates = tags.list(this::predicate);
        final Supplier<Tag> items = depth <= 0 ? tags.list(CompoundTag::new) : tags.list(stack(depth - 1));
        final Supplier<Tag> pages = tags.list(tags.either(text(1), tags.plain("page", "a\u00a7ab")));
        final Object[] all = {
            "display", (Supplier<Tag>) () -> tags.compound("Name", text(2), "Lore", tags.list(text(2)), "color", number(), "MapColor", number()),
            "display", (Supplier<Tag>) () -> tags.compound("Name", text(2), "Lore", tags.list(text(2)), "color", number(), "MapColor", number()),
            "Damage", number(), "RepairCost", number(), "CustomModelData", number(), "Unbreakable", tags.bool(), "Charged", tags.bool(),
            "BlockStateTag", (Supplier<Tag>) () -> tags.compound("facing", tags.plain("north"), "level", number(), "lit", tags.plain("true")),
            "EntityTag", (Supplier<Tag>) () -> tags.compound("id", tags.of(tags.entities), "variant", tags.plain("kebab"), "a", number()),
            "BlockEntityTag", block(depth), "BlockEntityTag", block(depth), "BlockEntityTag", block(depth),
            "DebugProperty", (Supplier<Tag>) () -> tags.compound("minecraft:stone", tags.plain("facing")),
            "Trim", (Supplier<Tag>) () -> tags.compound("material", tags.either(tags.plain("minecraft:a", "entry_1", "gold"), this::material), "pattern", tags.either(tags.plain("minecraft:a", "entry_1", "silence", "minecraft:host"), this::pattern)),
            "Trim", (Supplier<Tag>) () -> tags.compound("material", tags.either(tags.plain("minecraft:gold", "iron"), this::material), "pattern", tags.either(tags.plain("minecraft:entry_0", "entry_1"), this::pattern)),
            "Explosion", explosion, "Fireworks", (Supplier<Tag>) () -> tags.compound("Flight", number(), "Explosions", tags.list(explosion)),
            "Recipes", tags.list(tags.plain("minecraft:a", "b")),
            "LodestoneTracked", tags.bool(), "LodestonePos", (Supplier<Tag>) () -> tags.compound("X", number(), "Y", height(), "Z", number()),
            "LodestoneDimension", tags.plain("minecraft:overworld", "a", "A b"),
            "effects", tags.list(() -> tags.compound("id", tags.word(EFFECTS), "duration", number())), "CustomPotionEffects", tags.list(this::oldEffect),
            "CustomPotionEffects", tags.list(this::oldEffect),
            "instrument", tags.word("ponder_goat_horn", "dream_goat_horn", "a"),
            "AttributeModifiers", tags.list(this::modifier), "AttributeModifiers", tags.list(this::modifier),
            "pages", pages, "pages", pages, "filtered_pages", (Supplier<Tag>) () -> tags.compound("0", text(1), "1", tags.plain("page")),
            "title", tags.plain("title", "a title that is longer than the 32 that it may have"), "author", tags.plain("a"), "generation", number(), "resolved", tags.bool(), "filtered_title", tags.plain("b"),
            "Potion", tags.word("swiftness", "long_turtle_master", "a"), "CustomPotionColor", number(), "custom_potion_effects", tags.list(potionEffect(2)),
            "NoAI", tags.bool(), "Silent", tags.bool(), "Health", number(), "BucketVariantTag", number(), "HuntingCooldown", number(),
            "ChargedProjectiles", items, "Items", items, "Items", items, "Enchantments", enchantments, "StoredEnchantments", enchantments,
            "map", number(), "Decorations", tags.list(() -> tags.compound("id", tags.plain("+", "a"), "type", number(), "x", number(), "z", number(), "rot", number())),
            "SkullOwner", owner(), "CanPlaceOn", predicates, "CanDestroy", predicates, "plugin", tags.plain("a"),
            "VV|DataComponents", (Supplier<Tag>) this::backup, "VV|DataComponents", (Supplier<Tag>) this::backup,
        };
        return () -> {
            final var tag = new CompoundTag();
            for (int i = random.nextInt(depth > 1 ? 9 : 4); i > 0 && tags.hasRoom(); i--) {
                final int place = random.nextInt(all.length / 2) * 2;
                tags.put(tag, (String) all[place], all[place + 1]);
            }
            if (tags.oneIn(3)) tag.put("HideFlags", tags.oneIn(8) ? tags.number() : new IntTag(random.nextInt(256)));
            // What depends on others
            if (tag.contains("LodestonePos") && !tags.oneIn(4)) {
                tag.putBoolean("LodestoneTracked", tags.oneIn(2));
                tag.putString("LodestoneDimension", "minecraft:the_nether");
            }
            if (tag.contains("pages") && !tags.oneIn(4)) {
                tag.putString("title", "title");
                tag.putString("author", "a");
                if (tags.oneIn(2)) tag.put("filtered_pages", tags.compound("0", text(1), "1", tags.plain("page"), "2", tags.plain("other")));
            }
            return tag;
        };
    }

    /** An item in the tag of another one */
    private Supplier<Tag> stack(final int depth) {
        return () -> {
            final CompoundTag tag = tags.compound("Count", (Supplier<Tag>) () -> new ByteTag((byte) random.nextInt(-1, 70)), "tag", item(depth), "Slot", (Supplier<Tag>) () -> new ByteTag((byte) random.nextInt(-2, 30)));
            if (!tags.oneIn(12)) tag.put("id", tags.of(tags.items).get());
            if (tags.oneIn(12)) tag.putInt("VV|Id", random.nextInt(1300));
            return tag;
        };
    }

    private Supplier<Tag> owner() {
        final Supplier<Tag> properties = tags.list(() -> tags.compound("Value", tags.plain("dGV4dHVyZXM="), "Signature", tags.plain("signature")));
        return tags.either(tags.plain("name", "a name", "a name that is too long"),
            () -> tags.compound("Name", tags.plain("name", "a name"), "Id", uuid(), "Properties", (Supplier<Tag>) () -> tags.compound("textures", properties, "a", properties)));
    }

    /** What a block has beside its state: a banner, a head, a hive, a chest or a spawner */
    Supplier<Tag> block(final int depth) {
        final Supplier<Tag> items = depth <= 0 ? tags.list(CompoundTag::new) : tags.list(stack(depth - 1));
        final Supplier<Tag> item = tags.either(() -> tags.compound("id", tags.word("air")), stack(depth - 1));
        final Supplier<Tag> spawn = () -> tags.compound("entity", (Supplier<Tag>) () -> tags.compound("id", tags.of(tags.entities)));
        final Object[] all = {
            "Patterns", tags.list(() -> tags.compound("Pattern", tags.plain("bs", "flo", "cr", "moj", "a"), "Color", (Supplier<Tag>) () -> new IntTag(random.nextInt(-1, 17)))),
            "Patterns", tags.list(() -> tags.compound("Pattern", tags.plain("bs", "glb", "pig"), "Color", (Supplier<Tag>) () -> new IntTag(random.nextInt(16)))),
            "SkullOwner", owner(), "SkullOwner", owner(), "Lock", tags.plain("key"), "note_block_sound", tags.plain("minecraft:a", "A b"),
            "Bees", tags.list(() -> tags.compound("EntityData", (Supplier<Tag>) () -> tags.compound("id", tags.word("bee")), "TicksInHive", number(), "MinOccupationTicks", number())),
            "sherds", (Supplier<Tag>) () -> ListTag.of(List.of(tags.of(tags.items).get(), tags.of(tags.items).get(), new StringTag("minecraft:brick"), new StringTag("angler_pottery_sherd"))),
            "LootTable", tags.plain("a:b"), "LootTableSeed", number(), "Base", number(), "Items", items, "Items", items, "Items", items,
            "item", item, "RecordItem", item, "Book", item, "SpawnData", spawn, "spawn_data", spawn, "id", tags.of(tags.blockEntities), "CustomName", text(1),
        };
        return () -> {
            final var tag = new CompoundTag();
            for (int i = random.nextInt(5); i > 0 && tags.hasRoom(); i--) {
                final int place = random.nextInt(all.length / 2) * 2;
                tags.put(tag, (String) all[place], all[place + 1]);
            }
            return tag;
        };
    }

    private Tag predicate() {
        final StringBuilder predicate = new StringBuilder(tags.oneIn(3) ? tags.any("#minecraft:planks", "#test:all", "#a") : ((StringTag) tags.of(tags.blocks).get()).getValue());
        if (tags.oneIn(2)) predicate.append(tags.any("[facing=north, a = b]", "[]", "[a]", "[=]", "[a=b"));
        if (tags.oneIn(3)) predicate.append(tags.any("{a:1b,b:[\"c]\"]}", "{", "{a:{}} ", "{a}"));
        return new StringTag(predicate.toString());
    }

    private Tag modifier() {
        final CompoundTag tag = tags.compound("Slot", tags.plain("mainhand", "feet", "any", "body", "a"));
        final String[] names = {"generic.armor", "minecraft:generic.max_health", "horse.jump_strength", "generic.jump_strength", "player.block_interaction_range", "a"};
        if (!tags.oneIn(12)) tag.putString("AttributeName", tags.any(names));
        if (!tags.oneIn(12)) tag.putString("Name", tags.any("Weapon modifier", "a"));
        if (!tags.oneIn(12)) tag.put("Amount", tags.number());
        if (!tags.oneIn(12)) tag.put("UUID", uuid().get());
        tag.putInt("Operation", random.nextInt(tags.oneIn(12) ? 5 : 3));
        return tag;
    }

    private Supplier<Tag> potionEffect(final int depth) {
        final Supplier<Tag> hidden = () -> depth <= 0 ? new CompoundTag() : potionEffect(depth - 1).get();
        return () -> tags.compound("id", tags.word(EFFECTS), "amplifier", number(), "duration", number(), "ambient", tags.bool(), "show_particles", tags.bool(), "show_icon", tags.bool(), "hidden_effect", hidden);
    }

    /** As it was before 1.20.2 */
    private Tag oldEffect() {
        final CompoundTag tag = tags.compound("Amplifier", number(), "Duration", number(), "Ambient", tags.bool(), "ShowParticles", tags.bool(), "ShowIcon", tags.bool(),
            "HiddenEffect", (Supplier<Tag>) CompoundTag::new, "FactorCalculationData", (Supplier<Tag>) () -> tags.compound("a", number()));
        if (!tags.oneIn(8)) tag.putInt("Id", random.nextInt(tags.oneIn(8) ? 40 : 34));
        return tag;
    }

    private Tag material() {
        final CompoundTag tag = tags.compound("item_model_index", number(), "override_armor_materials", (Supplier<Tag>) () -> tags.compound("iron", tags.plain("a"), "minecraft:gold", tags.plain("b"), "3", tags.plain("c"), "33", tags.plain("d")));
        if (!tags.oneIn(12)) tag.putString("asset_name", "a");
        if (!tags.oneIn(12)) {
            final var item = tags.of(tags.items).get();
            tag.put("ingredient", knowsTrimItems ? item : new StringTag("minecraft:air"));
        }
        if (!tags.oneIn(12)) tag.put("description", tags.text(1, false));
        if (tags.oneIn(4)) tag.putInt("VV|Id", random.nextInt(1300));
        return tag;
    }

    private Tag pattern() {
        final CompoundTag tag = tags.compound("decal", tags.bool());
        if (!tags.oneIn(12)) tag.putString("assetId", "minecraft:a");
        if (!tags.oneIn(12)) tag.put("templateItem", tags.of(tags.items).get());
        if (!tags.oneIn(12)) tag.put("description", tags.text(1, false));
        return tag;
    }

    /** What the way back leaves for itself, which anybody can write */
    private Tag backup() {
        final Supplier<Tag> sound = tags.either(number(), () -> tags.compound("identifier", tags.of(tags.sounds), "fixed_range", number()));
        final Supplier<Tag> effect = () -> tags.compound("effect", number(), "amplifier", number(), "duration", number(), "hidden_effect", potionEffect(1));
        final Object[] all = {"instrument", (Supplier<Tag>) () -> tags.compound("sound_event", sound, "use_duration", number(), "range", number()),
            "pot_decorations", (Supplier<Tag>) () -> new IntArrayTag(new int[]{1, 2, 3, random.nextInt(1000)}), "enchantment_glint_override", tags.bool(), "hide_tooltip", tags.bool(),
            "intangible_projectile", (Supplier<Tag>) CompoundTag::new, "max_stack_size", number(), "max_damage", number(), "rarity", (Supplier<Tag>) () -> new IntTag(random.nextInt(4)),
            "food", (Supplier<Tag>) () -> tags.compound("nutrition", number(), "saturation", number(), "can_always_eat", tags.bool(), "eat_seconds", number(),
                "possible_effects", tags.list(() -> tags.compound("effect", effect, "probability", number()))),
            "fire_resistant", tags.bool(), "tool", (Supplier<Tag>) () -> tags.compound("default_mining_speed", number(), "damage_per_block", number(),
                "rules", tags.list(() -> tags.compound("blocks", tags.either(tags.plain("minecraft:a"), numbers(3)), "speed", number(), "correct_for_drops", tags.bool()))),
            "ominous_bottle_amplifier", number(), "banner_patterns", tags.list(() -> tags.compound("dye_color", (Supplier<Tag>) () -> new IntTag(random.nextInt(16)),
                "pattern", tags.either(number(), () -> tags.compound("asset_id", tags.plain("a:b"), "translation_key", tags.plain("c"))))),
            "trim", (Supplier<Tag>) () -> tags.compound("material", tags.either(() -> new IntTag(random.nextInt(9)), this::material), "pattern", number(), "show_in_tooltip", tags.bool())};
        final var tag = new CompoundTag();
        for (int i = random.nextInt(6); i > 0; i--) {
            final int place = random.nextInt(all.length / 2) * 2;
            tags.put(tag, (String) all[place], all[place + 1]);
        }
        return tag;
    }

    /** What stands in a text for an item: its tag is written as a word */
    CompoundTag shown(final int depth) {
        final CompoundTag tag = tags.compound("count", number());
        if (!tags.oneIn(25)) tag.put("id", tags.of(tags.items).get());
        if (tags.oneIn(20)) tag.putString("tag", tags.any("{", "a", "{a:1b"));
        else if (!tags.oneIn(4)) tag.putString("tag", SerializerVersion.V1_20_3.toSNBT(item(depth).get()));
        return tag;
    }

    /** All registries. Ids can have gaps, and one can come again. */
    CompoundTag registries() {
        final var all = new CompoundTag();
        for (final String name : REGISTRIES) {
            final boolean isNeeded = name.equals("dimension_type") || name.equals("worldgen/biome");
            if (!isNeeded && tags.oneIn(4)) continue;
            final var entries = new ListTag<>(CompoundTag.class);
            final int count = name.equals("dimension_type") ? DIMENSIONS.size() : name.equals("damage_type") ? random.nextInt(8) : isNeeded ? random.nextInt(1, 80) : random.nextInt(tags.oneIn(12) ? 0 : 1, 5);
            final boolean hasGaps = !name.equals("damage_type") && tags.oneIn(6);
            for (int id = 0; id < count; id++) {
                final var entry = new CompoundTag();
                entry.putString("name", name.equals("dimension_type") ? DIMENSIONS.get(id) : name.equals("damage_type") ? (tags.oneIn(3) ? tags.any("outside_border", "minecraft:generic_kill", "minecraft:outside_border") : tags.any("arrow", "minecraft:cactus", "minecraft:spit", "a:b") + (tags.oneIn(2) ? id : ""))
                    : name.equals("trim_material") ? tags.any("minecraft:gold", "iron", "minecraft:entry_") + (tags.oneIn(2) ? id : "") : "minecraft:entry_" + id);
                entry.putInt("id", hasGaps ? id * 2 + 1 : id);
                entry.put("element", element(name));
                entries.add(entry);
                if (tags.oneIn(30)) entries.add(entry.copy());
            }
            final var registry = new CompoundTag();
            registry.putString("type", "minecraft:" + name);
            registry.put("value", entries);
            all.put(tags.oneIn(8) ? name : "minecraft:" + name, registry);
        }
        return all;
    }

    private Tag element(final String registry) {
        tags.fill();
        switch (registry) {
            case "dimension_type" -> {
                final CompoundTag tag = tags.dimension(16 * random.nextInt(-4, 4), 16 * random.nextInt(1, 17));
                final Supplier<Tag> range = () -> {
                    final var value = new CompoundTag();
                    value.putInt("min_inclusive", random.nextInt(8));
                    value.putInt("max_inclusive", random.nextInt(8));
                    final var light = new CompoundTag();
                    light.putString("type", "minecraft:uniform");
                    light.put("value", value);
                    return light;
                };
                if (!tags.oneIn(4)) tag.put("monster_spawn_light_level", range.get());
                // A tag since 1.18.2
                if (!tags.oneIn(4)) tag.putString("infiniburn", tags.any("#minecraft:infiniburn_overworld", "minecraft:infiniburn_nether"));
                if (!tags.oneIn(400)) tag.putInt("logical_height", 16 * random.nextInt(1, 25));
                if (tags.oneIn(2)) tag.putFloat("ambient_light", random.nextInt(2) / 2F);
                if (tags.oneIn(2)) tag.putDouble("coordinate_scale", random.nextInt(1, 9));
                return tag;
            }
            case "worldgen/biome" -> {
                final Supplier<Tag> sound = () -> tags.compound("sound", tags.of(tags.sounds));
                final CompoundTag effects = tags.compound("mood_sound", sound, "additions_sound", sound, "music", sound, "ambient_sound", tags.of(tags.sounds), "sky_color", number());
                if (tags.oneIn(3)) {
                    final CompoundTag options = tags.compound("value", number(), "fromColor", number(), "toColor", number(), "scale", number());
                    options.put("type", tags.word("block", "block_marker", "falling_dust", "item", "dust_color_transition", "entity_effect", "ash").get());
                    final var particle = new CompoundTag();
                    particle.put("options", options);
                    effects.put("particle", particle);
                }
                // Around those at which a step makes it a bit colder
                final CompoundTag tag = tags.compound("temperature", tags.either(number(), () -> new FloatTag(tags.any(0.15F, 0.16F, 0.2F, 0.25F, 0.3F, 0.46F, 0.47F, 0.5F))));
                // Another word for it since 1.19.4
                if (!tags.oneIn(400)) tag.putString("precipitation", tags.any("none", "rain", "snow"));
                if (!tags.oneIn(400)) tag.putBoolean("has_precipitation", tags.oneIn(2));
                tag.put("effects", effects);
                // Until 1.18.2
                if (!tags.oneIn(400)) tag.putString("category", tags.any("mountain", "none", "underground"));
                return tag;
            }
            case "chat_type" -> {
                final Supplier<Tag> parameters = tags.list(tags.word("sender", "content", "target", "team_name", "a"));
                final Supplier<Tag> style = () -> tags.compound("color", tags.word("gray", "a"), "bold", tags.bool(), "italic", number());
                final Supplier<Tag> look = () -> {
                    final CompoundTag tag = tags.compound("parameters", parameters, "parameters", parameters, "parameters", number(), "style", style);
                    if (!tags.oneIn(20)) tag.putString("translation_key", tags.any("chat.type.text", "a \"%s\""));
                    // Around all of that until 1.19
                    if (tags.oneIn(2)) tag.put("decoration", tag.copy());
                    return tag;
                };
                final CompoundTag tag = tags.compound("narration", look, "overlay", look);
                if (!tags.oneIn(12)) tag.put("chat", look.get());
                return tag;
            }
            case "trim_pattern" -> {
                final CompoundTag tag = tags.compound("description", (Supplier<Tag>) () -> tags.text(1, false), "a", number());
                if (!tags.oneIn(60)) tag.putString("template_item", tags.any("host", "minecraft:raiser", "silence", "minecraft:eye") + "_armor_trim_smithing_template");
                return tag;
            }
            default -> {
                return tags.compound("description", (Supplier<Tag>) () -> tags.text(1, false), "a", number());
            }
        }
    }
}
