use crate::generated::v1_20_5_to_1_20_3::cookie_storage::CookieStorage;
use crate::types::*;
use crate::{Context, Error, ErrorKind, Wrapper};

/// What Java takes for one
const MAX_COOKIE: usize = 5120;
/// For all of a connection. Java has no limit, and a server could fill the memory with them.
const MAX_COOKIES: usize = 1 << 20;

/// Clients before 1.20.5 can't keep them
// Instead of: Protocol1_20_5To1_20_3.handleStoreCookie/1 #9fdf4439
pub(crate) fn store_cookie(wrapper: &mut Wrapper<'_>, context: &mut Context<'_>) -> Result<(), Error> {
    wrapper.cancel();
    let name = wrapper.read(STRING)?;
    let data = wrapper.read(BYTE_ARRAY_PRIMITIVE)?;
    if data.len() > MAX_COOKIE {
        return Err(ErrorKind::Limit("a cookie").into());
    }
    let cookies = &mut context.storage::<CookieStorage>()?.cookies;
    let known: usize = cookies.entries()?.filter(|(it, _)| **it != name).map(|(name, data)| name.len() + data.len()).sum();
    if known + name.len() + data.len() > MAX_COOKIES {
        return Err(ErrorKind::Limit("all cookies").into());
    }
    cookies.put(name, data)?;
    Ok(())
}
