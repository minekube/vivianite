import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.Map;

/** A file of answers: one line each, a word for what it is, then its columns. Bytes are hexadecimal, nothing is {@code -}. A long line that was there
 * before is only the number of that line, as {@code @12}: some registries are sent in each session. */
final class Answers implements AutoCloseable {
    private static final int LONG = 1000;
    private final PrintWriter out;
    private final Map<String, Integer> longLines = new HashMap<>();
    private int lines;

    Answers(final Path file) throws IOException {
        Files.createDirectories(file.getParent());
        out = new PrintWriter(Files.newBufferedWriter(file, StandardCharsets.UTF_8));
    }

    void line(final Object... columns) {
        final var line = new StringBuilder();
        for (int i = 0; i < columns.length; i++) {
            if (i > 0) line.append(' ');
            line.append(columns[i] instanceof byte[] bytes ? bytes.length == 0 ? "-" : HexFormat.of().formatHex(bytes) : columns[i]);
        }
        lines++;
        final Integer same = line.length() < LONG ? null : longLines.putIfAbsent(line.toString(), lines);
        out.print(same == null ? line : "@" + same);
        out.print('\n');
    }

    @Override
    public void close() throws IOException {
        if (out.checkError()) throw new IOException("Could not write the answers");
        out.close();
    }
}
