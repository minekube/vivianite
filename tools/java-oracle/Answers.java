import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;

/** A file of answers: one line each, a word for what it is, then its columns. Bytes are hexadecimal, nothing is {@code -}. */
final class Answers implements AutoCloseable {
    private final PrintWriter out;

    Answers(final Path file) throws IOException {
        Files.createDirectories(file.getParent());
        out = new PrintWriter(Files.newBufferedWriter(file, StandardCharsets.UTF_8));
    }

    void line(final Object... columns) {
        for (int i = 0; i < columns.length; i++) {
            if (i > 0) out.print(' ');
            out.print(columns[i] instanceof byte[] bytes ? bytes.length == 0 ? "-" : HexFormat.of().formatHex(bytes) : columns[i]);
        }
        out.print('\n');
    }

    @Override
    public void close() throws IOException {
        if (out.checkError()) throw new IOException("Could not write the answers");
        out.close();
    }
}
