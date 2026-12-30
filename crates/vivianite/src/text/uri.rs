//! Whether `java.net.URI` takes a text, which 1.21.5 and later ask for a link

use crate::nbt::Text;
use std::borrow::Cow;

/// Java looks at units: half of a surrogate pair is a letter like others that aren't in ASCII
fn letters(text: &Text) -> Cow<'_, str> {
    text.as_str().map_or_else(|| char::decode_utf16(text.units()).map(|it| it.unwrap_or('é')).collect(), Cow::Borrowed)
}

/// `new URI(text)` works
pub(super) fn is_valid(text: &Text) -> bool {
    parse(&letters(text)).is_some()
}

/// It works, and it is a link that a server can send
pub(super) fn is_web(text: &Text) -> bool {
    let text = letters(text);
    let scheme = parse(&text).flatten();
    scheme.is_some_and(|it| it.eq_ignore_ascii_case("http") || it.eq_ignore_ascii_case("https"))
}

/// The scheme, if there is one
pub(crate) fn parse(text: &str) -> Option<Option<&str>> {
    let before = text.find([':', '/', '?', '#']).filter(|at| text.as_bytes().get(*at) == Some(&b':'));
    let Some(end) = before else {
        return is_hierarchical(text).then_some(None);
    };
    let (scheme, rest) = (text.get(..end)?, text.get(end + 1..)?);
    let is_scheme = |it: u8| it.is_ascii_alphanumeric() || b"+-.".contains(&it);
    if !scheme.starts_with(|it: char| it.is_ascii_alphabetic()) || !scheme.bytes().all(is_scheme) {
        return None;
    }
    let is_valid = if rest.starts_with('/') {
        is_hierarchical(rest)
    } else {
        // Up to the fragment
        let (part, fragment) = rest.split_once('#').unwrap_or((rest, ""));
        !part.is_empty() && has_only(part, URIC) && has_only(fragment, URIC)
    };
    is_valid.then_some(Some(scheme))
}

const URIC: &str = ";/?:@&=+$,[]";
const PATH: &str = ":@&=+$,;/";
const REG_NAME: &str = "$,;:@&=+";
const USER_INFO: &str = ";:&=+$,";

/// Characters that are always allowed, these ones and escapes
fn has_only(text: &str, others: &str) -> bool {
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        rest = rest.get(first.len_utf8()..).unwrap_or_default();
        if first == '%' {
            let Some(digits) = rest.get(..2).filter(|it| it.bytes().all(|it| it.is_ascii_hexdigit())) else { return false };
            rest = rest.get(digits.len()..).unwrap_or_default();
            continue;
        }
        let is_plain = first.is_ascii_alphanumeric() || "-_.!~*'()".contains(first);
        let is_other = first > '\u{80}' && !first.is_control() && !is_space(first);
        if !is_plain && !others.contains(first) && !is_other {
            return false;
        }
    }
    true
}

/// `Character.isSpaceChar`
fn is_space(char: char) -> bool {
    matches!(char, ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}

fn is_hierarchical(text: &str) -> bool {
    let (before, fragment) = text.split_once('#').unwrap_or((text, ""));
    let (before, query) = before.split_once('?').unwrap_or((before, ""));
    let (is_right, path) = match before.strip_prefix("//") {
        Some(rest) => {
            let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            (if authority.is_empty() { text.len() > 2 } else { is_authority(authority) }, path)
        }
        None => (true, before),
    };
    is_right && has_only(path, PATH) && has_only(query, URIC) && has_only(fragment, URIC)
}

/// Any name, or `user@[address%scope]:port`
fn is_authority(text: &str) -> bool {
    if has_only(text, REG_NAME) {
        return true;
    }
    let (user, host) = text.split_once('@').unwrap_or(("", text));
    let Some((address, port)) = host.strip_prefix('[').and_then(|it| it.split_once(']')) else { return false };
    let (address, scope) = address.split_once('%').unwrap_or((address, "none"));
    let is_port = |it: &str| it.bytes().all(|it| it.is_ascii_digit()) && (it.is_empty() || it.parse::<i32>().is_ok());
    has_only(user, USER_INFO)
        && is_address(address)
        && !scope.is_empty()
        && scope.bytes().all(|it| it.is_ascii_alphanumeric() || b"_.".contains(&it))
        && (port.is_empty() || port.strip_prefix(':').is_some_and(is_port))
}

fn is_address(text: &str) -> bool {
    match text.split_once("::") {
        None => address_bytes(text, true) == Some(16),
        Some((before, after)) => {
            address_bytes(before, false).zip(address_bytes(after, true)).is_some_and(|(before, after)| before + after < 16)
        }
    }
}

/// How many bytes of an IPv6 address this is. At its end can be an IPv4 address.
fn address_bytes(text: &str, can_be_old: bool) -> Option<usize> {
    if text.is_empty() {
        return Some(0);
    }
    let count = text.split(':').count();
    text.split(':').enumerate().try_fold(0, |bytes, (index, group)| {
        let is_group = (1..=4).contains(&group.len()) && group.bytes().all(|it| it.is_ascii_hexdigit());
        let is_old = can_be_old && index + 1 == count && is_old_address(group);
        if is_group { Some(bytes + 2) } else { is_old.then_some(bytes + 4) }
    })
}

fn is_old_address(text: &str) -> bool {
    let is_byte = |it: &str| {
        let is_small = it.trim_start_matches('0').len() < 3 || it.parse::<u8>().is_ok();
        !it.is_empty() && it.bytes().all(|it| it.is_ascii_digit()) && is_small
    };
    text.split('.').count() == 4 && text.split('.').all(is_byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        for text in
            ["http://a", "HTTPS://a.b:80/c?d#e", "http:a", "http://[::1%lo]:1", "http://u@[1:2:3:4:5:6:1.2.3.4]/", "http:///a", "http:/"]
        {
            assert!(is_web(&text.into()), "{text}");
        }
        for text in ["ftp://a", "/a", ""] {
            assert!(is_valid(&text.into()) && !is_web(&text.into()), "{text}");
        }
        for text in [
            "http://",
            "http:",
            "http://a b",
            "http://%zz",
            "http://[::1",
            "http://[1::2::3]",
            "1a:b",
            ":a",
            "http://[1:2:3:4:5:6:1.2.3.256]",
        ] {
            assert!(!is_valid(&text.into()), "{text}");
        }
    }
}
