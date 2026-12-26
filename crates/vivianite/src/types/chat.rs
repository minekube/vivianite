use super::{AnyTag, ByteArray, Holder, Named, Text, Type, VarInt};
use crate::nbt::Tag;
use crate::value::boxed;
use crate::{Error, ErrorKind, Input};

/// Bits, the lowest one of the first byte first. The value has no zeros at its end, as in Java.
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/BitSetType.java
#[derive(Debug, Clone, Copy)]
pub struct BitSet {
    /// `None` writes the number of bytes in front of them
    pub bits: Option<usize>,
}

impl Type for BitSet {
    type Value = Vec<u8>;

    fn read(&self, input: &mut Input<'_>) -> Result<Vec<u8>, Error> {
        let length = self.bits.map_or_else(|| VarInt::get_length(input), |it| Ok(it.div_ceil(8)))?;
        let bytes = input.take(length)?;
        let end = bytes.iter().rposition(|it| *it != 0).map_or(0, |it| it + 1);
        Ok(bytes.get(..end).unwrap_or_default().to_vec())
    }

    fn write(&self, output: &mut Vec<u8>, value: &Vec<u8>) -> Result<(), Error> {
        let Some(bits) = self.bits else {
            VarInt::put_length(output, value.len())?;
            output.extend_from_slice(value);
            return Ok(());
        };
        let used =
            value.iter().rposition(|it| *it != 0).map_or(0, |it| it * 8 + 8 - value.get(it).map_or(0, |it| it.leading_zeros() as usize));
        if used > bits {
            return Err(ErrorKind::Limit("a set of bits").into());
        }
        let length = bits.div_ceil(8);
        output.extend((0..length).map(|it| value.get(it).copied().unwrap_or_default()));
        Ok(())
    }
}

/// The key that a player signs messages with
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/ProfileKey.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileKey {
    pub expires_at: i64,
    pub public_key: Vec<u8>,
    pub signature: Vec<u8>,
}

// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/type/types/misc/ProfileKeyType.java
#[derive(Debug, Clone, Copy)]
pub struct KeyOfProfile;

impl KeyOfProfile {
    const PUBLIC_KEY: ByteArray = ByteArray::with_max(512);
    const SIGNATURE: ByteArray = ByteArray::with_max(4096);
}

impl Type for KeyOfProfile {
    type Value = ProfileKey;

    fn read(&self, input: &mut Input<'_>) -> Result<ProfileKey, Error> {
        let (expires_at, public_key, signature) = (input.i64()?, Self::PUBLIC_KEY.read(input)?, Self::SIGNATURE.read(input)?);
        Ok(ProfileKey { expires_at, public_key, signature })
    }

    fn write(&self, output: &mut Vec<u8>, value: &ProfileKey) -> Result<(), Error> {
        output.extend_from_slice(&value.expires_at.to_be_bytes());
        Self::PUBLIC_KEY.write(output, &value.public_key)?;
        Self::SIGNATURE.write(output, &value.signature)
    }
}

/// How a message is shown and how it is read aloud
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/ChatType.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChatType([Decoration; 2]);

#[derive(Debug, Clone, PartialEq)]
struct Decoration {
    translation_key: String,
    parameters: Vec<i32>,
    style: Option<Tag>,
}

boxed!(ProfileKey, Holder<ChatType>);

#[derive(Debug)]
pub(crate) struct ChatTypes;

pub(crate) const CHAT_TYPE: &Named<ChatTypes> = {
    static TYPE: Named<ChatTypes> = Named::new("ChatType.TYPE", ChatTypes);
    &TYPE
};

const STYLE: AnyTag = AnyTag { is_trusted: true };

impl Decoration {
    fn read(input: &mut Input<'_>) -> Result<Self, Error> {
        let translation_key = Text::MAX.read(input)?;
        let length = VarInt::get_length(input)?;
        if length > input.remaining() / 4 {
            return Err(ErrorKind::Limit("an array of numbers").into());
        }
        let parameters = (0..length).map(|_| input.i32()).collect::<Result<_, _>>()?;
        Ok(Self { translation_key, parameters, style: STYLE.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>) -> Result<(), Error> {
        Text::MAX.write(output, &self.translation_key)?;
        VarInt::put_length(output, self.parameters.len())?;
        output.extend(self.parameters.iter().flat_map(|it| it.to_be_bytes()));
        STYLE.write(output, &self.style)
    }
}

impl Type for ChatTypes {
    type Value = Holder<ChatType>;

    fn read(&self, input: &mut Input<'_>) -> Result<Holder<ChatType>, Error> {
        Holder::read(input, |input| Ok(ChatType([Decoration::read(input)?, Decoration::read(input)?])))
    }

    fn write(&self, output: &mut Vec<u8>, value: &Holder<ChatType>) -> Result<(), Error> {
        value.write(output, |output, it| it.0.iter().try_for_each(|it| it.write(output)))
    }
}
