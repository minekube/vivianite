import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.buffer.UnpooledByteBufAllocator;
import io.netty.buffer.UnpooledHeapByteBuf;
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
    private final RandomGenerator random;

    Inventing(final RandomGenerator random) {
        super(UnpooledByteBufAllocator.DEFAULT, 256, LIMIT);
        this.random = random;
    }

    private void need(final int bytes) {
        final int missing = readerIndex() + bytes - writerIndex();
        for (int i = 0; i < missing; i++) {
            final int kind = random.nextInt(16);
            writeByte(kind < 6 ? random.nextInt(2) : kind < 12 ? random.nextInt(8) : kind < 15 ? random.nextInt(0x80) : random.nextInt(0x100));
        }
    }

    /** Text is made of letters, or it wouldn't be valid UTF-8 */
    private void needText(final int bytes) {
        final int missing = readerIndex() + bytes - writerIndex();
        for (int i = 0; i < missing; i++) writeByte('a' + random.nextInt(4));
    }

    @Override public byte readByte() { need(1); return super.readByte(); }
    @Override public boolean readBoolean() { need(1); return super.readByte() != 0; }
    @Override public short readUnsignedByte() { need(1); return super.readUnsignedByte(); }
    @Override public short readShort() { need(2); return super.readShort(); }
    @Override public int readUnsignedShort() { need(2); return super.readUnsignedShort(); }
    @Override public int readInt() { need(4); return super.readInt(); }
    @Override public long readUnsignedInt() { need(4); return super.readUnsignedInt(); }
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

    byte[] bytes() {
        final byte[] all = new byte[writerIndex()];
        getBytes(0, all);
        return all;
    }
}
