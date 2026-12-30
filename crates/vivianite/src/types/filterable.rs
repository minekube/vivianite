//! Pages of books, of which players can get another one than what somebody wrote
// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/Filterable.java

use super::{Array, Named, OPTIONAL_STRING, OPTIONAL_TAG, Of, STRING, TAG, Type};
use crate::nbt::Tag;
use crate::{Error, Input};

// Ported from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FilterableString.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FilterableString {
    pub(crate) raw: String,
    pub(crate) filtered: Option<String>,
}

/// The first one can be the tag that is none too
// Partly from: ViaVersion/api/src/main/java/com/viaversion/viaversion/api/minecraft/item/data/FilterableComponent.java
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FilterableComponent {
    pub(crate) raw: Option<Tag>,
    pub(crate) filtered: Option<Tag>,
}

#[derive(Debug)]
pub(crate) struct FilterableStringType;
#[derive(Debug)]
pub(crate) struct FilterableComponentType;

impl Type for FilterableStringType {
    type Value = FilterableString;

    fn read(&self, input: &mut Input<'_>) -> Result<FilterableString, Error> {
        Ok(FilterableString { raw: STRING.read(input)?, filtered: OPTIONAL_STRING.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &FilterableString) -> Result<(), Error> {
        STRING.write(output, &value.raw)?;
        OPTIONAL_STRING.write(output, &value.filtered)
    }
}

impl Type for FilterableComponentType {
    type Value = FilterableComponent;

    fn read(&self, input: &mut Input<'_>) -> Result<FilterableComponent, Error> {
        Ok(FilterableComponent { raw: TAG.read(input)?, filtered: OPTIONAL_TAG.read(input)? })
    }

    fn write(&self, output: &mut Vec<u8>, value: &FilterableComponent) -> Result<(), Error> {
        TAG.write(output, &value.raw)?;
        OPTIONAL_TAG.write(output, &value.filtered)
    }
}

crate::value::boxed!(FilterableString, FilterableComponent, Vec<FilterableString>, Vec<FilterableComponent>);

pub(crate) const PAGES: &Named<Array<Of<FilterableStringType>>> = {
    static IT: Named<Array<Of<FilterableStringType>>> = Named::new("FilterableString.ARRAY_TYPE", Array(Of(TITLE)));
    &IT
};

pub(crate) const TITLE: &Named<FilterableStringType> = {
    static IT: Named<FilterableStringType> = Named::new("FilterableString.TYPE", FilterableStringType);
    &IT
};

pub(crate) const TEXT_PAGES: &Named<Array<Of<FilterableComponentType>>> = {
    static ONE: Named<FilterableComponentType> = Named::new("FilterableComponent.TYPE", FilterableComponentType);
    static IT: Named<Array<Of<FilterableComponentType>>> = Named::new("FilterableComponent.ARRAY_TYPE", Array(Of(&ONE)));
    &IT
};
