//! How values are written in packets

mod array;
mod chat;
pub(crate) mod effects;
pub(crate) mod filterable;
mod holder_set;
mod nbt;
mod number;
pub(crate) mod old;
mod optional;
mod position;
mod sound;
mod text;
mod uuid;

pub use array::{Array, ByteArray, IntArray, LongArray, Present, RemainingBytes, ShortArray, VarIntArray};
pub use chat::{BitSet, KeyOfProfile, PlayerMessageSignature, ProfileKey, SignatureOfMessage};
pub use holder_set::{HolderSet, Holders};
pub use nbt::{AnyTag, CompoundTag, CompoundTagHolder, Entry, LengthPrefixedTag, OptionalCompoundTag, OptionalTag, RegistryEntry};
pub use number::{
    Boolean, Byte, Double, Float, Int, Long, OptionalVarInt, Short, UnsignedByte, UnsignedInt, UnsignedShort, VarInt, VarLong,
};
pub use old::{PackedTag, PositionWithHeight, ShortByteArray, ShortIntArray};
pub use optional::Optional;
pub use position::{
    BlockChange, BlockFace, BlockPosition, BlockPosition1_8, BlockPosition1_14, Chunk, ChunkPosition, GlobalBlockPosition, GlobalPosition,
    LowPrecisionVector, OldBlockChange, VarLongBlockChange, Vector,
};
pub use sound::{Holder, HolderOf, ProfileProperty, Property, Sound, SoundEvent};
pub use text::{Component, Text};
pub use uuid::Uuid;

use crate::value::Stored;
use crate::{Error, ErrorKind, Input, Value};
use std::any::TypeId;
use std::ops::Deref;
use std::sync::Arc;

/// Reads and writes one kind of value
pub trait Type: Send + Sync + 'static {
    type Value: Stored;

    fn read(&self, input: &mut Input<'_>) -> Result<Self::Value, Error>;

    fn write(&self, output: &mut Vec<u8>, value: &Self::Value) -> Result<(), Error>;

    /// `Type.getBaseClass()`: a step can read with one type what another one has written if both have this and the kind of value
    /// in common
    fn base(&self) -> TypeId {
        TypeId::of::<Self>()
    }
}

/// A type with a name and an identity.
///
/// As in Java the identity matters: `get`, `set` and `is` of a packet look for values that were written with exactly this type,
/// not with an equal one.
#[derive(Debug)]
pub struct Named<T> {
    name: &'static str,
    inner: T,
}

impl<T> Named<T> {
    pub const fn new(name: &'static str, inner: T) -> Self {
        Self { name, inner }
    }

    pub(crate) const fn inner_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}

impl<T> Deref for Named<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inner
    }
}

/// A type with a name as a part of another one
#[derive(Debug)]
pub struct Of<T: 'static>(pub &'static Named<T>);

impl<T: Type> Type for Of<T> {
    type Value = T::Value;

    fn read(&self, input: &mut Input<'_>) -> Result<T::Value, Error> {
        self.0.inner.read(input)
    }

    fn write(&self, output: &mut Vec<u8>, value: &T::Value) -> Result<(), Error> {
        self.0.inner.write(output, value)
    }

    fn base(&self) -> TypeId {
        self.0.inner.base()
    }
}

/// [Type] without its value, so that different ones can be in a list
pub(crate) trait AnyType: Send + Sync {
    fn name(&self) -> &'static str;
    fn base(&self) -> TypeId;
    fn output(&self) -> TypeId;
    fn write_value(&self, output: &mut Vec<u8>, value: &Value) -> Result<(), Error>;
}

impl<T: Type> AnyType for Named<T> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn base(&self) -> TypeId {
        self.inner.base()
    }

    fn output(&self) -> TypeId {
        TypeId::of::<T::Value>()
    }

    fn write_value(&self, output: &mut Vec<u8>, value: &Value) -> Result<(), Error> {
        let value = T::Value::as_ref(value).ok_or(ErrorKind::WrongType { found: "another value" })?;
        self.inner.write(output, value)
    }
}

/// A type as it is stored next to its value
#[derive(Clone)]
pub(crate) enum TypeRef {
    Static(&'static dyn AnyType),
    /// Made for one packet, for example a chunk with the height of its world
    Shared(Arc<dyn AnyType>),
}

impl TypeRef {
    pub(crate) fn is<T>(&self, other: &Named<T>) -> bool {
        // A name is in each, so no two of them have the same address
        std::ptr::addr_eq(&raw const **self, other)
    }
}

impl Deref for TypeRef {
    type Target = dyn AnyType;

    fn deref(&self) -> &(dyn AnyType + 'static) {
        match self {
            TypeRef::Static(it) => *it,
            TypeRef::Shared(it) => &**it,
        }
    }
}

/// What can be given to the functions of a packet: one of the constants, or a type that was made for this packet
pub trait AsType {
    type Type: Type;
    fn named(&self) -> &Named<Self::Type>;
    #[doc(hidden)]
    #[allow(private_interfaces)]
    fn to_ref(&self) -> TypeRef;
}

impl<T: Type> AsType for &'static Named<T> {
    type Type = T;

    fn named(&self) -> &Named<T> {
        self
    }

    #[allow(private_interfaces)]
    fn to_ref(&self) -> TypeRef {
        TypeRef::Static(*self)
    }
}

impl<T: Type> AsType for &Arc<Named<T>> {
    type Type = T;

    fn named(&self) -> &Named<T> {
        self
    }

    #[allow(private_interfaces)]
    fn to_ref(&self) -> TypeRef {
        TypeRef::Shared(Arc::clone(self) as Arc<dyn AnyType>)
    }
}

/// Reads a value and writes it again, `None` if it can't
type Again = fn(&mut Input<'_>, &mut Vec<u8>) -> Result<(), Error>;

macro_rules! types {
    ($($name:ident: $type:ty = $value:expr;)*) => {
        $(pub const $name: &Named<$type> = {
            static TYPE: Named<$type> = Named::new(stringify!($name), $value);
            &TYPE
        };)*

        /// All of the above by name, to compare them with Java
        pub const ALL: &[(&str, Again)] = &[$((stringify!($name), |input, output| {
            let value = $name.read(input)?;
            $name.write(output, &value)
        })),*];
    };
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/Types.java
types! {
    BYTE: Byte = Byte;
    UNSIGNED_BYTE: UnsignedByte = UnsignedByte;
    BYTE_ARRAY_PRIMITIVE: ByteArray = ByteArray::ANY;
    OPTIONAL_BYTE_ARRAY_PRIMITIVE: Optional<ByteArray> = Optional(ByteArray::ANY);
    REMAINING_BYTES: RemainingBytes = RemainingBytes::ANY;
    SHORT: Short = Short;
    UNSIGNED_SHORT: UnsignedShort = UnsignedShort;
    INT: Int = Int;
    UNSIGNED_INT: UnsignedInt = UnsignedInt;
    FLOAT: Float = Float;
    DOUBLE: Double = Double;
    LONG: Long = Long;
    BOOLEAN: Boolean = Boolean;
    STRING: Text = Text::MAX;
    OPTIONAL_STRING: Optional<Text> = Optional(Text::MAX);
    UUID: Uuid = Uuid;
    UUID_ARRAY: Array<Uuid> = Array(Uuid);
    OPTIONAL_UUID: Optional<Uuid> = Optional(Uuid);
    VAR_INT: VarInt = VarInt;
    OPTIONAL_VAR_INT: OptionalVarInt = OptionalVarInt;
    BOOL_OPTIONAL_VAR_INT: Optional<VarInt> = Optional(VarInt);
    VAR_LONG: VarLong = VarLong;
    COMPONENT: Component = Component;
    OPTIONAL_COMPONENT: Optional<Component> = Optional(Component);
    STRING_ARRAY: Array<Text> = Array(Text::MAX);
    VAR_INT_ARRAY_PRIMITIVE: VarIntArray = VarIntArray;
    INT_ARRAY_PRIMITIVE: IntArray = IntArray;
    FLOAT_ARRAY_PRIMITIVE: Array<Float> = Array(Float);
    BOOLEAN_ARRAY_PRIMITIVE: Array<Boolean> = Array(Boolean);
    LONG_ARRAY_PRIMITIVE: LongArray = LongArray;
    BLOCK_POSITION1_8: BlockPosition1_8 = BlockPosition1_8;
    BLOCK_POSITION1_14: BlockPosition1_14 = BlockPosition1_14;
    OPTIONAL_POSITION1_8: Optional<BlockPosition1_8> = Optional(BlockPosition1_8);
    OPTIONAL_POSITION_1_14: Optional<BlockPosition1_14> = Optional(BlockPosition1_14);
    BYTE_POSITION: PositionWithHeight = PositionWithHeight::Byte;
    U_BYTE_POSITION: PositionWithHeight = PositionWithHeight::UnsignedByte;
    SHORT_POSITION: PositionWithHeight = PositionWithHeight::Short;
    INT_POSITION: PositionWithHeight = PositionWithHeight::Int;
    SHORT_BYTE_ARRAY: ShortByteArray = ShortByteArray;
    INT_ARRAY: ShortIntArray = ShortIntArray;
    GLOBAL_POSITION: GlobalPosition = GlobalPosition;
    OPTIONAL_GLOBAL_POSITION: Optional<GlobalPosition> = Optional(GlobalPosition);
    LOW_PRECISION_VECTOR: LowPrecisionVector = LowPrecisionVector;
    CHUNK_POSITION: Chunk = Chunk;
    BLOCK_CHANGE_ARRAY: Array<OldBlockChange> = Array(OldBlockChange);
    VAR_LONG_BLOCK_CHANGE_ARRAY: Array<VarLongBlockChange> = Array(VarLongBlockChange);
    COMPOUND_TAG: CompoundTag = CompoundTag { is_trusted: false, has_name: false };
    TRUSTED_COMPOUND_TAG: CompoundTag = CompoundTag { is_trusted: true, has_name: false };
    NAMED_COMPOUND_TAG: CompoundTag = CompoundTag { is_trusted: false, has_name: true };
    OPTIONAL_COMPOUND_TAG: OptionalCompoundTag = OptionalCompoundTag(CompoundTag { is_trusted: false, has_name: false });
    OPTIONAL_NAMED_COMPOUND_TAG: OptionalCompoundTag = OptionalCompoundTag(CompoundTag { is_trusted: false, has_name: true });
    TAG: AnyTag = AnyTag { is_trusted: false };
    TRUSTED_TAG: AnyTag = AnyTag { is_trusted: true };
    OPTIONAL_TAG: OptionalTag = OptionalTag(AnyTag { is_trusted: false });
    TRUSTED_OPTIONAL_TAG: OptionalTag = OptionalTag(AnyTag { is_trusted: true });
    CUSTOM_CLICK_ACTION_TAG: LengthPrefixedTag = LengthPrefixedTag { max_length: 65536 };
    TRUSTED_COMPOUND_TAG_HOLDER: CompoundTagHolder = CompoundTagHolder;
    HOLDER_SET: Holders = Holders;
    REGISTRY_ENTRY: Entry = Entry;
    REGISTRY_ENTRY_ARRAY: Array<Entry> = Array(Entry);
    PROFILE_PROPERTY_ARRAY: Array<Property> = Array(Property);
    SOUND_EVENT: Sound = Sound;
    OPTIONAL_SOUND_EVENT: Optional<Sound> = Optional(Sound);
    BIT_SET: BitSet = BitSet { bits: None };
    ACKNOWLEDGED_BIT_SET: BitSet = BitSet { bits: Some(20) };
    PROFILE_ACTIONS_ENUM1_19_3: BitSet = BitSet { bits: Some(6) };
    PROFILE_ACTIONS_ENUM1_21_2: BitSet = BitSet { bits: Some(7) };
    PROFILE_ACTIONS_ENUM1_21_4: BitSet = BitSet { bits: Some(8) };
    PROFILE_KEY: KeyOfProfile = KeyOfProfile;
    OPTIONAL_PROFILE_KEY: Optional<KeyOfProfile> = Optional(KeyOfProfile);
    PLAYER_MESSAGE_SIGNATURE: SignatureOfMessage = SignatureOfMessage;
    OPTIONAL_PLAYER_MESSAGE_SIGNATURE: Optional<SignatureOfMessage> = Optional(SignatureOfMessage);
    PLAYER_MESSAGE_SIGNATURE_ARRAY: Array<SignatureOfMessage> = Array(SignatureOfMessage);
    KEY_SIGNATURE_BYTES: ByteArray = ByteArray::fixed(32);
    SIGNATURE_BYTES: ByteArray = ByteArray::fixed(256);
    OPTIONAL_SIGNATURE_BYTES: Optional<ByteArray> = Optional(ByteArray::fixed(256));
    SERVERBOUND_CUSTOM_PAYLOAD_DATA: RemainingBytes = RemainingBytes { max: 32_767 };
}
