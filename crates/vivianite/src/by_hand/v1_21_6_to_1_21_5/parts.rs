//! What a text that is put together here still has in common with the ones it was made of.
//!
//! The library that Java takes texts apart with makes new objects of everything, except the components of an item that is shown under the
//! mouse: they stay the tag of the server. Java then changes them there, so whoever makes a text of the same source again finds them
//! changed, and so does the second line of a text with two. Here a text has a number in their place while it is taken apart.

use super::storage::{TextAt, size_of};
use crate::generated::v1_21_6_to_1_21_5::RULES;
use crate::nbt::{Compound, Tag};
use crate::{Context, Error, ErrorKind, rewriter};
use std::ops::Range;

/// The name of the number. A server that sends one itself only gets another text of its own.
const NUMBER: &str = "\0";
/// All components in the texts that are made of the same ones
const MAX_SIZE: usize = 8 << 20;

#[derive(Default)]
pub(super) struct Parts {
    components: Vec<Tag>,
    sources: Vec<(TextAt, Range<usize>)>,
}

impl Parts {
    /// The text as it is right now, with numbers
    pub(super) fn take(&mut self, source: &TextAt) -> Result<Tag, Error> {
        let mut text = source.get()?;
        let begin = self.components.len();
        walk(&mut text, true, &mut |tag, _| {
            let number = Tag::Int(i32::try_from(self.components.len()).map_err(|_| ErrorKind::Limit("the items of a text"))?);
            let number = Tag::Compound([(NUMBER, number)].into_iter().collect());
            self.components.push(std::mem::replace(tag, number));
            Ok(())
        })?;
        self.sources.push((source.clone(), begin..self.components.len()));
        Ok(text)
    }

    fn of(&mut self, number: &Tag) -> Option<&mut Tag> {
        let number = number.as_compound()?.get(NUMBER)?.as_i32()?;
        self.components.get_mut(usize::try_from(number).ok()?)
    }

    /// `handleTag` for a text that was made of some of these. The numbers stay until the [Self::end].
    pub(super) fn show(&mut self, context: &mut Context<'_>, mut text: Tag) -> Result<Tag, Error> {
        rewriter::text::process(RULES, context, Some(&mut text))?;
        walk(&mut text, true, &mut |tag, is_seen| match self.of(tag) {
            Some(components) if is_seen => change(context, components),
            _ => Ok(()),
        })?;
        Ok(text)
    }

    /// Gives the texts their components, and what has changed to where it came from
    pub(super) fn end<'a>(mut self, texts: impl IntoIterator<Item = &'a mut Tag>) -> Result<(), Error> {
        let mut left = MAX_SIZE;
        for text in texts {
            walk(text, true, &mut |tag, _| {
                if let Some(components) = self.of(tag) {
                    left = left.checked_sub(size_of(components)).ok_or(ErrorKind::Limit("the items of a text"))?;
                    tag.clone_from(components);
                }
                Ok(())
            })?;
        }
        let mut components = self.components;
        for (source, range) in self.sources {
            let mut own = components.get_mut(range).unwrap_or_default().iter_mut();
            source.change(|text| {
                walk(text, true, &mut |tag, _| {
                    if let Some(components) = own.next() {
                        std::mem::swap(tag, components);
                    }
                    Ok(())
                })
            })?;
        }
        Ok(())
    }
}

/// The item that has them was changed without them
fn change(context: &mut Context<'_>, components: &mut Tag) -> Result<(), Error> {
    let mut item: Compound =
        [("id", Tag::String("minecraft:stone".into())), ("components", std::mem::replace(components, Tag::Byte(0)))].into_iter().collect();
    let result = rewriter::text::handle_show_item(RULES, context, &mut item);
    if let Some(changed) = item.get_mut("components") {
        *components = std::mem::replace(changed, Tag::Byte(0));
    }
    result
}

type Visit<'a> = &'a mut dyn FnMut(&mut Tag, bool) -> Result<(), Error>;

/// All components in the order in which `processTag` comes to them, and whether it does. A tag can't be nested deeper than it was read.
fn walk(tag: &mut Tag, is_seen: bool, visit: Visit<'_>) -> Result<(), Error> {
    match tag {
        Tag::List(list) => list.iter_mut().try_for_each(|it| walk(it, is_seen, visit)),
        Tag::Compound(text) => {
            for (name, is_seen) in [("with", is_seen), ("extra", is_seen)] {
                text.get_mut(name).map_or(Ok(()), |it| walk(it, is_seen, visit))?;
            }
            if let Some(event) = text.get_mut("hover_event").and_then(Tag::as_compound_mut) {
                for name in ["value", "name"] {
                    event.get_mut(name).map_or(Ok(()), |it| walk(it, is_seen, visit))?;
                }
                if let Some(components @ Tag::Compound(_)) = event.get_mut("components") {
                    visit(components, is_seen)?;
                }
            }
            // It leaves these out. The second one stands for something else in a list.
            ["separator", ""].into_iter().try_for_each(|name| text.get_mut(name).map_or(Ok(()), |it| walk(it, false, visit)))
        }
        _ => Ok(()),
    }
}
