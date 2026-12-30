//! What steps do with texts
// Ported from MCStructs: text.utils.TextUtils (split), text.TextComponent (copy, mergeSiblingParentStyle), text.Style (mergeParent)

use super::component::*;
use super::{Fault, Part};
use crate::Error;
use crate::nbt::Text;

/// All parts of a split text together take this many bytes. Each of them has the events of what it was in.
const MAX_SIZE: usize = 8 << 20;

impl Style {
    /// `setParent` and `mergeParent`
    pub(crate) fn inherit(&mut self, parent: &Self) {
        fn or<T: Clone>(own: &mut Option<T>, parent: &Option<T>) {
            if own.is_none() {
                own.clone_from(parent);
            }
        }
        or(&mut self.color, &parent.color);
        or(&mut self.shadow_color, &parent.shadow_color);
        or(&mut self.obfuscated, &parent.obfuscated);
        or(&mut self.bold, &parent.bold);
        or(&mut self.strikethrough, &parent.strikethrough);
        or(&mut self.underlined, &parent.underlined);
        or(&mut self.italic, &parent.italic);
        or(&mut self.click, &parent.click);
        or(&mut self.hover, &parent.hover);
        or(&mut self.insertion, &parent.insertion);
        or(&mut self.font, &parent.font);
    }

    fn take_size(&self, left: &mut usize) -> Part<()> {
        let texts = [self.click.as_ref().map(|it| &it.value), self.insertion.as_deref()];
        take(left, texts.into_iter().flatten().map(|it| it.as_bytes().len()).sum())?;
        take(left, self.font.as_ref().map_or(0, |it| it.as_str().len()))?;
        match self.hover.as_deref() {
            None => Ok(()),
            Some(Hover::Text(it)) => it.as_ref().map_or(Ok(()), |it| it.take_size(left)),
            Some(Hover::LegacyEntity(it)) => it.take_size(left),
            Some(Hover::Achievement(it) | Hover::LegacyItem(it)) => take(left, it.as_bytes().len()),
            Some(Hover::Item(it)) => {
                let tags = it.tag.iter().flat_map(|it| it.iter());
                take(left, it.id.as_str().len() + tags.map(|(name, tag)| name.as_bytes().len() + tag.size()).sum::<usize>())
            }
            Some(Hover::Entity(it)) => {
                take(left, it.kind.as_str().len())?;
                it.name.as_ref().map_or(Ok(()), |it| it.take_size(left))
            }
        }
    }
}

fn take(left: &mut usize, size: usize) -> Part<()> {
    *left = left.checked_sub(size).ok_or(Fault::Limit)?;
    Ok(())
}

impl Component {
    /// About how much memory it takes, and stops when nothing is left
    fn take_size(&self, left: &mut usize) -> Part<()> {
        take(left, 64)?;
        self.style.take_size(left)?;
        match &self.content {
            Content::Text(it) | Content::Keybind(it) => take(left, it.as_bytes().len())?,
            Content::Translation(it) => {
                take(left, it.key.as_bytes().len() + it.fallback.as_ref().map_or(0, |it| it.as_bytes().len()))?;
                for argument in &it.arguments {
                    match argument {
                        Argument::Component(it) => it.take_size(left)?,
                        Argument::Text(it) => take(left, 32 + it.as_bytes().len())?,
                        _ => take(left, 32)?,
                    }
                }
            }
            Content::Score(it) => take(left, it.name.as_bytes().len() + it.objective.as_bytes().len())?,
            Content::Selector(it) => {
                take(left, it.selector.as_bytes().len())?;
                it.separator.as_ref().map_or(Ok(()), |it| it.take_size(left))?;
            }
            Content::Nbt(it) => {
                take(left, it.path.as_bytes().len())?;
                it.separator.as_ref().map_or(Ok(()), |it| it.take_size(left))?;
            }
        }
        self.siblings.iter().try_for_each(|it| it.take_size(left))
    }

    /// `copy`, which loses the text that stands for an unknown translation
    pub(crate) fn copy(mut self) -> Self {
        self.content = self.content.copy();
        self.siblings = self.siblings.into_iter().map(Self::copy).collect();
        self
    }

    /// Its parts one after the other, each with its whole style
    fn flatten(self, parts: &mut Vec<Component>) {
        let Self { content, mut siblings, style } = self;
        siblings.iter_mut().for_each(|it| it.style.inherit(&style));
        parts.push(Self { content: content.copy(), siblings: Vec::new(), style });
        siblings.into_iter().for_each(|it| it.flatten(parts));
    }

    /// `TextUtils.split` without the resolving of translations. There is at least one part.
    pub fn split(self, at: &str) -> Result<Vec<Self>, Error> {
        /// `addCurrent`: a line of all its parts, without the empty ones
        fn end(line: &mut Vec<Component>, lines: &mut Vec<Component>, left: &mut usize) -> Part<()> {
            line.iter().try_for_each(|it| it.take_size(left))?;
            let was_empty = line.is_empty();
            line.retain(|it| !matches!(&it.content, Content::Text(text) if text.is_empty()));
            if line.len() == 1 {
                lines.append(line);
            } else if !was_empty {
                lines.push(Component { siblings: std::mem::take(line), ..Component::default() });
            }
            Ok(())
        }

        let mut parts = Vec::new();
        self.flatten(&mut parts);
        let (mut lines, mut line, mut left) = (Vec::new(), Vec::new(), MAX_SIZE);
        for part in parts {
            let Content::Text(text) = &part.content else {
                line.push(part);
                continue;
            };
            let mut rest = text.as_bytes();
            while let Some(found) = rest.windows(at.len().max(1)).position(|it| it == at.as_bytes()) {
                let text = Text::from_bytes(rest.get(..found).unwrap_or_default().into());
                line.push(Component { content: Content::Text(text), siblings: Vec::new(), style: part.style.clone() });
                rest = rest.get(found + at.len()..).unwrap_or_default();
                end(&mut line, &mut lines, &mut left)?;
            }
            let content = if rest.len() == text.as_bytes().len() { part.content } else { Content::Text(Text::from_bytes(rest.into())) };
            line.push(Component { content, siblings: Vec::new(), style: part.style });
        }
        end(&mut line, &mut lines, &mut left)?;
        Ok(lines)
    }
}

impl Content {
    /// `shallowCopy`
    fn copy(self) -> Self {
        match self {
            Self::Translation(mut it) => {
                it.fallback = None;
                for argument in &mut it.arguments {
                    if let Argument::Component(text) = argument {
                        *text = std::mem::take(text).copy();
                    }
                }
                Self::Translation(it)
            }
            Self::Selector(mut it) => {
                it.separator = it.separator.map(Component::copy);
                Self::Selector(it)
            }
            other => other,
        }
    }

    /// `new TranslationComponent(String, Object...)`
    pub(crate) fn translation(key: Text, arguments: Vec<Argument>) -> Self {
        Self::Translation(Box::new(Translation { key, arguments, fallback: None }))
    }
}
