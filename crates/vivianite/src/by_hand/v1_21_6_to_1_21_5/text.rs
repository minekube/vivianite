//! What `ChatUtil` of ViaBackwards does with texts of 1.21.6
// Partly from: ViaBackwards/common/src/main/java/com/viaversion/viabackwards/utils/ChatUtil.java

use crate::Error;
use crate::nbt::{Tag, Text};
use crate::text::SerializerVersion::V1_21_6;
use crate::text::{Argument, Color, Content};

/// `split` at each new line. There is always at least one part.
pub(super) fn split(tag: &Tag) -> Result<Vec<Tag>, Error> {
    V1_21_6.read_tag(tag)?.split("\n")?.iter().map(|it| V1_21_6.to_tag(it)).collect()
}

/// White and upright, unless the text has a colour itself. Names and descriptions of items look different otherwise.
pub(super) fn fix_style(tag: &Tag) -> Result<Tag, Error> {
    let mut text = V1_21_6.read_tag(tag)?;
    text.style.color.get_or_insert(Color::WHITE);
    text.style.italic = Some(false);
    V1_21_6.to_tag(&text)
}

fn translation(key: Text, arguments: Vec<Argument>) -> Result<Tag, Error> {
    V1_21_6.to_tag(&Content::translation(key, arguments).into())
}

/// `translate(String, Tag...)`
pub(super) fn translate_with(key: impl Into<Text>, with: &[&Tag]) -> Result<Tag, Error> {
    let arguments = with.iter().map(|it| V1_21_6.read_tag(it).map(Argument::Component)).collect::<Result<_, _>>()?;
    translation(key.into(), arguments)
}

/// `translate(String, Object...)` with a number
pub(super) fn translate_number(key: &str, number: i32) -> Result<Tag, Error> {
    translation(key.into(), vec![Argument::Number(Tag::Int(number))])
}

/// `translate(String)`
pub(super) fn translate(key: impl Into<Text>) -> Tag {
    let entries = [("translate", Tag::String(key.into())), ("color", Tag::String("white".into())), ("italic", Tag::Byte(0))];
    Tag::Compound(entries.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;
    use crate::nbt::{Compound, List};

    fn text(text: &str) -> Tag {
        Tag::String(text.into())
    }

    #[test]
    fn lines_keep_the_style_of_what_they_were_in() {
        let inner = Tag::Compound([("text", text("b\n\nc")), ("bold", Tag::Byte(1))].into_iter().collect());
        let extra = Tag::List(List::from_tags(vec![inner]));
        let whole = Tag::Compound([("text", text("a")), ("color", text("RED")), ("extra", extra)].into_iter().collect());
        let lines = split(&whole).unwrap();
        assert_eq!(lines.len(), 3);
        let first = lines[0].as_compound().unwrap();
        assert_eq!(first.get("extra").unwrap().as_list().unwrap().tags().len(), 2);
        assert_eq!(lines[1], text(""));
        let last = Tag::Compound([("text", text("c")), ("color", text("red")), ("bold", Tag::Byte(1))].into_iter().collect());
        assert_eq!(lines[2], last);
    }

    #[test]
    fn many_lines_with_the_same_event_have_a_limit() {
        let value = [("action", text("show_text")), ("value", text(&"a".repeat(1 << 16)))].into_iter().collect();
        let lines = |count| {
            let all = [("text", text(&"a\n".repeat(count))), ("hover_event", Tag::Compound(Compound::clone(&value)))];
            split(&Tag::Compound(all.into_iter().collect()))
        };
        assert_eq!(lines(20).unwrap().len(), 21);
        assert!(matches!(lines(200).unwrap_err().kind(), ErrorKind::Limit(_)));
    }

    #[test]
    fn a_nested_text_takes_neither_the_stack_nor_forever() {
        // Both `selector` and `nbt` look at the separator, and what is in the middle is wrong
        let mut tag = Tag::Byte(1);
        for _ in 0..90 {
            tag = Tag::Compound([("selector", text("")), ("nbt", text("")), ("separator", tag)].into_iter().collect());
        }
        assert!(matches!(fix_style(&tag).unwrap_err().kind(), ErrorKind::Limit(_)));
        let nested = |depth| {
            (0..depth).fold(text("a"), |tag, _| {
                Tag::Compound([("text", text("b")), ("extra", Tag::List(List::from_tags(vec![tag])))].into_iter().collect())
            })
        };
        assert_eq!(split(&nested(90)).unwrap().len(), 1);
        assert!(matches!(split(&nested(500)).unwrap_err().kind(), ErrorKind::Limit(_)));
    }
}
