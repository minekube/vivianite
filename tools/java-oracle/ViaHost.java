import com.viaversion.viabackwards.ViaBackwardsPlatformImpl;
import com.viaversion.viabackwards.protocol.v26_4to26_3.Protocol26_4To26_3;
import com.viaversion.viarewind.ViaRewindPlatformImpl;
import com.viaversion.viaversion.ViaManagerImpl;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.minecraft.RegistryType;
import com.viaversion.viaversion.api.protocol.ProtocolManager;
import com.viaversion.viaversion.commands.ViaCommandHandler;
import com.viaversion.viaversion.platform.NoopInjector;
import com.viaversion.viaversion.protocol.ProtocolManagerImpl;
import com.viaversion.viaversion.platform.UserConnectionViaVersionPlatform;
import com.viaversion.viaversion.api.platform.ViaPlatformLoader;
import java.io.File;
import java.lang.reflect.Field;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import java.util.logging.ConsoleHandler;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;

/**
 * Starts the real ViaVersion, ViaBackwards and ViaRewind without a proxy, a server or a network.
 *
 * The configuration is the one that they write themselves into an empty folder, so the defaults of upstream.
 */
final class ViaHost {
    private ViaHost() {
    }

    static ProtocolManager start(final File directory) throws Exception {
        // Standard output belongs to the answers
        final Logger root = Logger.getLogger("");
        for (final Handler handler : root.getHandlers()) root.removeHandler(handler);
        final Handler errors = new ConsoleHandler();
        errors.setLevel(Level.WARNING);
        root.addHandler(errors);
        final AtomicReference<LogRecord> failure = new AtomicReference<>();
        root.addHandler(new FailureHandler(failure));

        directory.mkdirs();
        // What ViaManagerImpl.initAndLoad does, but with a single thread for the data: with several, 1.21 -> 1.20.5 fails now and
        // then, as nothing makes it wait for its entity types, and Via goes on without that step
        final ViaManagerImpl via = ViaManagerImpl.builder().platform(new Platform(directory)).injector(new NoopInjector())
            .commandHandler(new ViaCommandHandler(false)).loader(ViaPlatformLoader.NOOP).build();
        final Field executor = ProtocolManagerImpl.class.getDeclaredField("mappingLoaderExecutor");
        executor.setAccessible(true);
        ((ExecutorService) executor.get(via.getProtocolManager())).shutdown();
        executor.set(via.getProtocolManager(), Executors.newSingleThreadExecutor());
        Via.init(via);
        via.getPlatform().getConf().reload();
        via.addEnableListener(ViaBackwardsPlatformImpl::new);
        via.addEnableListener(ViaRewindPlatformImpl::new);
        via.init();
        via.onServerLoaded();
        final ProtocolManager manager = Via.getManager().getProtocolManager();
        // A task of Via looks every few ticks if the data are there. Asking for the same here would be a race: only the first who asks
        // after the end is told so
        final long limit = System.nanoTime() + TimeUnit.MINUTES.toNanos(1);
        while (!manager.hasLoadedMappings()) {
            if (System.nanoTime() > limit) throw new IllegalStateException("Via didn't finish loading its data");
            Thread.sleep(20);
        }
        fix(manager);
        if (failure.get() != null) throw new IllegalStateException(failure.get().getMessage(), failure.get().getThrown());
        // Its tasks for each tick would send packets whenever they want, so the sessions run them themselves
        Via.getManager().getScheduler().shutdown();
        // From 26.4.1 to 1.7.2 there are 52 steps, and Via alone stops at 50. ViaLegacy does the same for ViaProxy.
        manager.setMaxProtocolPathSize(Integer.MAX_VALUE);
        // Packets that fail are answers here, not news
        errors.setLevel(Level.OFF);
        return manager;
    }

    /** What ViaVersion has corrected after the version that is pinned, where players can't join without it: EARLY of the transpiler */
    private static void fix(final ProtocolManager manager) {
        // ViaBackwards d337f816 (#1399)
        manager.getProtocol(Protocol26_4To26_3.class).getTagRewriter().renameTag(RegistryType.ENTITY, "immune_to_freezing", "freeze_immune_entity_types");
    }

    private static final class FailureHandler extends Handler {
        private final AtomicReference<LogRecord> failure;

        FailureHandler(final AtomicReference<LogRecord> failure) {
            this.failure = failure;
        }

        @Override
        public void publish(final LogRecord record) {
            if (record.getLevel() == Level.SEVERE) failure.compareAndSet(null, record);
        }

        @Override
        public void flush() {
        }

        @Override
        public void close() {
        }
    }

    private static final class Platform extends UserConnectionViaVersionPlatform {
        Platform(final File directory) {
            super(directory);
        }

        /** What is done in each tick of the game would come between the questions. {@link Session} asks for it when it is time. */
        @Override
        public com.viaversion.viaversion.api.platform.PlatformTask runRepeatingSync(final Runnable runnable, final long period) {
            return runSync(() -> {
            });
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
