use crate::Error;
use crate::generated::v1_19_4_to_1_19_3::RULES;
use crate::json::{Json, Object};
use crate::rewriter::text;

/// The names that ViaBackwards gives to new things have the text for clients without its resources beside them
// Instead of: ComponentRewriter1_19_4.handleTranslate/2 #70315976
pub(crate) fn handle_translate(root: &mut Object, translate: &str) -> Result<(), Error> {
    text::handle_translate_json(RULES, root, translate)?;
    if (translate.starts_with("vb.item.") || translate.starts_with("vb.entity."))
        && let Some(fallback) = root.take("fallback")
    {
        root.put("translate", fallback);
    }
    Ok(())
}

/// Whether any text in it has more than one line. JSON can't be nested deeper than it was read.
pub(super) fn contains_new_line(json: &Json) -> bool {
    match json {
        Json::Text(text) => text.as_bytes().contains(&b'\n'),
        Json::Array(all) => all.iter().any(contains_new_line),
        Json::Object(object) => object.iter().any(|(_, it)| contains_new_line(it)),
        Json::Null | Json::Bool(_) | Json::Number(_) => false,
    }
}
