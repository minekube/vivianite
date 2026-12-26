import com.viaversion.viaversion.api.data.BiMappings;
import com.viaversion.viaversion.api.data.FullMappings;
import com.viaversion.viaversion.api.data.MappingData;
import com.viaversion.viaversion.api.data.MappingDataBase;
import com.viaversion.viaversion.api.minecraft.RegistryType;
import com.viaversion.viaversion.api.minecraft.TagData;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viabackwards.api.data.BackwardsMappingData;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;

/** What Via knows about ids and names after it has loaded, a hash for each registry */
final class Mappings {
    /** The fields of MappingDataBase, with the names that Rust has for them */
    private static final Map<String, String> REGISTRIES = new TreeMap<>(Map.ofEntries(
        Map.entry("blockStateMappings", "block_states"), Map.entry("blockMappings", "blocks"), Map.entry("itemMappings", "items"),
        Map.entry("soundMappings", "sounds"), Map.entry("entityMappings", "entities"), Map.entry("particleMappings", "particles"),
        Map.entry("argumentTypeMappings", "argument_types"), Map.entry("slotDisplayMappings", "slot_displays"),
        Map.entry("recipeSerializerMappings", "recipe_serializers"), Map.entry("itemDataSerializerMappings", "data_components"),
        Map.entry("attributeMappings", "attributes"), Map.entry("blockEntityMappings", "block_entities"),
        Map.entry("statisticsMappings", "statistics"), Map.entry("menuMappings", "menus"), Map.entry("enchantmentMappings", "enchantments"),
        Map.entry("paintingMappings", "paintings"), Map.entry("fluidMappings", "fluids"), Map.entry("mobEffectMappings", "mob_effects"),
        Map.entry("potionMappings", "potions")));

    private Mappings() {
    }

    /** {@code <ViaVersion|ViaBackwards|ViaRewind> <from> <to> <registry> <hash>} */
    static void write(final Path file, final ProtocolManager manager) throws Exception {
        final Map<String, MappingData> all = new TreeMap<>();
        for (final var protocol : manager.getProtocols()) {
            final MappingData data = protocol.getMappingData();
            if (data == null) continue;
            final String owner = protocol.getClass().getName().contains("viabackwards") ? "ViaBackwards"
                : protocol.getClass().getName().contains("viarewind") ? "ViaRewind" : "ViaVersion";
            all.put(owner + " " + Tables.field(MappingDataBase.class, "unmappedVersion").get(data)
                + " " + Tables.field(MappingDataBase.class, "mappedVersion").get(data), data);
        }
        try (var out = new Answers(file)) {
            for (final var entry : all.entrySet()) {
                final MappingData data = entry.getValue();
                for (final var registry : REGISTRIES.entrySet()) {
                    final var mappings = (com.viaversion.viaversion.api.data.Mappings) Tables.field(MappingDataBase.class, registry.getKey()).get(data);
                    if (mappings == null) continue;
                    final boolean isAskedForBack = mappings instanceof BiMappings || WITH_BACK.contains(registry.getKey());
                    out.line(entry.getKey(), registry.getValue(), hash(mappings, isAskedForBack));
                }
                for (final RegistryType type : List.of(RegistryType.ITEM, RegistryType.BLOCK, RegistryType.ENTITY, RegistryType.FLUID)) {
                    final List<TagData> tags = data.getTags(type);
                    if (tags == null) continue;
                    final Hash hash = new Hash();
                    for (final TagData tag : tags) {
                        hash.add(tag.identifier());
                        hash.add(tag.entries().length);
                        for (final int id : tag.entries()) hash.add(id);
                    }
                    out.line(entry.getKey(), "tags/" + type.identifier(), hash);
                }
                if (data.changedBlocks() != null) {
                    final Hash hash = new Hash();
                    data.changedBlocks().intStream().sorted().forEach(hash::add);
                    out.line(entry.getKey(), "changed_blocks", hash);
                }
                if (data.changedEnvironmentAttributes() != null) {
                    final Hash hash = new Hash();
                    new TreeSet<>(data.changedEnvironmentAttributes()).forEach(hash::add);
                    out.line(entry.getKey(), "changed_environment_attributes", hash);
                }
                if (data instanceof BackwardsMappingData backwards && backwards.getBackwardsItemMappings() != null) {
                    final Hash hash = new Hash();
                    for (final int id : backwards.getBackwardsItemMappings().keySet().intStream().sorted().toArray()) {
                        hash.add(id);
                        hash.add(backwards.getMappedItem(id).customModelData());
                    }
                    out.line(entry.getKey(), "custom_models", hash);
                }
            }
        }
    }

    /** Plain mappings that Java turns around when it needs that */
    private static final Set<String> WITH_BACK = Set.of("mobEffectMappings", "potionMappings");

    private static Hash hash(final com.viaversion.viaversion.api.data.Mappings mappings, final boolean isAskedForBack) {
        final Hash hash = new Hash();
        final int size = Math.min(mappings.size(), 1 << 17);
        hash.add(mappings.isIdentity() ? 1 : 0);
        for (int id = -1; id <= size; id++) hash.add(mappings.getNewId(id));
        if (isAskedForBack) {
            final var back = mappings.inverse();
            for (int id = -1; id <= mappings.mappedSize(); id++) hash.add(back.getNewId(id));
        }
        if (mappings instanceof FullMappings full) {
            for (int id = 0; id <= mappings.size(); id++) {
                final String name = full.identifier(id);
                hash.add(name);
                if (name == null) continue;
                hash.add(full.id(name));
                hash.add(full.mappedIdentifier(name));
            }
            for (int id = 0; id <= mappings.mappedSize(); id++) {
                final String name = full.mappedIdentifier(id);
                hash.add(name);
                if (name == null) continue;
                hash.add(full.mappedId(name));
                hash.add(full.identifier(name));
            }
        }
        return hash;
    }

    /** FNV-1a with 64 bits */
    private static final class Hash {
        private long value = 0xcbf29ce484222325L;

        private void add(final byte[] bytes) {
            for (final byte it : bytes) value = (value ^ (it & 0xff)) * 0x100000001b3L;
        }

        void add(final int number) {
            add(new byte[]{(byte) number, (byte) (number >> 8), (byte) (number >> 16), (byte) (number >> 24)});
        }

        /** Without the namespace, as the tables have it */
        void add(final String text) {
            add(text == null ? new byte[]{0} : (text.startsWith("minecraft:") ? text.substring(10) : text).getBytes(StandardCharsets.UTF_8));
            add(-1);
        }

        @Override
        public String toString() {
            return Long.toHexString(value);
        }
    }
}
