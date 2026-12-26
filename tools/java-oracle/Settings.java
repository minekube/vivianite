import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.configuration.AbstractViaConfig;

/** What is not the default of Via */
final class Settings {
    private Settings() {
    }

    /** {@code emulate-26_3-biome-zoom} */
    static void zoomBiomes(final boolean zooms) {
        try {
            final var field = AbstractViaConfig.class.getDeclaredField("emulate26_3BiomeZoom");
            field.setAccessible(true);
            field.set(Via.getConfig(), zooms);
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }
}
