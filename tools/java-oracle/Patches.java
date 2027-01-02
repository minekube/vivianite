import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.instruction.InvokeInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.reflect.AccessFlag;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;

/**
 * Puts classes in front of those of the same name of Via: maps that keep the order in which their entries came, and rewriters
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
        {"ints/Int2ObjectOpenHashMap", "ints/Int2ObjectLinkedOpenHashMap"},
        {"ints/IntOpenHashSet", "ints/IntLinkedOpenHashSet"},
    };

    private static final ClassDesc CHANCE = ClassDesc.of("java.util.concurrent.ThreadLocalRandom");

    /** Each class of Via that asks for a random number or a UUID asks {@link FixedRandom} */
    private static void fixRandom(final Upstream via, final Path classes) throws Exception {
        final var transform = ClassTransform.transformingMethodBodies((code, element) -> {
            if (!(element instanceof final InvokeInstruction call) || call.name().equalsString("current")) {
                code.with(element);
            } else if (call.owner().asSymbol().equals(CHANCE)) {
                code.invokestatic(ClassDesc.of("FixedRandom"), call.name().stringValue(), call.typeSymbol().insertParameterTypes(0, CHANCE));
            } else if (call.name().equalsString("encryptNonce")) {
                code.invokestatic(ClassDesc.of("FixedRandom"), "encryptNonce", call.typeSymbol());
            } else if (call.owner().asInternalName().equals("java/time/Instant") && call.name().equalsString("now")) {
                code.invokestatic(ClassDesc.of("FixedRandom"), "now", call.typeSymbol());
            } else if (call.owner().asInternalName().equals("java/util/UUID") && call.name().equalsString("randomUUID")) {
                code.invokestatic(ClassDesc.of("FixedRandom"), "randomUUID", call.typeSymbol());
            } else {
                code.with(element);
            }
        });
        final var timed = ClassTransform.transformingMethodBodies((code, element) -> {
            if (element instanceof final InvokeInstruction call && call.name().equalsString("currentTimeMillis")) {
                code.invokestatic(ClassDesc.of("FixedRandom"), "currentTimeMillis", call.typeSymbol());
            } else if (element instanceof final InvokeInstruction call && call.name().equalsString("newBuilder") && call.owner().asInternalName().endsWith("/CacheBuilder")) {
                code.invokestatic(ClassDesc.of("FixedRandom"), "newBuilder", call.typeSymbol());
            } else {
                code.with(element);
            }
        });
        for (final var entry : via.names().stream().filter(it -> it.matches("com/viaversion/via(version|backwards|rewind)/(?!libs/).*\\.class")).toList()) {
            final byte[] bytes = via.read(entry);
            // The names of classes and methods stand in it as they are
            final String text = new String(bytes, StandardCharsets.ISO_8859_1);
            // Only in the steps around 1.8 a packet depends on it
            final boolean hasTime = (text.contains("currentTimeMillis") || text.contains("CacheBuilder")) && entry.matches("com/viaversion/(viarewind|viaversion/protocols/v1_8to1_9)/.*");
            if (!hasTime && !text.contains("java/util/concurrent/ThreadLocalRandom") && !text.contains("randomUUID") && !text.contains("encryptNonce")) continue;
            final Path file = classes.resolve(entry);
            Files.createDirectories(file.getParent());
            Files.write(file, ClassFile.of().transformClass(ClassFile.of().parse(bytes), hasTime ? transform.andThen(timed) : transform));
        }
    }

    /**
     * Via gives the same particle to each of the packets that take the place of one with up to three particles, and the later steps give
     * the one object another id for each packet. So the second particle is another one than the first. Vivianite sends the right one three
     * times, decision 59, and here each packet gets a copy.
     */
    private static void copyParticles(final Path classes) throws Exception {
        final Path file = classes.resolve("com/viaversion/viabackwards/protocol/v26_3to26_2/rewriter/BlockItemPacketRewriter26_3.class");
        final ClassDesc particle = ClassDesc.of("com.viaversion.viaversion.api.minecraft.Particle");
        final var transform = ClassTransform.transformingMethodBodies(method -> method.methodName().equalsString("writeParticle"), new CodeTransform() {
            @Override
            public void atStart(final CodeBuilder code) {
                code.aload(code.parameterSlot(1)).invokevirtual(particle, "copy", MethodTypeDesc.of(particle)).astore(code.parameterSlot(1));
            }

            @Override
            public void accept(final CodeBuilder code, final CodeElement element) {
                code.with(element);
            }
        });
        Files.write(file, ClassFile.of().transformClass(ClassFile.of().parse(Files.readAllBytes(file)), transform));
    }

    private static final String EXPLOSIONS = "com/viaversion/viabackwards/protocol/v1_21_2to1_21/rewriter/BlockItemPacketRewriter1_21_2.class";

    /**
     * The same within one packet: 1.21.2 to 1.21 writes one particle as both the small and the large explosion, so every later step gives it
     * another id twice, and the client shows something else than an explosion. Here each of the two gets a copy.
     */
    private static void copyExplosionParticles(final Upstream via, final Path classes) throws Exception {
        final Path file = classes.resolve(EXPLOSIONS);
        final byte[] bytes = Files.exists(file) ? Files.readAllBytes(file) : via.read(EXPLOSIONS);
        final ClassDesc particle = ClassDesc.of("com.viaversion.viaversion.api.minecraft.Particle");
        final int[] copies = {0};
        final var transform = ClassTransform.transformingMethodBodies(CodeTransform.ofStateful(() -> new CodeTransform() {
            private boolean cast;
            private int slot = -1;
            private boolean loaded;

            @Override
            public void accept(final CodeBuilder code, final CodeElement element) {
                if (element instanceof java.lang.classfile.Instruction) {
                    if (cast && element instanceof java.lang.classfile.instruction.StoreInstruction store) slot = store.slot();
                    cast = element instanceof java.lang.classfile.instruction.TypeCheckInstruction check
                        && check.opcode() == java.lang.classfile.Opcode.CHECKCAST && check.type().asSymbol().equals(particle);
                    if (loaded && element instanceof java.lang.classfile.instruction.InvokeInstruction call && call.name().equalsString("write")) {
                        code.invokevirtual(particle, "copy", MethodTypeDesc.of(particle));
                        copies[0]++;
                    }
                    loaded = element instanceof java.lang.classfile.instruction.LoadInstruction load && load.slot() == slot;
                }
                code.with(element);
            }
        }));
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(bytes), transform);
        if (copies[0] != 2) throw new IllegalStateException("the explosion of 1.21.2 to 1.21 has " + copies[0] + " particles, not 2");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    private static final String BOATS = "com/viaversion/viaversion/protocols/v1_21to1_21_2/rewriter/EntityPacketRewriter1_21_2.class";

    /** And across packets: 1.21 to 1.21.2 sends the list of data that it keeps for a boat, so later steps change what it sends the next time. */
    private static void copyBoatData(final Upstream via, final Path classes) throws Exception {
        final Path file = classes.resolve(BOATS);
        final var list = ClassDesc.of("java.util.List");
        final int[] copies = {0};
        final var transform = ClassTransform.transformingMethodBodies(method -> !method.methodName().equalsString("handleEntityData"), (code, element) -> {
            code.with(element);
            if (!(element instanceof final InvokeInstruction call) || !call.name().equalsString("entityData") || !call.owner().asInternalName().endsWith("$BoatEntity")) return;
            code.invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(list, list));
            copies[0]++;
        });
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(Files.exists(file) ? Files.readAllBytes(file) : via.read(BOATS)), transform);
        if (copies[0] != 1) throw new IllegalStateException("the boats of 1.21 to 1.21.2 are sent " + copies[0] + " times, not once");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    private static final String MANNEQUINS = "com/viaversion/viabackwards/protocol/v1_21_9to1_21_7/";

    /** 1.21.9 to 1.21.7 keeps the items and the data that it sends for a mannequin in the same way, and sends them again when it gets another skin. */
    private static void copyMannequins(final Upstream via, final Path classes) throws Exception {
        final var item = ClassDesc.of("com.viaversion.viaversion.api.minecraft.item.Item");
        final int[] copies = {0};
        final var kept = ClassTransform.transformingMethodBodies(method -> method.methodName().equalsString("setEquipment"), (code, element) -> {
            code.with(element);
            if (!(element instanceof final java.lang.classfile.instruction.LoadInstruction load) || load.slot() != 2) return;
            code.invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(item, item));
            copies[0]++;
        });
        final var sent = ClassTransform.transformingMethodBodies(method -> !method.methodName().equalsString("handleEntityData"), (code, element) -> {
            code.with(element);
            if (!(element instanceof final InvokeInstruction call) || !call.owner().asInternalName().endsWith("/MannequinData")) return;
            if (!call.name().equalsString("entityData") && !call.name().equalsString("itemMap")) return;
            final var type = ClassDesc.of(call.name().equalsString("entityData") ? "java.util.List" : "java.util.Map");
            code.invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(type, type));
            copies[0]++;
        });
        for (final var it : Map.of("storage/MannequinData.class", kept, "rewriter/EntityPacketRewriter1_21_9.class", sent).entrySet()) {
            final Path file = classes.resolve(MANNEQUINS + it.getKey());
            Files.createDirectories(file.getParent());
            final byte[] before = Files.exists(file) ? Files.readAllBytes(file) : via.read(MANNEQUINS + it.getKey());
            Files.write(file, ClassFile.of().transformClass(ClassFile.of().parse(before), it.getValue()));
        }
        if (copies[0] != 5) throw new IllegalStateException("the mannequins of 1.21.9 to 1.21.7 have " + copies[0] + " places with what they keep, not 5");
    }

    private static final String CHUNKS = "com/viaversion/viabackwards/protocol/v1_14to1_13_2/rewriter/BlockItemPacketRewriter1_14.class";

    /**
     * And across players: 1.14 to 1.13.2 makes blocks dark that don't fill their place, and does so in the light that it keeps, or in the one
     * for sections without any, which is the same for everybody. So it gets dark in the chunks of other players. Here each section gets a copy.
     */
    private static void copyLight(final Upstream via, final Path classes) throws Exception {
        final Path file = classes.resolve(CHUNKS);
        final var bytesOf = ClassDesc.ofDescriptor("[B");
        final int[] copies = {0};
        final var transform = ClassTransform.transformingMethodBodies((code, element) -> {
            if (element instanceof final InvokeInstruction call && call.name().equalsString("setBlockLight")) {
                code.invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(bytesOf, bytesOf));
                copies[0]++;
            }
            code.with(element);
        });
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(Files.exists(file) ? Files.readAllBytes(file) : via.read(CHUNKS)), transform);
        if (copies[0] != 2) throw new IllegalStateException("1.14 to 1.13.2 gives light to sections in " + copies[0] + " places, not 2");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    private static final String REGISTRIES = "com/viaversion/viabackwards/protocol/v1_20_2to1_20/storage/ConfigurationPacketStorage.class";

    /** The registries of 1.20.2 to 1.20 too: what later steps put into them is still there if the server sends another login without a configuration. */
    private static void copyRegistries(final Upstream via, final Path classes) throws Exception {
        final Path file = classes.resolve(REGISTRIES);
        final var tag = ClassDesc.of("com.viaversion.nbt.tag.CompoundTag");
        final int[] copies = {0};
        final var transform = ClassTransform.transformingMethodBodies(method -> method.methodName().equalsString("registry"), (code, element) -> {
            if (element instanceof java.lang.classfile.instruction.ReturnInstruction) {
                code.invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(tag, tag));
                copies[0]++;
            }
            code.with(element);
        });
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(via.read(REGISTRIES)), transform);
        if (copies[0] != 1) throw new IllegalStateException("the registries of 1.20.2 to 1.20 are given " + copies[0] + " times, not once");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    private static final String WORLDS = "com/viaversion/viabackwards/protocol/v1_19to1_18_2/rewriter/EntityPacketRewriter1_19$";

    /**
     * The world of a player stands in the login of 1.18.2 twice, as one of all and as the one of the player. 1.19 to 1.18.2 writes the same
     * one, and 1.18.2 to 1.18 takes the first character of a name out of both, so "inecraft:infiniburn_overworld" is what a client gets.
     */
    private static void copyWorld(final Upstream via, final Path classes) throws Exception {
        final var tag = ClassDesc.of("com.viaversion.nbt.tag.CompoundTag");
        final int[] copies = {0};
        for (final var entry : via.names().stream().filter(it -> it.startsWith(WORLDS)).toList()) {
            final byte[] bytes = via.read(entry);
            if (!new String(bytes, StandardCharsets.ISO_8859_1).contains("addDimension")) continue;
            final var transform = ClassTransform.transformingMethods(
                method -> method.code().isPresent() && method.code().get().elementList().stream().anyMatch(it -> it instanceof final InvokeInstruction call && call.name().equalsString("addDimension")),
                java.lang.classfile.MethodTransform.transformingCode((code, element) -> {
                    if (element instanceof final InvokeInstruction call && call.name().equalsString("write")) {
                        code.invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(tag, tag));
                        copies[0]++;
                    }
                    code.with(element);
                }));
            final Path file = classes.resolve(entry);
            Files.createDirectories(file.getParent());
            Files.write(file, ClassFile.of().transformClass(ClassFile.of().parse(bytes), transform));
        }
        if (copies[0] != 1) throw new IllegalStateException("the world of a player is written " + copies[0] + " times, not once");
    }

    private static final String LISTS = "com/viaversion/nbt/tag/ListTag.class";

    /**
     * An empty list that Via has made knows what could be in it, and one that it has read doesn't. So the registries of 1.19.4 aren't the same
     * any more once a login has waited in a queue, and the client is configured a second time. What is in two lists says enough.
     */
    private static void compareLists(final Upstream via, final Path classes) throws Exception {
        final int[] comparisons = {0};
        final var transform = ClassTransform.transformingMethodBodies(method -> method.methodName().equalsString("equals"), (code, element) -> {
            if (element instanceof final InvokeInstruction call && call.owner().asInternalName().equals("java/util/Objects")) {
                code.pop2().iconst_1();
                comparisons[0]++;
            } else {
                code.with(element);
            }
        });
        final Path file = classes.resolve(LISTS);
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(via.read(LISTS)), transform);
        if (comparisons[0] != 1) throw new IllegalStateException("lists compare " + comparisons[0] + " types, not one");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    private static final String BLOCK_STATES = "com/viaversion/viaversion/api/minecraft/item/data/BlockStateProperties.class";

    /** A copy of a map is as large as it has to be, so its entries have another order than those of the map */
    private static void copyInOrder(final Upstream via, final Path classes) throws Exception {
        final Path file = classes.resolve(BLOCK_STATES);
        final var states = ClassDesc.of("com.viaversion.viaversion.api.minecraft.item.data.BlockStateProperties");
        final int[] copies = {0};
        final var transform = ClassTransform.transformingMethodBodies(method -> method.methodName().equalsString("copy") && method.methodType().equalsString("()" + states.descriptorString()), (code, element) -> {
            if (element instanceof java.lang.classfile.instruction.ReturnInstruction) {
                code.pop().aload(0).invokestatic(ClassDesc.of("Repairs"), "copy", MethodTypeDesc.of(states, states));
                copies[0]++;
            }
            code.with(element);
        });
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(via.read(BLOCK_STATES)), transform);
        if (copies[0] != 1) throw new IllegalStateException("states of blocks are copied " + copies[0] + " times, not once");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    private static final String TAGS = "com/viaversion/viaversion/api/type/types/misc/TagType.class";

    /**
     * A list with several kinds of tags has compounds around them when it is written, and none after it was read. Via makes some with
     * them for steps that come later, so the hash of such a text is another one than if it had been sent. Here it always is the latter.
     */
    private static void hashWhatIsRead(final Upstream via, final Path classes) throws Exception {
        final Path file = classes.resolve(TAGS);
        final var object = ClassDesc.of("java.lang.Object");
        final int[] lists = {0};
        final var transform = ClassTransform.transformingMethodBodies((code, element) -> {
            if (element instanceof final InvokeInstruction call && call.name().equalsString("write") && call.owner().asInternalName().endsWith("$ListSerializer")) {
                code.invokestatic(ClassDesc.of("Repairs"), "unwrap", MethodTypeDesc.of(object, object));
                lists[0]++;
            }
            code.with(element);
        });
        final byte[] changed = ClassFile.of().transformClass(ClassFile.of().parse(via.read(TAGS)), transform);
        if (lists[0] != 1) throw new IllegalStateException("tags write " + lists[0] + " kinds of lists, not one");
        Files.createDirectories(file.getParent());
        Files.write(file, changed);
    }

    /** Has to come before anything of Via is used. The jar lacks interfaces that javac wants, so this writes the classes itself. */
    static void write(final Path folder, final Path jar, final Path classes) throws Exception {
        try (var via = new Upstream(folder, jar)) {
            fixRandom(via, classes);
            copyParticles(classes);
            copyExplosionParticles(via, classes);
            copyBoatData(via, classes);
            copyMannequins(via, classes);
            copyLight(via, classes);
            copyRegistries(via, classes);
            copyWorld(via, classes);
            compareLists(via, classes);
            copyInOrder(via, classes);
            hashWhatIsRead(via, classes);
            for (final String[] names : CLASSES) {
                final var parent = ClassFile.of().parse(via.read(PACKAGE + names[1] + ".class"));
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
