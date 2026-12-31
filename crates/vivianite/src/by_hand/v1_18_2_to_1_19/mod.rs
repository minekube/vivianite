//! Dimensions, which have a name since 1.19, where the server sends all they are

pub(crate) mod dimensions;

use crate::Error;
use crate::json::Json;

// Instead of: Protocol1_18_2To1_19.isJsonNotNull/1 #2f79b033
pub(crate) fn is_json_not_null(element: Option<&Json>) -> Result<bool, Error> {
    Ok(match element {
        None | Some(Json::Null) => false,
        Some(Json::Array(all)) => !all.is_empty(),
        Some(_) => true,
    })
}
