import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.reflect.AccessFlag;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.jar.JarFile;

/**
 * Puts classes in front of those of the same name in the jar: maps that keep the order in which their entries came, and rewriters
 * whose random numbers are always the same.
 *
 * Via has the components of an item in a map whose keys have their address as their hash. So the order in which it writes them
 * changes from run to run and can't be compared. It doesn't matter to anybody, and with these it is always the same one, which
 * Vivianite can have without a hash table.
 */
final class Patches {
    private static final String PACKAGE = "com/viaversion/viaversion/libs/fastutil/";
    /** The class that stands in extends the one with this name */
    private static final String[][] CLASSES = {
        {"objects/Reference2ObjectOpenHashMap", "objects/Reference2ObjectLinkedOpenHashMap"},
        {"ints/Int2IntOpenHashMap", "ints/Int2IntLinkedOpenHashMap"},
        {"ints/IntOpenHashSet", "ints/IntLinkedOpenHashSet"},
    };

    /** What a random long is, the tests have it too. A random float is made of its upper 24 bits, as in java.util.Random. */
    private static final long RANDOM = 0x0123_4567_89AB_CDEFL;
    /** These use ThreadLocalRandom */
    private static final String[] RANDOM_CLASSES = {
        "com/viaversion/viaversion/protocols/v26_3to26_4/rewriter/BlockItemPacketRewriter26_4",
    };

    private static void fixRandom(final JarFile jar, final Path classes) throws Exception {
        final var transform = ClassTransform.transformingMethodBodies((code, element) -> {
            if (!(element instanceof final InvokeInstruction call) || !call.owner().asInternalName().equals("java/util/concurrent/ThreadLocalRandom")) {
                code.with(element);
                return;
            }
            switch (call.name().stringValue()) {
                case "current" -> code.with(element);
                case "nextFloat" -> code.pop().loadConstant((RANDOM >>> 40) * 0x1p-24f);
                case "nextLong" -> code.pop().loadConstant(RANDOM);
                default -> throw new IllegalStateException("Unknown random number: " + call.name());
            }
        });
        for (final String name : RANDOM_CLASSES) {
            final Path file = classes.resolve(name + ".class");
            Files.createDirectories(file.getParent());
            Files.write(file, ClassFile.of().transformClass(ClassFile.of().parse(jar.getInputStream(jar.getEntry(name + ".class")).readAllBytes()), transform));
        }
    }

    /** Has to come before anything of Via is used. The jar lacks interfaces that javac wants, so this writes the classes itself. */
    static void write(final Path jarPath, final Path classes) throws Exception {
        try (var jar = new JarFile(jarPath.toFile())) {
            fixRandom(jar, classes);
            for (final String[] names : CLASSES) {
                final var parent = ClassFile.of().parse(jar.getInputStream(jar.getEntry(PACKAGE + names[1] + ".class")).readAllBytes());
                final var parentName = ClassDesc.ofInternalName(PACKAGE + names[1]);
                final Path file = classes.resolve(PACKAGE + names[0] + ".class");
                Files.createDirectories(file.getParent());
                Files.write(file, ClassFile.of().build(ClassDesc.ofInternalName(PACKAGE + names[0]), type -> {
                    type.withFlags(AccessFlag.PUBLIC, AccessFlag.SUPER).withSuperclass(parentName);
                    for (final var constructor : parent.methods()) {
                        if (!constructor.methodName().equalsString("<init>")) continue;
                        final MethodTypeDesc arguments = constructor.methodTypeSymbol();
                        type.withMethodBody("<init>", arguments, ClassFile.ACC_PUBLIC, code -> {
                            code.aload(0);
                            for (int i = 0; i < arguments.parameterCount(); i++) {
                                code.loadLocal(java.lang.classfile.TypeKind.from(arguments.parameterType(i)), code.parameterSlot(i));
                            }
                            code.invokespecial(parentName, "<init>", arguments).return_();
                        });
                    }
                }));
            }
        }
    }
}
