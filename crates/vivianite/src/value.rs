use crate::types::{BlockPosition, ChunkPosition};
use std::any::Any;
use std::fmt;

/// A value of a packet between two steps. Numbers are in place, everything else is in a box.
#[derive(Default)]
pub enum Value {
    #[default]
    Nothing,
    Bool(bool),
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    OptionalInt(Option<i32>),
    Block(BlockPosition),
    Chunk(ChunkPosition),
    Boxed(Box<dyn Any + Send>),
}

/// What a [crate::types::Type] can have as its value
pub trait Stored: Sized + Send + 'static {
    fn into_value(self) -> Value;
    fn from_value(value: Value) -> Option<Self>;
    fn as_ref(value: &Value) -> Option<&Self>;
    fn as_mut(value: &mut Value) -> Option<&mut Self>;
}

macro_rules! in_place {
    ($($type:ty: $variant:ident),*) => {
        $(impl Stored for $type {
            fn into_value(self) -> Value {
                Value::$variant(self)
            }
            fn from_value(value: Value) -> Option<Self> {
                if let Value::$variant(it) = value { Some(it) } else { None }
            }
            fn as_ref(value: &Value) -> Option<&Self> {
                if let Value::$variant(it) = value { Some(it) } else { None }
            }
            fn as_mut(value: &mut Value) -> Option<&mut Self> {
                if let Value::$variant(it) = value { Some(it) } else { None }
            }
        })*
    };
}

in_place!(
    bool: Bool, i8: Byte, i16: Short, i32: Int, i64: Long, f32: Float, f64: Double, Option<i32>: OptionalInt, BlockPosition: Block,
    ChunkPosition: Chunk
);

macro_rules! boxed {
    ($($type:ty),* $(,)?) => {
        $(impl $crate::value::Stored for $type {
            fn into_value(self) -> $crate::Value {
                $crate::Value::Boxed(Box::new(self))
            }
            fn from_value(value: $crate::Value) -> Option<Self> {
                if let $crate::Value::Boxed(it) = value { it.downcast().ok().map(|it| *it) } else { None }
            }
            fn as_ref(value: &$crate::Value) -> Option<&Self> {
                if let $crate::Value::Boxed(it) = value { it.downcast_ref() } else { None }
            }
            fn as_mut(value: &mut $crate::Value) -> Option<&mut Self> {
                if let $crate::Value::Boxed(it) = value { it.downcast_mut() } else { None }
            }
        })*
    };
}
pub(crate) use boxed;

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nothing => f.write_str("nothing"),
            Value::Bool(it) => it.fmt(f),
            Value::Byte(it) => it.fmt(f),
            Value::Short(it) => it.fmt(f),
            Value::Int(it) => it.fmt(f),
            Value::Long(it) => it.fmt(f),
            Value::Float(it) => it.fmt(f),
            Value::Double(it) => it.fmt(f),
            Value::OptionalInt(it) => it.fmt(f),
            Value::Block(it) => it.fmt(f),
            Value::Chunk(it) => it.fmt(f),
            Value::Boxed(_) => f.write_str("..."),
        }
    }
}
