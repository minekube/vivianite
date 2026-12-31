import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.ByteBufInputStream;
import io.netty.buffer.Unpooled;
import io.netty.buffer.UnpooledByteBufAllocator;
import io.netty.buffer.UnpooledHeapByteBuf;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.random.RandomGenerator;

/**
 * A packet that is made up while it is read: whenever a reader wants more bytes than there are, this adds random ones.
 *
 * So every handler of every step gets packets that fit to what it reads, without a description of any packet. Bytes are small
 * most of the time, as they are often a length, the number of an enum, or a boolean.
 */
final class Inventing extends UnpooledHeapByteBuf {
    /** More than this isn't invented, so that a loop with a large count ends */
    static final int LIMIT = 1 << 16;
    private static final StackWalker CALLER = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);
    private final RandomGenerator random;
    /** Nothing at all, or words and numbers of two kinds that are equally likely */
    private final List<Dictionary> dictionaries;
    /** Tags that mean something, or nothing at all */
    private final Tags tags;
    /** Whole items, or nothing at all */
    private final Items items;

    Inventing(final RandomGenerator random) {
        this(random, LIMIT, List.of());
    }

    Inventing(final RandomGenerator random, final int limit, final List<Dictionary> dictionaries) {
        this(random, limit, dictionaries, null, null);
    }

    Inventing(final RandomGenerator random, final int limit, final List<Dictionary> dictionaries, final Tags tags, final Items items) {
        super(UnpooledByteBufAllocator.DEFAULT, 256, limit);
        this.random = random;
        this.dictionaries = dictionaries;
        this.tags = tags;
        this.items = items;
    }

    /** The registry whose names an item can have here, or nothing at all */
    private String registry;

    /** Uses names that the server has sent, see {@link Components#REGISTRIES}: a component mostly says from which registry it has something */
    Inventing withNamesFor(final String component) {
        final String name = component.replace('/', '_');
        registry = component.equals("jukebox_playable") ? "jukebox_song"
            : Components.REGISTRIES.stream().filter(name::contains).findFirst().orElse("damage_type");
        return this;
    }

    private boolean isMissing() {
        return readerIndex() == writerIndex();
    }

    /** Whether one of the callers is a method of this name, or of this class */
    private static boolean calledBy(final String name) {
        return CALLER.walk(frames -> frames.skip(2).limit(6).anyMatch(it -> it.getMethodName().equals(name) || it.getDeclaringClass().getSimpleName().equals(name)));
    }

    /** Whether a method of this name is anywhere before */
    private static boolean calledFrom(final String name) {
        return CALLER.walk(frames -> frames.skip(2).limit(16).anyMatch(it -> it.getMethodName().equals(name)));
    }

    /** An item where one begins */
    private void needItem() {
        if (items == null || !isMissing() || random.nextBoolean()) return;
        final String caller = CALLER.walk(frames -> frames.skip(2).map(it -> it.getDeclaringClass().getSimpleName()).filter(it -> !it.equals("VarIntType")).findFirst().orElseThrow());
        // A particle or a value for an entity of any type
        if (caller.equals("ParticleType") || caller.equals("ModernEntityDataType")) Types.VAR_INT.writePrimitive(this, random.nextInt(caller.equals("ParticleType") ? 130 : 45));
        if (caller.equals("ItemType1_20_5") || caller.equals("ItemType1_20_2") || caller.startsWith("ItemType1_13") || caller.equals("ItemTemplateType26_1")) items.write(this, caller.equals("ItemTemplateType26_1"));
    }

    /** The place of a value of an entity, or the end, without which there would never be one */
    private void needIndex() {
        if (isMissing() && calledBy("ModernEntityDataType")) writeByte(random.nextInt(4) == 0 ? 0xFF : random.nextInt(30));
    }

    /**
     * Numbers of what a handler looks up in a table, where a random one would seldom be another than the first ones, and lengths
     * of what is inside of something else, that would otherwise grow until there is no place for the rest
     */
    private void needId() {
        if (dictionaries.isEmpty() || !isMissing() || random.nextInt(8) == 0) return;
        final var frames = CALLER.walk(all -> all.skip(2).limit(24).map(it -> new Frame(it.getDeclaringClass().getSimpleName(), it.getMethodName())).toList());
        final String type = frames.getFirst().type;
        if (!type.equals("VarIntType") && !type.equals("ByteType")) return;
        // What the bytes are read for: a type that has a length, or a handler
        Frame reader = null;
        for (final Frame frame : frames) {
            if (frame.type.startsWith("Item") || frame.type.startsWith("Particle")) return; // They have their own way
            if (HANDLERS.contains(frame.method) || LENGTHS.contains(frame.type)) {
                reader = frame;
                break;
            }
        }
        if (reader == null || frames.stream().noneMatch(it -> HANDLERS.contains(it.method))) return;
        if (LENGTHS.contains(reader.type)) {
            if (!type.equals("VarIntType") || reader.type.equals("StringType")) return; // Words have their own way
            Types.VAR_INT.writePrimitive(this, random.nextInt(4));
        } else if (type.equals("ByteType")) {
            // Mostly an argument, with a suggestion or not
            if (reader.method.equals("handle1_19")) writeByte(random.nextInt(4) == 0 ? random.nextInt(32) : random.nextBoolean() ? 2 : 18);
        } else {
            final int inside = (int) frames.stream().filter(it -> it.method.equals("handleSlotDisplay")).count();
            Types.VAR_INT.writePrimitive(this, switch (reader.method) {
                case "handle1_19" -> readerIndex() == 0 ? random.nextInt(1, 9) : random.nextInt(66);
                case "handleSlotDisplay" -> inside > 3 ? 0 : random.nextInt(13);
                case "handleOnlyWithComponentSlotDisplay" -> random.nextInt(125);
                case "handleItemId" -> random.nextInt(1500);
                case "handleSlotDisplayList" -> random.nextInt(3);
                default -> random.nextInt(6);
            });
        }
    }

    private record Frame(String type, String method) {
    }

    private static final java.util.Set<String> HANDLERS = java.util.Set.of("handle1_19", "handleArgument", "handleArgumentType", "handleSuggestionType",
        "handleRecipeDisplay", "handleSlotDisplay", "handleSlotDisplayList", "handleOnlyWithComponentSlotDisplay", "handleItemId", "handleIngredient",
        "lambda$registerUpdateRecipes$0", "lambda$registerRecipeBookAdd$1");
    private static final java.util.Set<String> LENGTHS = java.util.Set.of("VarIntArrayType", "StringType", "ArrayType", "HolderSetType");
    /** Where the end of a vibration can be */
    private static final List<String> SOURCES = List.of("block", "minecraft:block", "entity", "minecraft:entity");
    /** Registries that a client doesn't have, and one that every client has */
    private static final List<String> REMOVED = List.of("block_sound_set", "minecraft:dispense_behavior", "item");

    /** The first byte of something: maybe a word that a step knows, or a number of variable length */
    private void needStart() {
        if (!isMissing() || dictionaries.isEmpty()) return;
        // Letters are no JSON
        if (tags != null && random.nextInt(8) != 0 && calledBy("ComponentType")) {
            final byte[] text = tags.json().getBytes(StandardCharsets.UTF_8);
            Types.VAR_INT.writePrimitive(this, text.length);
            writeBytes(text);
            return;
        }
        if (random.nextBoolean()) return;
        if (random.nextInt(8) == 0 && calledBy("VarIntType")) {
            Types.VAR_INT.writePrimitive(this, random.nextInt(150));
            return;
        }
        if (calledBy("StringType")) {
            final byte[] word = (calledBy("Readers") && random.nextInt(4) != 0 ? SOURCES.get(random.nextInt(SOURCES.size())) : calledFrom("handle1_19") && random.nextBoolean() ? REMOVED.get(random.nextInt(REMOVED.size())) : word()).getBytes(StandardCharsets.UTF_8);
            Types.VAR_INT.writePrimitive(this, word.length);
            writeBytes(word);
        } else if (random.nextBoolean() && calledBy("VarIntType")) {
            Types.VAR_INT.writePrimitive(this, number());
        }
    }

    /** What a tag is, which a made up byte seldom gets right: a compound half of the time, and sometimes a text where it can be any tag */
    private void needRoot() {
        if (!isMissing() || random.nextBoolean()) return;
        final String caller = CALLER.walk(frames -> frames.skip(2).findFirst().orElseThrow().getDeclaringClass().getSimpleName());
        if (caller.equals("NamedCompoundTagType") || caller.equals("TagType")) {
            if (tags != null && random.nextInt(4) != 0) {
                Types.TRUSTED_TAG.write(this, tags.any());
                return;
            }
            writeByte(caller.equals("TagType") && random.nextInt(4) == 0 ? 8 : 10);
        }
    }

    private String word() {
        if (registry != null && random.nextInt(3) > 0) return registry + "_" + random.nextInt(9);
        final String word = any(any(dictionaries).words());
        return word.indexOf(':') == -1 && random.nextInt(4) == 0 ? "minecraft:" + word : word;
    }

    private int number() {
        return any(any(dictionaries).numbers());
    }

    private <T> T any(final List<T> list) {
        return list.get(random.nextInt(list.size()));
    }

    private void need(final int bytes) {
        final int missing = readerIndex() + bytes - writerIndex();
        for (int i = 0; i < missing; i++) {
            final int kind = random.nextInt(16);
            writeByte(kind < 6 ? random.nextInt(2) : kind < 12 ? random.nextInt(8) : kind < 15 ? random.nextInt(0x80) : random.nextInt(0x100));
        }
    }

    /** A number of a fixed size is often a length too, so half of them are small */
    private void needNumber(final int bytes) {
        if (bytes >= 4 && isMissing() && random.nextInt(8) == 0 && calledBy(bytes == 4 ? "readFloat" : "readDouble")) {
            needNoNumber(bytes);
        } else if (bytes == 4 && isMissing() && !dictionaries.isEmpty() && random.nextInt(4) == 0) {
            writeInt(number());
        } else if (isMissing() && random.nextBoolean()) {
            for (int i = 1; i < bytes; i++) writeByte(0);
            writeByte(random.nextInt(5));
        } else {
            need(bytes);
        }
    }

    private boolean hasNoNumber = hasOnlyNumbers;
    /** Clients of 1.7 get where they are in a sum of two packets, and each of them could have one that isn't a number */
    static boolean hasOnlyNumbers;

    /** One of the many ways to say that a float isn't a number. Only one in a packet: which of two stays in a sum isn't defined. */
    private void needNoNumber(final int bytes) {
        if (!isMissing() || hasNoNumber) return;
        hasNoNumber = true;
        writeByte(random.nextBoolean() ? 0x7F : 0xFF);
        writeByte(0xF0 + random.nextInt(16));
        for (int i = 2; i < bytes; i++) writeByte(random.nextInt(0x100));
    }

    private void needNumberAtAll(final int bytes) {
        final boolean isMade = isMissing();
        need(bytes);
        if (!isMade) return;
        final boolean isNone = (getByte(readerIndex()) & 0x7F) == 0x7F && (getByte(readerIndex() + 1) & 0xFF) >= (bytes == 4 ? 0x80 : 0xF0);
        if (isNone && hasNoNumber) setByte(readerIndex(), 0x40);
        hasNoNumber |= isNone;
    }

    /** The names in NBT have their length as a short in front */
    private void needTagText() {
        if (isMissing() && !dictionaries.isEmpty() && random.nextInt(4) == 0 && calledBy("readUTF")) {
            final byte[] word = word().getBytes(StandardCharsets.UTF_8);
            writeShort(word.length);
            writeBytes(word);
        }
    }

    /** Text is made of letters, or it wouldn't be valid UTF-8 */
    private void needText(final int bytes) {
        final int missing = readerIndex() + bytes - writerIndex();
        for (int i = 0; i < missing; i++) writeByte('a' + random.nextInt(4));
    }

    @Override public byte readByte() { needId(); needItem(); needRoot(); needStart(); need(1); return super.readByte(); }
    @Override public boolean readBoolean() { needItem(); need(1); return super.readByte() != 0; }
    @Override public short readUnsignedByte() { needIndex(); need(1); return super.readUnsignedByte(); }
    @Override public short readShort() { needNumber(2); return super.readShort(); }
    @Override public int readUnsignedShort() { needTagText(); needNumber(2); return super.readUnsignedShort(); }
    @Override public int readInt() { needNumber(4); return super.readInt(); }
    @Override public long readUnsignedInt() { needNumber(4); return super.readUnsignedInt(); }
    @Override public long readLong() { needNumber(8); return super.readLong(); }
    @Override public float readFloat() { if (random.nextInt(8) == 0) needNoNumber(4); needNumberAtAll(4); return super.readFloat(); }
    @Override public double readDouble() { if (random.nextInt(8) == 0) needNoNumber(8); needNumberAtAll(8); return super.readDouble(); }
    @Override public ByteBuf readBytes(final byte[] target) { need(target.length); return super.readBytes(target); }
    @Override public ByteBuf readBytes(final byte[] target, final int at, final int length) { need(length); return super.readBytes(target, at, length); }
    @Override public ByteBuf readBytes(final int length) { need(length); return super.readBytes(length); }
    @Override public ByteBuf readSlice(final int length) { need(length); return super.readSlice(length); }
    @Override public ByteBuf skipBytes(final int length) { need(length); return super.skipBytes(length); }
    @Override public CharSequence readCharSequence(final int length, final java.nio.charset.Charset charset) { needText(length); return super.readCharSequence(length, charset); }
    @Override public String toString(final int index, final int length, final java.nio.charset.Charset charset) {
        if (index == readerIndex()) needText(length);
        return super.toString(index, length, charset);
    }

    /** Asked by arrays before they read, so what they need has to be there */
    /** A step that throws the rest away doesn't take back what it has asked for */
    @Override public ByteBuf clear() {
        return this;
    }
    @Override public boolean isReadable(final int size) {
        if (size > 0 && size <= maxCapacity() - readerIndex()) need(size);
        return super.isReadable(size);
    }

    /** Asked once at the beginning by NBT, which is read through a stream, and by arrays with their length */
    @Override public int readableBytes() {
        final boolean goesOn = CALLER.walk(frames -> frames.skip(1).limit(3)
            .anyMatch(it -> it.getDeclaringClass() == ByteBufInputStream.class || ARRAYS.contains(it.getDeclaringClass().getSimpleName()) && it.getMethodName().equals("read")));
        return goesOn ? maxCapacity() - readerIndex() : super.readableBytes();
    }

    private static final java.util.Set<String> ARRAYS = java.util.Set.of("LongArrayType", "IntArrayType", "FloatArrayType", "FixedByteArrayType");

    byte[] bytes() {
        final byte[] all = new byte[writerIndex()];
        getBytes(0, all);
        return all;
    }
}
