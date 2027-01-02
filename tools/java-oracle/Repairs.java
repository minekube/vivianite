import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.minecraft.entitydata.EntityData;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.minecraft.item.data.BlockStateProperties;
import com.viaversion.viaversion.util.Copyable;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** What {@link Patches} puts into classes of Via */
public final class Repairs {
    private Repairs() {}

    /** Data of an entity that later steps can change without changing those that are kept */
    public static List<EntityData> copy(final List<EntityData> all) {
        final List<EntityData> copies = new ArrayList<>();
        for (final EntityData it : all) copies.add(new EntityData(it.id(), it.dataType(), it.value() instanceof final Tag tag ? tag.copy() : Copyable.copy(it.value())));
        return copies;
    }

    /** What an entity wears, in the same order */
    public static Map<Byte, Item> copy(final Map<Byte, Item> worn) {
        final Map<Byte, Item> copies = new HashMap<>();
        worn.forEach((slot, item) -> copies.put(slot, copy(item)));
        return copies;
    }

    public static Item copy(final Item item) {
        return item == null ? null : item.copy();
    }

    /** Registries that later steps can change without changing those that are kept */
    public static CompoundTag copy(final CompoundTag registries) {
        return registries.copy();
    }

    /** One entry after the other, so that the map grows like the first one */
    public static BlockStateProperties copy(final BlockStateProperties states) {
        final Map<String, String> copy = new HashMap<>();
        states.properties().forEach(copy::put);
        return new BlockStateProperties(copy);
    }

    /** What stands in a compound because the list has several kinds of tags, as if it had been read */
    public static Object unwrap(final Object tag) {
        return tag instanceof final CompoundTag compound && compound.size() == 1 && compound.contains("") ? compound.get("") : tag;
    }

    public static byte[] copy(final byte[] light) {
        return light.clone();
    }
}
