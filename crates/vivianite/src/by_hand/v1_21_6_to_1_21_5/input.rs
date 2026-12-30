//! What a player can enter in a dialog
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/input/Input.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/input/BooleanInput.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/input/NumberRangeInput.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/input/SingleOptionInput.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/input/TextInput.java
// Ported from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/protocol/v1_21_6to1_21_5/data/Template.java

use super::dialog::{INVALID, Part, type_of};
use super::storage::TextAt;
use crate::java::{self, NULL, Tags};
use crate::nbt::{Tag, Text};
use crate::{Error, ErrorKind};

#[derive(Debug)]
pub(super) struct Input {
    /// Java only fails for one without a name when somebody asks for it
    key: Option<Text>,
    pub(super) label: Option<TextAt>,
    pub(super) value: Value,
}

#[derive(Debug)]
pub(super) enum Value {
    Boolean { on_true: Text, on_false: Text, value: bool },
    Number { label_format: Text, start: f32, end: f32, step: f32, value: f32 },
    Option { options: Vec<Choice>, value: usize },
    Text { max_length: usize, value: Text },
}

#[derive(Debug)]
pub(super) struct Choice {
    pub(super) id: Option<Text>,
    pub(super) display: Option<TextAt>,
}

impl Input {
    /// `fillInputWidget`
    pub(super) fn new(part: Part<'_>) -> Result<Self, Error> {
        let tag = part.tag;
        let text = |name, otherwise: &str| tag.text_tag(name).cloned().unwrap_or_else(|| otherwise.into());
        let shows_label = || tag.boolean_or("label_visible", true);
        let mut label = part.text("label");
        let value = match &*type_of(tag)? {
            "boolean" => {
                Value::Boolean { on_true: text("on_true", "true"), on_false: text("on_false", "false"), value: tag.boolean("initial") }
            }
            "number_range" => {
                let (start, end) = (tag.float("start"), tag.float("end"));
                let step = tag.float_tag("step");
                if step.is_some_and(|it| it < 0.0) {
                    return Err(INVALID.into());
                }
                Value::Number {
                    label_format: text("label_format", "options.generic_value"),
                    start,
                    end,
                    step: step.unwrap_or(-1.0),
                    value: tag.float_or("initial", (start + end) / 2.0),
                }
            }
            "single_option" => {
                let choice = |part: Part<'_>| {
                    let choice = Choice { id: part.tag.text_tag("id").cloned(), display: part.text("display") };
                    Ok((choice, part.tag.boolean("initial")))
                };
                let options = part.each("options", choice)?.filter(|it| !it.is_empty()).ok_or(INVALID)?;
                let mut value = 0;
                for (index, _) in options.iter().enumerate().filter(|it| it.1.1) {
                    // The first one could be a second time, as Java can't tell it from none
                    if value != 0 {
                        return Err(INVALID.into());
                    }
                    value = index;
                }
                label = label.filter(|_| shows_label());
                Value::Option { options: options.into_iter().map(|it| it.0).collect(), value }
            }
            "text" => {
                label = label.filter(|_| shows_label());
                let max_length = usize::try_from(tag.int_or("max_length", 32)).ok().filter(|it| *it > 0).ok_or(INVALID)?;
                part.each("multiline", |it| match it.tag.int_tag("max_lines") {
                    Some(..1) => Err(INVALID.into()),
                    _ => Ok(()),
                })?;
                Value::Text { max_length, value: text("initial", "") }
            }
            _ => return Err(INVALID.into()),
        };
        Ok(Self { key: tag.text_tag("key").cloned(), label, value })
    }

    /// `asCommandSubstitution`
    fn substitution(&self) -> Text {
        match &self.value {
            Value::Boolean { on_true, on_false, value } => if *value { on_true } else { on_false }.clone(),
            Value::Number { value, .. } => number(*value).into(),
            // As a `StringBuilder` writes what isn't there
            Value::Option { options, value } => options.get(*value).and_then(|it| it.id.clone()).unwrap_or_else(|| "null".into()),
            Value::Text { value, .. } => value.clone(),
        }
    }

    /// `asTag`, and the name that it goes under
    pub(super) fn entry(&self) -> Result<(Text, Tag), Error> {
        let tag = match &self.value {
            Value::Boolean { value, .. } => Tag::Byte((*value).into()),
            Value::Number { value, .. } => Tag::Float(*value),
            Value::Option { options, value } => Tag::String(options.get(*value).and_then(|it| it.id.clone()).ok_or(NULL)?),
            Value::Text { value, .. } => Tag::String(value.clone()),
        };
        Ok((self.key.clone().ok_or(NULL)?, tag))
    }

    /// A click on it: to the next value with the left button, and to the one before with the right one
    pub(super) fn click(&mut self, button: i8) {
        match &mut self.value {
            Value::Boolean { value, .. } => *value = !*value,
            Value::Number { start, end, step, value, .. } => {
                let new = match button {
                    0 => *value + *step,
                    1 => *value - *step,
                    _ => *value,
                };
                *value = if new < *start { *start } else { java::min(new, *end) };
            }
            Value::Option { options, value } => {
                let last = options.len().saturating_sub(1);
                *value = match button {
                    0 if *value >= last => 0,
                    0 => *value + 1,
                    1 => value.checked_sub(1).unwrap_or(last),
                    _ => *value,
                }
            }
            Value::Text { .. } => {}
        }
    }

    /// `setClampedValue` of a text
    pub(super) fn enter(&mut self, new: &str) {
        if let Value::Text { max_length, value } = &mut self.value {
            *value = Text::from_utf16(new.encode_utf16().take(*max_length));
        }
    }
}

/// `valueAsString`
pub(super) fn number(value: f32) -> String {
    let whole = value as i32;
    if whole as f32 == value { whole.to_string() } else { fraction(value) }
}

/// `Float.toString`
pub(super) fn fraction(value: f32) -> String {
    let size = value.abs();
    if value.is_nan() {
        return "NaN".into();
    }
    if size.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if size == 0.0 || (1e-3..1e7).contains(&size) {
        return format!("{value:?}");
    }
    // Two digits at least, and then the nearest ones to the number
    let two = format!("{value:.1e}");
    let text = if two.parse() == Ok(value) { two } else { format!("{value:e}") };
    text.replace('e', "E")
}

/// A command with places for what was entered, `/give $(player) stone`
#[derive(Debug)]
pub(super) struct Template {
    /// What stands in front of each variable
    parts: Vec<(Vec<u16>, Text)>,
    rest: Vec<u16>,
}

const MAX_LENGTH: usize = 2_000_000;

impl Template {
    pub(super) fn new(text: &Text) -> Result<Self, Error> {
        let units: Vec<u16> = text.units().collect();
        let (mut parts, mut before, mut rest) = (Vec::new(), Vec::new(), units.as_slice());
        while let Some((first, behind)) = rest.split_first() {
            if let Some(open) = behind.strip_prefix(&[u16::from(b'(')]).filter(|_| *first == u16::from(b'$')) {
                let end = open.iter().position(|it| *it == u16::from(b')')).ok_or(INVALID)?;
                let (name, behind) = open.split_at_checked(end).ok_or(INVALID)?;
                if !name.iter().all(|it| is_name(*it)) {
                    return Err(INVALID.into());
                }
                parts.push((std::mem::take(&mut before), Text::from_utf16(name.iter().copied())));
                rest = behind.get(1..).unwrap_or_default();
            } else {
                before.push(*first);
                rest = behind;
            }
        }
        if parts.is_empty() { Err(INVALID.into()) } else { Ok(Self { parts, rest: before }) }
    }

    /// `instantiate`. The last one of two inputs with the same name counts.
    pub(super) fn fill<'a>(&self, inputs: impl DoubleEndedIterator<Item = &'a Input> + Clone) -> Result<Text, Error> {
        let mut command = Vec::new();
        for (before, name) in &self.parts {
            command.extend(before);
            if let Some(input) = inputs.clone().rev().find(|it| it.key.as_ref() == Some(name)) {
                command.extend(input.substitution().units());
            }
            if command.len() > MAX_LENGTH {
                return Err(ErrorKind::Limit("a command").into());
            }
        }
        command.extend(&self.rest);
        if command.len() > MAX_LENGTH { Err(ErrorKind::Limit("a command").into()) } else { Ok(Text::from_utf16(command)) }
    }
}

/// `Character.isLetterOrDigit` or `_`. Halves of a pair are none.
/// Rust also counts a few signs that are parts of letters, but no server takes a template with those.
fn is_name(unit: u16) -> bool {
    char::from_u32(unit.into()).is_some_and(|it| it == '_' || it.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_java_writes_them() {
        let all = [1.5, 0.001, 1e7, 1.0e-4, -2.5e-5, 1.4e-45, 2.8e-45, 3.4028235e38, 9999999.0, 0.1, f32::MIN_POSITIVE, 123456790.0, -0.0];
        let texts = [
            "1.5",
            "0.001",
            "1.0E7",
            "1.0E-4",
            "-2.5E-5",
            "1.4E-45",
            "2.8E-45",
            "3.4028235E38",
            "9999999.0",
            "0.1",
            "1.1754944E-38",
            "1.2345679E8",
            "-0.0",
        ];
        assert_eq!(all.map(fraction), texts);
        assert_eq!([2.0, -3.0, 2.5, f32::NAN, 3e9].map(number), ["2", "-3", "2.5", "NaN", "3.0E9"]);
    }

    #[test]
    fn templates() {
        let fill = |text: &str| Template::new(&text.into())?.fill([].iter()).map(|it| it.to_utf8().into_owned());
        assert_eq!(fill("a $b $(c)$$(d_1) $").unwrap(), "a $b $ $");
        for bad in ["", "a", "$(a", "$(a b)", "$ (a)"] {
            assert!(fill(bad).is_err(), "{bad}");
        }
    }
}
