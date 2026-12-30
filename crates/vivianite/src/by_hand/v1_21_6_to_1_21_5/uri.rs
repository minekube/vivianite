//! Which addresses `java.net.URI` accepts, as a text with another one is an error

use crate::nbt::Text;

type Units<'a> = &'a [u16];

fn is(unit: u16, others: &str) -> bool {
    u8::try_from(unit).is_ok_and(|it| it.is_ascii_alphanumeric() || others.as_bytes().contains(&it))
}

/// `L_ESCAPED`: visible characters that aren't ASCII are allowed too
fn is_other(unit: u16) -> bool {
    let is_space = matches!(unit, 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000);
    unit > 0x9F && !is_space
}

/// `checkChars` with characters that can be escaped
fn all(mut units: Units<'_>, others: &str) -> bool {
    let is_hex = |it: &u16| u8::try_from(*it).is_ok_and(|it| it.is_ascii_hexdigit());
    while let Some((first, rest)) = units.split_first() {
        units = match rest {
            [a, b, rest @ ..] if *first == u16::from(b'%') && is_hex(a) && is_hex(b) => rest,
            _ if is(*first, others) || is_other(*first) => rest,
            _ => return false,
        };
    }
    true
}

/// Everything before the first of these, and the rest that begins with it
fn until<'a>(units: Units<'a>, ends: &[u8]) -> (Units<'a>, Units<'a>) {
    let end = units.iter().position(|it| ends.iter().any(|end| u16::from(*end) == *it)).unwrap_or(units.len());
    units.split_at_checked(end).unwrap_or((units, &[]))
}

fn after<'a>(units: Units<'a>, first: &str) -> Option<Units<'a>> {
    first.bytes().try_fold(units, |units, it| units.split_first().filter(|(unit, _)| **unit == u16::from(it)).map(|it| it.1))
}

/// `[::1]:80`, the only authority that has more than names have
fn is_server(units: Units<'_>) -> bool {
    let (user, rest) = until(units, b"@");
    let host = match after(rest, "@") {
        Some(_) if !all(user, "_-!.~'()*;:&=+$,") => return false,
        Some(host) => host,
        None => units,
    };
    let Some(host) = after(host, "[") else { return false };
    let (address, rest) = until(host, b"]");
    let (address, scope) = until(address, b"%");
    let is_scope = after(scope, "%").is_none_or(|it| !it.is_empty() && it.iter().all(|it| is(*it, "_.")));
    let is_address = String::from_utf16(address).is_ok_and(|it| it.parse::<std::net::Ipv6Addr>().is_ok());
    let Some(port) = after(rest, "]") else { return false };
    let is_port = match after(port, ":") {
        Some([]) => true,
        Some(port) => {
            let is_digits = port.iter().all(|it| u8::try_from(*it).is_ok_and(|it| it.is_ascii_digit()));
            is_digits && String::from_utf16(port).is_ok_and(|it| it.parse::<i32>().is_ok())
        }
        None => port.is_empty(),
    };
    is_scope && is_address && is_port
}

const RESERVED: &str = ";/?:@&=+$,[]_-!.~'()*";
const PATH: &str = ":@&=+$,;/_-!.~'()*";
const NAME: &str = "$,;:@&=+_-!.~'()*";

fn is_hierarchical(mut units: Units<'_>) -> bool {
    if let Some(rest) = after(units, "//") {
        let (authority, rest) = until(rest, b"/?#");
        let is_known = if authority.is_empty() { !rest.is_empty() } else { all(authority, NAME) || is_server(authority) };
        if !is_known {
            return false;
        }
        units = rest;
    }
    let (path, rest) = until(units, b"?#");
    let (query, rest) = until(rest, b"#");
    all(path, PATH) && all(after(query, "?").unwrap_or_default(), RESERVED) && all(after(rest, "#").unwrap_or_default(), RESERVED)
}

/// `UNTRUSTED_URI`: `http:` or `https:` with something valid behind it
pub(super) fn is_web(text: &Text) -> bool {
    let units: Vec<u16> = text.units().collect();
    let (scheme, rest) = until(&units, b":");
    let is_known = String::from_utf16(scheme).is_ok_and(|it| it.eq_ignore_ascii_case("http") || it.eq_ignore_ascii_case("https"));
    let Some(rest) = after(rest, ":").filter(|_| is_known) else { return false };
    if after(rest, "/").is_some() {
        return is_hierarchical(rest);
    }
    let (opaque, fragment) = until(rest, b"#");
    !opaque.is_empty() && all(opaque, RESERVED) && all(after(fragment, "#").unwrap_or_default(), RESERVED)
}

#[cfg(test)]
mod tests {
    /// What Java 27 says about each
    #[test]
    fn addresses() {
        let good = [
            "https://minekube.com/a?b=c#d",
            "HTTP://a",
            "http:a",
            "http:///a",
            "http://a:b@c:80/ä",
            "http://[::1]:80/",
            "http://[fe80::1%en0]",
            "http:/",
            "http://a_b:x",
            "http://%41/%20",
            "http://a:",
            "http:?a",
        ];
        let bad = [
            "",
            "a",
            "http",
            "http:",
            "http://",
            "ftp://a",
            "https://a b",
            "http://a/%2",
            "http://[::1",
            "http://[::1]a",
            "http://a/#b#c",
            "http://a/\u{a0}",
            "http://[::1]:99999999999",
            "http://a\\b",
            "http://a%zz",
            " http://a",
            "http://a/[",
            "http://a/\u{80}",
        ];
        for it in good {
            assert!(super::is_web(&it.into()), "{it}");
        }
        for it in bad {
            assert!(!super::is_web(&it.into()), "{it}");
        }
    }
}
