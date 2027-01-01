use std::collections::BTreeMap;

use crate::generated::v1_17_1_to_1_18::protocol_storables1_18::ProtocolStorables1_18;
use crate::squeezed::Squeezed;
use crate::types::{BOOLEAN, BYTE_ARRAY_PRIMITIVE, LONG_ARRAY_PRIMITIVE, LongArray, Type, VAR_INT, VarInt};
use crate::{Context, Error, ErrorKind, Input, Wrapper};

/// The light of each chunk of a world, and which chunks the client has
// Instead of: ChunkLightStorage #76b9d6b0
#[derive(Debug, Clone, Default)]
pub(crate) struct ChunkLightStorage {
    chunks: BTreeMap<(i32, i32), Lit>,
    bytes: usize,
}

#[derive(Debug, Clone, Default)]
struct Lit {
    is_loaded: bool,
    light: Option<Light>,
}

/// What the packet of 1.17 said about the light of a chunk, as bytes. Most parts of it have the same light everywhere, and those are one byte.
#[derive(Debug, Clone)]
pub(crate) struct Light(Squeezed);

const MASKS: usize = 4;
const VARIED: u8 = 0;
const UNIFORM: u8 = 1;

impl ChunkLightStorage {
    /// A server that sends all that it can has 4,225 of them, with about 20 KiB each
    const MAX_CHUNKS: usize = 65536;
    const MAX_BYTES: usize = 128 << 20;

    fn chunk(&mut self, x: i32, z: i32) -> Result<&mut Lit, Error> {
        if self.chunks.len() >= Self::MAX_CHUNKS && !self.chunks.contains_key(&(x, z)) {
            return Err(ErrorKind::Limit("chunks").into());
        }
        Ok(self.chunks.entry((x, z)).or_default())
    }

    fn is_loaded(&self, x: i32, z: i32) -> bool {
        self.chunks.get(&(x, z)).is_some_and(|it| it.is_loaded)
    }

    pub(crate) fn load(&mut self, x: i32, z: i32) -> Result<Option<&Light>, Error> {
        let chunk = self.chunk(x, z)?;
        chunk.is_loaded = true;
        Ok(chunk.light.as_ref())
    }

    fn store(&mut self, x: i32, z: i32, light: Light) -> Result<(), Error> {
        let added = light.0.len();
        let old = self.chunk(x, z)?.light.replace(light).map_or(0, |it| it.0.len());
        self.bytes = (self.bytes + added).saturating_sub(old);
        if self.bytes > Self::MAX_BYTES { Err(ErrorKind::Limit("the light of chunks").into()) } else { Ok(()) }
    }

    fn forget(&mut self, x: i32, z: i32) {
        let light = self.chunks.remove(&(x, z)).and_then(|it| it.light);
        self.bytes = self.bytes.saturating_sub(light.map_or(0, |it| it.0.len()));
    }
}

pub(crate) fn storage<'a>(context: &'a mut Context<'_>) -> Result<&'a mut ChunkLightStorage, Error> {
    Ok(&mut context.storage::<ProtocolStorables1_18>()?.chunk_light_storage)
}

// Instead of: ChunkLightStorage.clear/2 #7340f97d
pub(crate) fn clear(context: &mut Context<'_>, x: i32, z: i32) -> Result<(), Error> {
    storage(context)?.forget(x, z);
    Ok(())
}

// Instead of: ChunkLightStorage.clear/0 #ac0d24aa
pub(crate) fn clear_all(context: &mut Context<'_>) -> Result<(), Error> {
    *storage(context)? = ChunkLightStorage::default();
    Ok(())
}

/// The light of a chunk comes before it, and now belongs into it. It is kept until the chunk is gone, as the server can send the chunk again
/// without it, which is the setting `cache-1_17-light` as it is delivered.
// Instead of: WorldPacketRewriter1_18.register/1 LIGHT_UPDATE #fda8888a
pub(crate) fn update(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    let x = *wrapper.passthrough(VAR_INT)?;
    let z = *wrapper.passthrough(VAR_INT)?;
    if !storage(context)?.is_loaded(x, z) {
        wrapper.cancel();
    }
    let mut light = vec![u8::from(*wrapper.passthrough(BOOLEAN)?)];
    for _ in 0..MASKS {
        LongArray.write(&mut light, wrapper.passthrough(LONG_ARRAY_PRIMITIVE)?)?;
    }
    // From the sky, then from blocks
    for _ in 0..2 {
        let parts = *wrapper.passthrough(VAR_INT)?;
        if parts < 0 {
            return Err(ErrorKind::Malformed("light").into());
        }
        VarInt::put(&mut light, parts);
        for _ in 0..parts {
            let part = wrapper.passthrough(BYTE_ARRAY_PRIMITIVE)?;
            VarInt::put_length(&mut light, part.len())?;
            match part.first() {
                Some(first) if part.iter().all(|it| it == first) => light.extend([UNIFORM, *first]),
                _ => {
                    light.push(VARIED);
                    light.extend_from_slice(part);
                }
            }
        }
    }
    storage(context)?.store(x, z, Light(Squeezed::new(&light)))
}

impl Light {
    /// Writes it behind a chunk
    pub(crate) fn write(&self, wrapper: &mut Wrapper<'_>) -> Result<(), Error> {
        let light = self.0.bytes()?;
        let input = &mut Input::new(&light, Input::CLIENTBOUND_DEPTH);
        wrapper.write(BOOLEAN, input.u8()? != 0);
        for _ in 0..MASKS {
            wrapper.write(LONG_ARRAY_PRIMITIVE, LongArray.read(input)?);
        }
        for _ in 0..2 {
            let parts = VarInt::get(input)?;
            wrapper.write(VAR_INT, parts);
            for _ in 0..parts {
                let length = VarInt::get_length(input)?;
                let part = if input.u8()? == UNIFORM { vec![input.u8()?; length] } else { input.take(length)?.to_vec() };
                wrapper.write(BYTE_ARRAY_PRIMITIVE, part);
            }
        }
        Ok(())
    }
}

/// What Java writes for a chunk whose light never came: none anywhere
pub(crate) fn write_none(wrapper: &mut Wrapper<'_>, sections: usize) {
    let everywhere = crate::chunk::old::mask_of((0..sections + 2).map(|_| true));
    wrapper.write(BOOLEAN, false);
    wrapper.write(LONG_ARRAY_PRIMITIVE, Vec::new());
    wrapper.write(LONG_ARRAY_PRIMITIVE, Vec::new());
    wrapper.write(LONG_ARRAY_PRIMITIVE, everywhere.clone());
    wrapper.write(LONG_ARRAY_PRIMITIVE, everywhere);
    wrapper.write(VAR_INT, 0);
    wrapper.write(VAR_INT, 0);
}
