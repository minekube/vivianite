import com.viaversion.viabackwards.ViaBackwards;
import com.viaversion.viarewind.ViaRewind;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.configuration.AbstractViaConfig;
import com.viaversion.viaversion.protocols.v1_20_3to1_20_5.Protocol1_20_3To1_20_5;
import java.util.List;

/** What is not the default of Via */
final class Settings {
    private Settings() {
    }

    /** {@code emulate-26_3-biome-zoom} */
    static void zoomBiomes(final boolean zooms) {
        set("emulate26_3BiomeZoom", zooms);
    }

    /** {@code ignore-1_20_5-1_21_4-click-items}, which is on otherwise */
    static void readClicks(final boolean reads) {
        set("ignore1_20_5To1_21_4ClickItems", !reads);
    }

    /** What ViaProxy sets, and with it vialite. Without {@code 1_13-tab-complete-delay}, decision 158 */
    static void viaProxy(final boolean isSet) {
        zoomBiomes(false);
        readClicks(isSet);
        for (final String name : List.of("handleInvalidItemCount", "backupNestedItems", "noDelayShieldBlocking")) set(name, isSet);
        for (final String name : List.of("fix1_13FacePlayer", "handlePingsAsInvAcknowledgements")) set(ViaBackwards.getConfig(), name, isSet);
        for (final String name : List.of("replaceAdventureMode", "replaceParticles")) set(ViaRewind.getConfig(), name, isSet);
        Protocol1_20_3To1_20_5.strictErrorHandling = !isSet;
    }

    private static void set(final String name, final boolean value) {
        set(AbstractViaConfig.class, Via.getConfig(), name, value);
    }

    private static void set(final Object config, final String name, final boolean value) {
        set(config.getClass(), config, name, value);
    }

    private static void set(final Class<?> owner, final Object config, final String name, final boolean value) {
        try {
            final var field = owner.getDeclaredField(name);
            field.setAccessible(true);
            field.set(config, value);
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }
}
