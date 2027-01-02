import com.viaversion.nbt.tag.ByteTag;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.IntArrayTag;
import com.viaversion.nbt.tag.IntTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.Holder;
import com.viaversion.viaversion.api.minecraft.data.StructuredData;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataContainer;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataKey;
import com.viaversion.viaversion.api.minecraft.item.DataItem;
import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import com.viaversion.viaversion.api.minecraft.item.HashedStructuredItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.minecraft.item.data.trim.ArmorTrim1_20_5;
import com.viaversion.viaversion.api.minecraft.item.data.trim.ArmorTrimMaterial1_20_5;
import com.viaversion.viaversion.api.minecraft.item.data.trim.ArmorTrimPattern;
import com.viaversion.viaversion.api.minecraft.item.StructuredItem;
import com.viaversion.viaversion.api.data.MappingData;
import com.viaversion.viaversion.api.protocol.Protocol;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.types.version.VersionedTypesHolder;
import com.viaversion.viaversion.data.item.ItemHasherBase;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.Protocol1_20_3To1_20_5;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.rewriter.ComponentRewriter1_20_5;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.random.RandomGenerator;

/** Items as a server sends them. Of random bytes the components are seldom right, and the ones that matter are rare. */
final class Items {
    /** What steps do something with, or what has other items in it */
    private static final Set<String> OFTEN = Set.of("tooltip_display", "dispense_behavior", "consumable", "equippable", "damage", "max_damage",
        "unbreakable", "container", "bundle_contents", "charged_projectiles", "use_remainder", "custom_name", "item_name", "lore", "written_book_content", "lock",
        "custom_model_data", "instrument", "jukebox_playable", "enchantments", "attribute_modifiers", "can_break", "profile", "trim",
        "map_decorations", "sign_text_front", "sign_text_back", "pot_decorations", "swing_animation", "attack_animation", "interact_animation", "map_color",
        "mob_visibility", "compostable", "cooking_fuel", "brewing_fuel", "death_protection", "block_transformer",
        "damage_resistant", "damage_type", "provides_trim_material", "provides_banner_patterns", "blocks_attacks", "kinetic_weapon",
        "tropical_fish_pattern", "stored_enchantments", "tool", "weapon", "dyed_color", "can_place_on", "food", "banner_patterns", "container_loot", "fireworks", "hide_additional_tooltip", "hide_tooltip", "bucket_entity_data");
    /** What some items can take before they break, and one less */
    private static final int[] DAMAGES = {58, 59, 130, 131, 249, 250, 1560, 1561, 2030, 2031, 64, 63, 336, 335};
    /** With the types that the client has */
    private final Protocol<?, ?, ?, ?> atClient;
    private final VersionedTypesHolder server;
    private final int count;
    /** For servers whose items have no components */
    private final Before1_20_5 before;
    private final Type<Item> ofServer;
    private final RandomGenerator random;
    private final List<Dictionary> dictionaries;
    private final Tags tags;
    private final List<StructuredDataKey<?>> often = new ArrayList<>();
    private final List<String> backups = new ArrayList<>();
    private final List<Integer> ownNames = new ArrayList<>();
    private final List<Integer> maps = new ArrayList<>();
    private static final List<String> DECORATIONS = List.of("red_x", "monument", "mansion", "trial_chambers", "village_desert", "jungle_temple", "swamp_hut",
        "ancient_city", "desert_pyramid", "ocean_ruin_warm", "mineshaft", "abandoned_camp");
    private int components;
    private int depth;

    private Items(final Protocol<?, ?, ?, ?> atClient, final Protocol<?, ?, ?, ?> atServer, final MappingData data, final RandomGenerator random, final List<Dictionary> dictionaries, final Tags tags, final Before1_20_5 before) {
        this.atClient = atClient;
        this.server = atServer.types();
        this.before = before;
        this.ofServer = atServer.getItemRewriter().itemType();
        this.count = data.getItemMappings().size();
        this.random = random;
        this.dictionaries = dictionaries;
        this.tags = tags;
        final var names = data.getFullItemMappings();
        for (int id = 0; names != null && id < names.size(); id++) if (names.identifier(id) != null) {
            if (List.of(Tags.OWN_NAMES).contains(names.identifier(id).replace("minecraft:", ""))) ownNames.add(id);
            if (!names.identifier(id).endsWith("_map")) continue;
            maps.add(id);
            if (names.identifier(id).endsWith("abandoned_camp_map")) maps.addAll(Collections.nCopies(5, id));
        }
        for (; before == null && server.structuredData().key(components) != null; components++) {
            final String name = server.structuredData().key(components).identifier();
            if (OFTEN.contains(name) || name.endsWith("variant")) often.add(server.structuredData().key(components));
            if (name.equals("attribute_modifiers") || name.equals("equippable")) often.addAll(Collections.nCopies(2, server.structuredData().key(components)));
            if (name.equals("damage")) often.addAll(Collections.nCopies(3, server.structuredData().key(components)));
        }
    }

    /** {@code null} if no step has items with components */
    static Items of(final List<? extends Protocol<?, ?, ?, ?>> path, final RandomGenerator random, final List<Dictionary> dictionaries, final Tags tags, final Before1_20_5 before) {
        final var changing = path.stream().filter(it -> it.getItemRewriter() != null && (it.types() != null && it.mappedTypes() != null || before != null && it.getItemRewriter().mappedItemType() != null)).toList();
        if (changing.isEmpty()) return null;
        // The steps between 1.17 and 1.17.1 have the items of the next one
        final var data = path.reversed().stream().map(Protocol::getMappingData).filter(it -> it != null && it.getItemMappings() != null).findFirst()
            .orElse(com.viaversion.viaversion.protocols.v1_17_1to1_18.Protocol1_17_1To1_18.MAPPINGS);
        final var items = new Items(changing.getFirst(), changing.getLast(), data, random, dictionaries, tags, before);
        changing.stream().map(it -> it.getClass().getSimpleName()).forEach(it -> {
            items.backups.add("VV|" + it);
            items.backups.add("VB|" + it);
        });
        return items;
    }

    private boolean oneIn(final int times) {
        return random.nextInt(times) == 0;
    }

    Item any() {
        if (before != null) return old();
        if (oneIn(10)) return StructuredItem.empty();
        final var container = new StructuredDataContainer();
        if (!maps.isEmpty() && oneIn(8)) return map(container);
        final boolean hasOwnName = !ownNames.isEmpty() && oneIn(12);
        final int id = hasOwnName ? ownNames.get(random.nextInt(ownNames.size())) : oneIn(10) ? random.nextInt(0, count + 5) : random.nextInt(1, count);
        for (int key = 0; key < components && hasOwnName; key++) {
            if (server.structuredData().key(key).identifier().equals("item_name")) put(container, server.structuredData().key(key), key, tags.text(1, false));
        }
        depth++;
        for (int i = random.nextInt(depth > 1 ? 3 : 8); i > 0; i--) add(container);
        depth--;
        return new StructuredItem(id, oneIn(3) ? random.nextInt(1, 100) : 1, container);
    }

    /** One in a text of 1.20.5, with the names that Via gives to components. {@code null} if there is none for something in it. */
    CompoundTag shown(final UserConnection session) {
        if (depth > 0) return null;
        final var item = any();
        final var names = com.viaversion.viaversion.api.Via.getManager().getProtocolManager().getProtocol(Protocol1_20_3To1_20_5.class);
        final var name = names.getMappingData().getFullItemMappings().mappedIdentifier(item.identifier());
        final var tag = new CompoundTag();
        if (name == null) return null;
        tag.putString("id", name);
        tag.putInt("count", item.amount());
        try {
            tag.put("components", ((ComponentRewriter1_20_5<?>) names.getComponentRewriter()).toTag(session, item.dataContainer().data()));
            com.viaversion.viaversion.api.type.Types.TRUSTED_COMPOUND_TAG.write(Unpooled.buffer(), tag); // Numbers without a name are null
        } catch (final RuntimeException e) {
            return null;
        }
        return tag;
    }

    /** With a tag that says what it is. Some ids are looked at. */
    private Item old() {
        if (oneIn(10)) return null;
        final int id = oneIn(4) ? SEEN[random.nextInt(SEEN.length)] : random.nextInt(count);
        tags.fill();
        final var tag = oneIn(8) ? null : (CompoundTag) before.item(depth > 0 ? 1 : 3).get();
        return new DataItem(id, (byte) (oneIn(3) ? random.nextInt(1, 100) : 1), tag);
    }

    /** A bundle, a book to write in, one that was written, and a potion in 1.20.3, and a book that was written in 1.20.2 */
    private static final int[] SEEN = {927, 1085, 1086, 1086, 998, 1047, 1047};

    /** One of the many maps, with a name or not, which some steps give them */
    private Item map(final StructuredDataContainer container) {
        final var name = new CompoundTag();
        name.putString("translate", oneIn(6) ? "a" : "filled_map." + (oneIn(4) ? "monument" : "swamp_abandoned_camp"));
        final var custom = customData();
        if (!oneIn(4)) custom.put(backups.get(random.nextInt(backups.size())) + "|added_custom_name", new ByteTag((byte) 1));
        for (int id = 0; id < components; id++) {
            final var key = server.structuredData().key(id);
            switch (key.identifier()) {
                case "custom_data" -> { if (!oneIn(3)) put(container, key, id, custom); }
                case "custom_name" -> { if (!oneIn(3)) put(container, key, id, name.copy()); }
                case "item_name" -> { if (!oneIn(3)) put(container, key, id, name); }
                default -> { }
            }
        }
        add(container);
        return new StructuredItem(maps.get(random.nextInt(maps.size())), 1, container);
    }

    void write(final ByteBuf output, final boolean isTemplate) {
        if (before != null) ofServer.write(output, any());
        else (isTemplate ? server.itemTemplate() : server.item()).write(output, any());
    }

    private void add(final StructuredDataContainer container) {
        if (oneIn(6)) {
            for (int id = 0; id < components; id++) {
                final var key = server.structuredData().key(id);
                if (key.identifier().equals("custom_data")) put(container, key, id, customData());
            }
            return;
        }
        final StructuredDataKey<?> key = oneIn(3) ? server.structuredData().key(random.nextInt(components)) : often.get(random.nextInt(often.size()));
        for (int id = 0; id < components; id++) {
            if (server.structuredData().key(id) != key) continue;
            if (oneIn(12)) {
                container.data().put(key, StructuredData.empty(key, id));
                return;
            }
            if (key.identifier().endsWith("damage") && !oneIn(4)) {
                final int value = oneIn(2) ? random.nextInt(1, 4) : DAMAGES[random.nextInt(DAMAGES.length)];
                put(container, key, id, value);
                // Both together, around the point where the item breaks
                for (int other = 0; other < components; other++) {
                    final var second = server.structuredData().key(other);
                    if (key.identifier().equals("damage") && second.identifier().equals("max_damage") && oneIn(2)) put(container, second, other, value + random.nextInt(-1, 2));
                }
                return;
            }
            if (key.identifier().equals("map_decorations")) {
                put(container, key, id, tags.mapDecorations(DECORATIONS));
                return;
            }
            if (key.identifier().equals("bucket_entity_data") && !oneIn(4)) {
                final var fish = new CompoundTag();
                fish.putInt("BucketVariantTag", random.nextInt());
                put(container, key, id, fish);
                return;
            }
            if (key.identifier().equals("tooltip_display") && !oneIn(4)) {
                // The default attributes of an item can only be hidden in this way
                final var hidden = new com.viaversion.viaversion.libs.fastutil.ints.IntLinkedOpenHashSet();
                for (int other = 0; other < components; other++) if (oneIn(20) || server.structuredData().key(other).identifier().equals("attribute_modifiers") && !oneIn(3)) hidden.add(other);
                put(container, key, id, new com.viaversion.viaversion.api.minecraft.item.data.TooltipDisplay(oneIn(2) && key == StructuredDataKey.TOOLTIP_DISPLAY26_4, oneIn(2), hidden));
                return;
            }
            if (key.type() == com.viaversion.viaversion.api.minecraft.item.data.AdventureModePredicate.TYPE1_20_5 && oneIn(2)) {
                final var blocks = oneIn(2) ? com.viaversion.viaversion.api.minecraft.HolderSet.of(tags.any("minecraft:planks", "test:all")) : com.viaversion.viaversion.api.minecraft.HolderSet.of(new int[]{random.nextInt(900), 1});
                final var states = new ArrayList<com.viaversion.viaversion.api.minecraft.item.data.StatePropertyMatcher>();
                for (int i = random.nextInt(4); i > 0; i--) states.add(new com.viaversion.viaversion.api.minecraft.item.data.StatePropertyMatcher(tags.any("facing", "a"), oneIn(3)
                    ? com.viaversion.viaversion.util.Either.right(new com.viaversion.viaversion.api.minecraft.item.data.StatePropertyMatcher.RangedMatcher("1", null)) : com.viaversion.viaversion.util.Either.left("north")));
                final CompoundTag about = oneIn(2) ? null : new CompoundTag();
                if (about != null && oneIn(2)) about.putInt("a", 1);
                final var predicate = new com.viaversion.viaversion.api.minecraft.item.data.BlockPredicate(blocks, oneIn(3) ? null : states.toArray(com.viaversion.viaversion.api.minecraft.item.data.StatePropertyMatcher[]::new), about);
                put(container, key, id, new com.viaversion.viaversion.api.minecraft.item.data.AdventureModePredicate(new com.viaversion.viaversion.api.minecraft.item.data.BlockPredicate[]{predicate}, oneIn(2)));
                return;
            }
            if (key.identifier().equals("pot_decorations") && kindOfSherds(key) && !oneIn(4)) {
                put(container, key, id, new com.viaversion.viaversion.api.minecraft.item.data.PotDecorations1_20_5(random.ints(4, 1, oneIn(3) ? count + 200 : count).toArray()));
                return;
            }
            if (key.identifier().equals("container_loot") && !oneIn(4)) {
                final var loot = new CompoundTag();
                if (!oneIn(4)) loot.putString("loot_table", "minecraft:chests/simple_dungeon");
                if (!oneIn(4)) loot.putLong("loot_table_seed", random.nextInt(5));
                put(container, key, id, loot);
                return;
            }
            final Class<?> kind = key.type().getOutputClass();
            if ((kind == Item.class || kind == Item[].class) && depth <= 2 && !oneIn(4)) {
                final var inside = new Item[kind == Item.class ? 1 : random.nextInt(1, 4)];
                Arrays.setAll(inside, it -> any());
                put(container, key, id, kind == Item.class ? inside[0] : inside);
                try {
                    container.data().get(key).write(Unpooled.buffer());
                    return;
                } catch (final RuntimeException e) {
                    container.data().remove(key); // Not everything can be empty
                }
            }
            // Half of the made up values fail
            for (int tries = 0; tries < 8; tries++) {
                try {
                    final var input = new Inventing(random, 1000, dictionaries, tags, depth > 2 ? null : this).withNamesFor(key.identifier());
                    // Without an id, which is rare otherwise
                    if (oneIn(3) && (key.identifier().endsWith("variant") || key.identifier().equals("trim"))) input.writeByte(0);
                    else if (oneIn(3) && key.identifier().equals("provides_trim_material")) input.writeBytes(new byte[]{1, 0});
                    final Object value = key.type().readTrackingDepth(input);
                    if (value == null) continue; // A tag that isn't there, which no server sends and we don't change into a text (decision 70)
                    put(container, key, id, value instanceof ArmorTrim1_20_5 trim && !knowsTrimItems ? withoutItems(trim) : value);
                    container.data().get(key).write(Unpooled.buffer());
                    // Java fails for a bee that is nothing, but only where it copies it
                    container.data().get(key).copy();
                    return;
                } catch (final RuntimeException | StackOverflowError | OutOfMemoryError e) { // Made up lengths can be huge
                    container.data().remove(key);
                }
            }
        }
    }

    /** Whether they are ids and not whole items */
    private static boolean kindOfSherds(final StructuredDataKey<?> key) {
        return key.type().getOutputClass() == com.viaversion.viaversion.api.minecraft.item.data.PotDecorations1_20_5.class;
    }

    /** Clients before 1.21.5 get the items of a trim too */
    boolean knowsTrimItems;

    /** The items of a trim, which clients since 1.21.5 don't get. Java still knows them when such a client clicks on it, we don't (decision 52). */
    private static ArmorTrim1_20_5 withoutItems(final ArmorTrim1_20_5 trim) {
        final var material = trim.material();
        final var pattern = trim.pattern();
        return new ArmorTrim1_20_5(material.isDirect() ? Holder.of(new ArmorTrimMaterial1_20_5(material.value().assetName(), 0, 0F,
            material.value().overrideArmorMaterials(), material.value().description())) : material,
            pattern.isDirect() ? Holder.of(new ArmorTrimPattern(pattern.value().assetName(), pattern.value().description(), pattern.value().decal())) : pattern,
            trim.showInTooltip());
    }

    @SuppressWarnings("unchecked")
    private static <T> void put(final StructuredDataContainer container, final StructuredDataKey<T> key, final int id, final Object value) {
        container.data().put(key, StructuredData.of(key, (T) value, id));
    }

    /** With what steps leave in it, which could also come from another Via behind this one, or from somebody who pretends to be one */
    private CompoundTag customData() {
        final var tag = new CompoundTag();
        if (oneIn(2)) tag.put("plugin", new StringTag("a"));
        if (oneIn(6)) tag.put("VV|custom_data", new ByteTag((byte) 1));
        if (oneIn(8)) tag.put("VB|injected_cmd", new ByteTag((byte) 1));
        final String step = backups.get(random.nextInt(backups.size()));
        if (oneIn(6)) tag.put(step + "|damage", new IntTag(3));
        if (oneIn(6)) tag.put(step + "|id", new IntTag(random.nextInt(count)));
        if (oneIn(6)) {
            final var modifier = new CompoundTag();
            modifier.putInt("attribute", random.nextInt(30));
            modifier.putString("id", "a:b");
            modifier.putDouble("amount", random.nextInt(5));
            modifier.putInt("operation", random.nextInt(3));
            modifier.putInt("slot", random.nextInt(8));
            tag.put(step + "|hidden_attribute_modifiers", new ListTag<>(List.of(modifier)));
        }
        if (oneIn(4)) {
            final var hashes = new CompoundTag();
            if (!oneIn(8)) hashes.putInt("id", random.nextInt(oneIn(8) ? count * 2 : count));
            if (!oneIn(8)) hashes.putString("backup_tag", step);
            for (int i = random.nextInt(3); i > 0; i--) hashes.putInt(Integer.toString(random.nextInt(oneIn(8) ? 300 : components)), random.nextInt());
            if (!oneIn(4)) hashes.put("removed", new IntArrayTag(new int[]{random.nextInt(oneIn(8) ? 300 : components)}));
            tag.put("VV|original_hashes", hashes);
        }
        return tag;
    }

    /** Somebody in creative mode can take something away, also from what a step has left for itself */
    Item changed(final Item item) {
        if (item == null || item.isEmpty()) return item;
        final Item changed = item.copy();
        if (changed instanceof DataItem) {
            if (oneIn(3) && changed.tag() != null) takeAway(changed.tag());
            return changed;
        }
        final var components = changed.dataContainer();
        final var known = List.copyOf(components.data().keySet());
        if (oneIn(3) && !known.isEmpty()) components.data().remove(known.get(random.nextInt(known.size())));
        // What a step puts back from its own data if it isn't there any more
        if (oneIn(3)) components.data().keySet().removeIf(it -> it.identifier().equals("attribute_modifiers"));
        final CompoundTag custom = components.get(StructuredDataKey.CUSTOM_DATA);
        if (oneIn(3) && custom != null) takeAway(custom);
        return changed;
    }

    private void takeAway(final CompoundTag tag) {
        if (tag.isEmpty()) return;
        final String key = List.copyOf(tag.keySet()).get(random.nextInt(tag.size()));
        if (tag.get(key) instanceof final CompoundTag inside && !oneIn(6)) takeAway(inside);
        else if (oneIn(3) && !key.equals("item")) tag.put(key, new ByteTag((byte) 1)); // That of a trim, see withoutItems
        else tag.remove(key);
    }

    Type<Item> ofClient() {
        return atClient.getItemRewriter().mappedItemType();
    }

    /** What an empty slot is to the client */
    Item nothing() {
        return ofClient() == com.viaversion.viaversion.api.type.Types.ITEM1_20_2 ? null : StructuredItem.empty();
    }

    Type<Item> ofClientWithLengths() {
        return atClient.mappedTypes().lengthPrefixedItem();
    }

    /** What the client says about an item that it has. {@code null} if it can't have it, as something in it was never sent. */
    HashedItem hashed(final UserConnection session, final Item item) {
        if (item.isEmpty()) return HashedStructuredItem.empty();
        final HashedItem hashed;
        try {
            hashed = new ItemHasherBase(atClient, session).toHashedItem(item, true);
        } catch (final RuntimeException e) {
            return null;
        }
        // The client knows the hashes that Via doesn't
        hashed.dataHashesById().int2IntEntrySet().forEach(it -> {
            if (it.getIntValue() == ItemHasherBase.UNKNOWN_HASH) it.setValue(1234);
        });
        return hashed;
    }
}
