import com.viaversion.viabackwards.ViaBackwardsPlatformImpl;
import com.viaversion.viarewind.ViaRewindPlatformImpl;
import com.viaversion.viaversion.ViaManagerImpl;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.commands.ViaCommandHandler;
import com.viaversion.viaversion.platform.NoopInjector;
import com.viaversion.viaversion.platform.UserConnectionViaVersionPlatform;
import com.viaversion.viaversion.api.platform.ViaPlatformLoader;
import java.io.File;
import java.util.logging.ConsoleHandler;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.Logger;

/**
 * Starts the real ViaVersion, ViaBackwards and ViaRewind without a proxy, a server or a network.
 *
 * The configuration is the one that they write themselves into an empty folder, so the defaults of upstream.
 */
final class ViaHost {
    private ViaHost() {
    }

    static ProtocolManager start(final File directory) throws InterruptedException {
        // Standard output belongs to the answers
        final Logger root = Logger.getLogger("");
        for (final Handler handler : root.getHandlers()) root.removeHandler(handler);
        final Handler errors = new ConsoleHandler();
        errors.setLevel(Level.WARNING);
        root.addHandler(errors);

        directory.mkdirs();
        ViaManagerImpl.initAndLoad(new Platform(directory), new NoopInjector(), new ViaCommandHandler(false), ViaPlatformLoader.NOOP,
            ViaBackwardsPlatformImpl::new, ViaRewindPlatformImpl::new);
        final ProtocolManager manager = Via.getManager().getProtocolManager();
        while (!manager.checkForMappingCompletion()) Thread.sleep(20);
        return manager;
    }

    private static final class Platform extends UserConnectionViaVersionPlatform {
        Platform(final File directory) {
            super(directory);
        }

        @Override
        public Logger createLogger(final String name) {
            return Logger.getLogger(name);
        }

        @Override
        public String getPlatformName() {
            return "Vivianite oracle";
        }

        @Override
        public String getPlatformVersion() {
            return "1";
        }
    }
}
