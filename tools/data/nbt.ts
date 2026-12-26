/** As much of NBT as the files of ViaVersion need */

export type Tag = number | string | Uint8Array | Int32Array | Tag[] | Compound;
/** Keeps the order of the file, also for names that look like numbers */
export class Compound extends Map<string, Tag> {}

export const parseNbt = (bytes: Uint8Array): Compound => {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  const utf8 = new TextDecoder("utf-8", { fatal: true });
  let at = 0;
  const skip = (length: number) => (at += length) - length;
  const text = () => {
    const length = view.getUint16(skip(2));
    const start = skip(length);
    return utf8.decode(bytes.subarray(start, at));
  };
  const read = (type: number): Tag => {
    switch (type) {
      case 1: return view.getInt8(skip(1));
      case 2: return view.getInt16(skip(2));
      case 3: return view.getInt32(skip(4));
      case 5: return view.getFloat32(skip(4));
      case 6: return view.getFloat64(skip(8));
      case 7: {
        const length = view.getInt32(skip(4));
        const start = skip(length);
        return bytes.slice(start, at);
      }
      case 8: return text();
      case 9: {
        const element = view.getUint8(skip(1));
        return Array.from({ length: view.getInt32(skip(4)) }, () => read(element));
      }
      case 10: {
        const compound = new Compound();
        for (let type = view.getUint8(skip(1)); type !== 0; type = view.getUint8(skip(1))) {
          const name = text();
          compound.set(name, read(type));
        }
        return compound;
      }
      case 11: return Int32Array.from({ length: view.getInt32(skip(4)) }, () => view.getInt32(skip(4)));
      // A long would lose digits, and no mapping has one
      default: throw new Error(`the type ${type} is not expected`);
    }
  };
  if (view.getUint8(skip(1)) !== 10) throw new Error("it is no compound");
  text();
  const root = read(10) as Compound;
  if (at !== bytes.length) throw new Error("something follows the end");
  return root;
};
