//! How values are written in packets

mod array;
mod number;
mod optional;
mod text;
mod uuid;

pub use array::{ByteArray, RemainingBytes};
pub use number::{
    Boolean, Byte, Double, Float, Int, Long, OptionalVarInt, Short, UnsignedByte, UnsignedInt, UnsignedShort, VarInt, VarLong,
};
pub use optional::Optional;
pub use text::Text;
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
}

impl<T> Deref for Named<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inner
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
    OPTIONAL_UUID: Optional<Uuid> = Optional(Uuid);
    VAR_INT: VarInt = VarInt;
    OPTIONAL_VAR_INT: OptionalVarInt = OptionalVarInt;
    BOOL_OPTIONAL_VAR_INT: Optional<VarInt> = Optional(VarInt);
    VAR_LONG: VarLong = VarLong;
    SERVERBOUND_CUSTOM_PAYLOAD_DATA: RemainingBytes = RemainingBytes { max: 32_767 };
}
