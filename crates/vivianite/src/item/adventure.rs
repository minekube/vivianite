//! The blocks on which something can be used, as far as steps look into them

use super::LazyComponents;
use super::components::{BLOCKS_OF_PREDICATE, COMPONENT_MATCHERS1_21_5, OPTIONAL_COMPOUND, STATE_MATCHERS};
use super::shape::{Copying, read_length};
use crate::java::Either;
use crate::nbt::Compound;
use crate::types::{BOOLEAN, HOLDER_SET, HolderSet, Named, OPTIONAL_COMPOUND_TAG, OPTIONAL_STRING, STRING, Type, VarInt};
use crate::value::boxed;
use crate::version_types::TYPES_1_21_5;
use crate::{Error, Input};

#[derive(Debug, Clone)]
pub(crate) struct AdventureModePredicate {
    pub(crate) predicates: Vec<BlockPredicate>,
    /// Is part of it until 1.21.4
    pub(crate) show_in_tooltip: bool,
}

/// Its parts as Java writes them
#[derive(Debug, Clone)]
pub(crate) struct BlockPredicate {
    /// The blocks, their states and their tag
    block: Vec<u8>,
    /// What the components of the block must be, since 1.21.5
    components: Vec<u8>,
}

impl BlockPredicate {
    /// The same without anything about components
    pub(crate) fn without_components(&self) -> Self {
        Self { block: self.block.clone(), components: vec![0, 0] }
    }
}

/// Which value a property of a block must have
#[derive(Debug, Clone)]
pub(crate) struct StatePropertyMatcher {
    pub(crate) name: String,
    pub(crate) matcher: Either<String, RangedMatcher>,
}

#[derive(Debug, Clone)]
pub(crate) struct RangedMatcher {
    pub(crate) min_value: Option<String>,
    pub(crate) max_value: Option<String>,
}

impl BlockPredicate {
    pub(crate) fn new(
        blocks: Option<HolderSet>,
        matchers: Option<Vec<StatePropertyMatcher>>,
        tag: Option<Compound>,
    ) -> Result<Self, Error> {
        let mut block = Vec::new();
        BOOLEAN.write(&mut block, &blocks.is_some())?;
        if let Some(blocks) = blocks {
            HOLDER_SET.write(&mut block, &blocks)?;
        }
        BOOLEAN.write(&mut block, &matchers.is_some())?;
        if let Some(matchers) = matchers {
            VarInt::put_length(&mut block, matchers.len())?;
            for it in matchers {
                STRING.write(&mut block, &it.name)?;
                BOOLEAN.write(&mut block, &matches!(it.matcher, Either::Left(_)))?;
                match &it.matcher {
                    Either::Left(value) => STRING.write(&mut block, value)?,
                    Either::Right(range) => {
                        OPTIONAL_STRING.write(&mut block, &range.min_value)?;
                        OPTIONAL_STRING.write(&mut block, &range.max_value)?;
                    }
                }
            }
        }
        OPTIONAL_COMPOUND_TAG.write(&mut block, &tag)?;
        Ok(Self { block, components: vec![0, 0] })
    }

    /// What the bytes say, one after the other
    #[allow(clippy::type_complexity)] // Three getters of Java, each of which takes one of them
    fn parts(&self) -> Result<(Option<HolderSet>, Option<Vec<StatePropertyMatcher>>, Option<Compound>), Error> {
        let input = &mut Input::new(&self.block, Input::CLIENTBOUND_DEPTH);
        let blocks = if BOOLEAN.read(input)? { Some(HOLDER_SET.read(input)?) } else { None };
        let matchers = if BOOLEAN.read(input)? {
            let count = read_length(input, usize::MAX)?;
            let matcher = |_| {
                let name = STRING.read(input)?;
                let matcher = if BOOLEAN.read(input)? {
                    Either::Left(STRING.read(input)?)
                } else {
                    Either::Right(RangedMatcher { min_value: OPTIONAL_STRING.read(input)?, max_value: OPTIONAL_STRING.read(input)? })
                };
                Ok(StatePropertyMatcher { name, matcher })
            };
            Some((0..count).map(matcher).collect::<Result<_, Error>>()?)
        } else {
            None
        };
        Ok((blocks, matchers, OPTIONAL_COMPOUND_TAG.read(input)?))
    }

    pub(crate) fn blocks(&self) -> Result<Option<HolderSet>, Error> {
        Ok(self.parts()?.0)
    }

    pub(crate) fn matchers(&self) -> Result<Option<Vec<StatePropertyMatcher>>, Error> {
        Ok(self.parts()?.1)
    }

    pub(crate) fn tag(&self) -> Result<Option<Compound>, Error> {
        Ok(self.parts()?.2)
    }
}

boxed!(AdventureModePredicate);

pub(crate) struct AdventureModeType {
    /// The components of the version, if a predicate can ask for them
    components: Option<&'static LazyComponents>,
}

static TYPE1_20_5: Named<AdventureModeType> = Named::new("ADVENTURE1_20_5", AdventureModeType { components: None });
static TYPE1_21_5: Named<AdventureModeType> =
    Named::new("ADVENTURE1_21_5", AdventureModeType { components: Some(TYPES_1_21_5.components) });
pub(crate) const ADVENTURE1_20_5: &Named<AdventureModeType> = &TYPE1_20_5;
pub(crate) const ADVENTURE1_21_5: &Named<AdventureModeType> = &TYPE1_21_5;

impl Type for AdventureModeType {
    type Value = AdventureModePredicate;

    fn read(&self, input: &mut Input<'_>) -> Result<AdventureModePredicate, Error> {
        let none = super::Components::default();
        let copying = Copying { components: self.components.map_or(&none, |it| &**it), rewriting: None, texts: None, context: None };
        let mut predicates = Vec::new();
        for _ in 0..read_length(input, usize::MAX)? {
            let (mut block, mut components) = (Vec::new(), Vec::new());
            for shape in [&BLOCKS_OF_PREDICATE, &STATE_MATCHERS, &OPTIONAL_COMPOUND] {
                shape.copy(input, &mut block, &copying)?;
            }
            if self.components.is_some() {
                COMPONENT_MATCHERS1_21_5.copy(input, &mut components, &copying)?;
            }
            predicates.push(BlockPredicate { block, components });
        }
        Ok(AdventureModePredicate { predicates, show_in_tooltip: self.components.is_some() || BOOLEAN.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &AdventureModePredicate) -> Result<(), Error> {
        VarInt::put_length(output, value.predicates.len())?;
        for it in &value.predicates {
            output.extend_from_slice(&it.block);
            if self.components.is_some() {
                output.extend_from_slice(&it.components);
            }
        }
        if self.components.is_none() {
            output.push(value.show_in_tooltip.into());
        }
        Ok(())
    }
}
