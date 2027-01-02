import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Collection;
import java.util.TreeSet;
import java.util.jar.JarFile;

/** The classes of the pinned Via, and behind them those of the jar with its libraries: what the class path finds too */
final class Upstream implements AutoCloseable {
    private final Path folder;
    private final JarFile jar;

    Upstream(final Path folder, final Path jar) throws IOException {
        this.folder = folder;
        this.jar = new JarFile(jar.toFile());
    }

    /** As in a jar, in the order of the alphabet. What only the jar has of Via is what the oracle doesn't compile. */
    Collection<String> names() throws IOException {
        final var names = new TreeSet<String>();
        jar.stream().filter(it -> it.getName().startsWith("com/viaversion/viaversion/libs/")).forEach(it -> names.add(it.getName()));
        try (var files = Files.walk(folder)) {
            files.filter(Files::isRegularFile).forEach(it -> names.add(folder.relativize(it).toString()));
        }
        return names;
    }

    byte[] read(final String name) throws IOException {
        final Path file = folder.resolve(name);
        if (Files.exists(file)) return Files.readAllBytes(file);
        try (var in = jar.getInputStream(jar.getEntry(name))) {
            return in.readAllBytes();
        }
    }

    @Override
    public void close() throws IOException {
        jar.close();
    }
}
