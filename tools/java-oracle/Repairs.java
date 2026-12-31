import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.minecraft.entitydata.EntityData;
import com.viaversion.viaversion.util.Copyable;
import java.util.ArrayList;
import java.util.List;

/** What {@link Patches} puts into classes of Via */
public final class Repairs {
    private Repairs() {}

    /** Data of an entity that later steps can change without changing those that are kept */
    public static List<EntityData> copy(final List<EntityData> all) {
        final List<EntityData> copies = new ArrayList<>();
        for (final EntityData it : all) copies.add(new EntityData(it.id(), it.dataType(), it.value() instanceof final Tag tag ? tag.copy() : Copyable.copy(it.value())));
        return copies;
    }

    /** What stands in a compound because the list has several kinds of tags, as if it had been read */
    public static Object unwrap(final Object tag) {
        return tag instanceof final CompoundTag compound && compound.size() == 1 && compound.contains("") ? compound.get("") : tag;
    }
}
