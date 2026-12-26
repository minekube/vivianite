import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.protocol.Protocol;
import java.lang.classfile.ClassFile;
import java.lang.classfile.CodeElement;
import java.lang.classfile.constantpool.StringEntry;
import java.lang.classfile.instruction.ConstantInstruction;
import java.lang.classfile.instruction.LookupSwitchInstruction;
import java.lang.classfile.instruction.TableSwitchInstruction;
import java.util.Collection;
import java.util.List;
import java.util.TreeSet;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

/**
 * Words and numbers that the classes of some steps mention. A handler that looks for "keep_inventory" or the event 1002 would
 * never see them if packets were only made of random bytes.
 */
record Dictionary(List<String> words, List<Integer> numbers) {
    /** What the steps share */
    private static final List<String> SHARED = List.of("com/viaversion/viaversion/rewriter/", "com/viaversion/viabackwards/api/rewriters/");

    /** Of the steps, and of what all steps share */
    static List<Dictionary> of(final Collection<? extends Protocol<?, ?, ?, ?>> protocols) throws Exception {
        return List.of(read(protocols.stream().map(it -> it.getClass().getPackageName().replace('.', '/') + "/").distinct().toList()), read(SHARED));
    }

    private static Dictionary read(final List<String> packages) throws Exception {
        final var words = new TreeSet<String>();
        final var numbers = new TreeSet<Integer>();
        try (var jar = new JarFile(Via.class.getProtectionDomain().getCodeSource().getLocation().getPath())) {
            for (final JarEntry entry : (Iterable<JarEntry>) jar.stream()::iterator) {
                final String name = entry.getName();
                if (!name.endsWith(".class") || packages.stream().noneMatch(name::startsWith)) continue;
                final var type = ClassFile.of().parse(jar.getInputStream(entry).readAllBytes());
                type.constantPool().forEach(it -> {
                    if (it instanceof final StringEntry string && isWord(string.stringValue())) words.add(string.stringValue());
                });
                type.methods().forEach(method -> method.code().ifPresent(code -> code.forEach(it -> add(numbers, it))));
            }
        }
        return new Dictionary(List.copyOf(words), List.copyOf(numbers));
    }

    /** Not what is only for messages */
    private static boolean isWord(final String text) {
        return !text.isEmpty() && text.length() < 80 && text.chars().allMatch(it -> it > ' ' && it < 0x7F);
    }

    private static void add(final Collection<Integer> numbers, final CodeElement element) {
        if (element instanceof final ConstantInstruction constant && constant.constantValue() instanceof final Integer number) numbers.add(number);
        if (element instanceof final LookupSwitchInstruction lookup) lookup.cases().forEach(it -> numbers.add(it.caseValue()));
        if (element instanceof final TableSwitchInstruction table) table.cases().forEach(it -> numbers.add(it.caseValue()));
    }
}
