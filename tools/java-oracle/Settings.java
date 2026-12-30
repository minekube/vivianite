import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.configuration.AbstractViaConfig;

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

    private static void set(final String name, final boolean value) {
        try {
            final var field = AbstractViaConfig.class.getDeclaredField(name);
            field.setAccessible(true);
            field.set(Via.getConfig(), value);
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }
}
