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

    Inventing(final RandomGenerator random) {
        this(random, LIMIT, List.of());
    }

    Inventing(final RandomGenerator random, final int limit, final List<Dictionary> dictionaries) {
        super(UnpooledByteBufAllocator.DEFAULT, 256, limit);
        this.random = random;
        this.dictionaries = dictionaries;
    }

    private boolean isMissing() {
        return readerIndex() == writerIndex();
    }

    /** Whether one of the callers is a method of this name, or of this class */
    private static boolean calledBy(final String name) {
        return CALLER.walk(frames -> frames.skip(2).limit(6).anyMatch(it -> it.getMethodName().equals(name) || it.getDeclaringClass().getSimpleName().equals(name)));
    }

    /** The first byte of something: maybe a word that a step knows, or a number of variable length */
    private void needStart() {
        if (!isMissing() || dictionaries.isEmpty() || random.nextBoolean()) return;
        if (calledBy("StringType")) {
            final byte[] word = word().getBytes(StandardCharsets.UTF_8);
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
            writeByte(caller.equals("TagType") && random.nextInt(4) == 0 ? 8 : 10);
        }
    }

    private String word() {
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
        if (bytes == 4 && isMissing() && !dictionaries.isEmpty() && random.nextInt(4) == 0) {
            writeInt(number());
        } else if (isMissing() && random.nextBoolean()) {
            for (int i = 1; i < bytes; i++) writeByte(0);
            writeByte(random.nextInt(5));
        } else {
            need(bytes);
        }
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

    @Override public byte readByte() { needRoot(); needStart(); need(1); return super.readByte(); }
    @Override public boolean readBoolean() { need(1); return super.readByte() != 0; }
    @Override public short readUnsignedByte() { need(1); return super.readUnsignedByte(); }
    @Override public short readShort() { needNumber(2); return super.readShort(); }
    @Override public int readUnsignedShort() { needTagText(); needNumber(2); return super.readUnsignedShort(); }
    @Override public int readInt() { needNumber(4); return super.readInt(); }
    @Override public long readUnsignedInt() { needNumber(4); return super.readUnsignedInt(); }
    @Override public long readLong() { need(8); return super.readLong(); }
    @Override public float readFloat() { need(4); return super.readFloat(); }
    @Override public double readDouble() { need(8); return super.readDouble(); }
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

    /** NBT is read through a stream that asks once at the beginning how much there is */
    @Override public int readableBytes() {
        final boolean stream = CALLER.walk(frames -> frames.skip(1).limit(3).anyMatch(it -> it.getDeclaringClass() == ByteBufInputStream.class));
        return stream ? maxCapacity() - readerIndex() : super.readableBytes();
    }

    byte[] bytes() {
        final byte[] all = new byte[writerIndex()];
        getBytes(0, all);
        return all;
    }
}
