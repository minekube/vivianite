use crate::State;
use std::fmt;
use vivianite_nbt as nbt;

/// Why a packet could not be translated, and where. What Java calls an `InformativeException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(Box<Details>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Details {
    kind: ErrorKind,
    /// The Java name of the type that was read or written
    of_type: Option<&'static str>,
    step: Option<&'static str>,
    packet: Option<(State, i32)>,
    /// Where in this crate it was seen. Only in builds for tests, as each place would cost some bytes of the program.
    #[cfg(debug_assertions)]
    place: &'static std::panic::Location<'static>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The packet ended too early, or its NBT is wrong
    Nbt(nbt::Error),
    /// Something is longer or deeper than allowed
    Limit(&'static str),
    /// Bytes that mean nothing
    Malformed(&'static str),
    /// A step wants to read a value that the step before has written with another type
    WrongType { found: &'static str },
    /// A step asks for a value that the packet doesn't have
    NoSuchValue { index: usize },
    /// This part of ViaVersion has no port yet
    NotPorted(&'static str),
    /// These versions can't be connected
    NoPath,
}

impl Error {
    pub fn kind(&self) -> &ErrorKind {
        &self.0.kind
    }

    /// The step, by its name in Java
    pub fn step(&self) -> Option<&'static str> {
        self.0.step
    }

    /// The state and the number that the packet had when the step got it
    pub fn packet(&self) -> Option<(State, i32)> {
        self.0.packet
    }

    // The innermost place is what helps, so all of these keep what is already there

    pub(crate) fn of_type(mut self, name: &'static str) -> Self {
        self.0.of_type.get_or_insert(name);
        self
    }

    pub(crate) fn in_step(mut self, step: &'static str, state: State, id: i32) -> Self {
        self.0.step.get_or_insert(step);
        self.0.packet.get_or_insert((state, id));
        self
    }
}

impl From<ErrorKind> for Error {
    #[cold]
    #[cfg_attr(debug_assertions, track_caller)]
    fn from(kind: ErrorKind) -> Self {
        Self(Box::new(Details {
            kind,
            of_type: None,
            step: None,
            packet: None,
            #[cfg(debug_assertions)]
            place: std::panic::Location::caller(),
        }))
    }
}

impl From<nbt::Error> for Error {
    #[cold]
    #[cfg_attr(debug_assertions, track_caller)]
    fn from(error: nbt::Error) -> Self {
        ErrorKind::Nbt(error).into()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Details { kind, of_type, step, packet, .. } = &*self.0;
        match kind {
            ErrorKind::Nbt(error) => error.fmt(f)?,
            ErrorKind::Limit(what) => write!(f, "{what} is larger than allowed")?,
            ErrorKind::Malformed(what) => write!(f, "{what} is malformed")?,
            ErrorKind::WrongType { found } => write!(f, "the next value has the type {found}")?,
            ErrorKind::NoSuchValue { index } => write!(f, "there is no value {index} of this type")?,
            ErrorKind::NotPorted(what) => write!(f, "{what} is not ported yet")?,
            ErrorKind::NoPath => f.write_str("there is no way between these versions")?,
        }
        if let Some(name) = of_type {
            write!(f, ", type {name}")?;
        }
        if let Some(step) = step {
            write!(f, ", in {step}")?;
        }
        if let Some((state, id)) = packet {
            write!(f, ", packet {id:#04x} of {state:?}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}
