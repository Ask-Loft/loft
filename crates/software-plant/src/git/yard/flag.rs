//! A boolean of git's configuration as the git simulator reads it for Yard Client, as git reads
//! one: its words for true and false in any case, the empty value, or a number as git reads an
//! integer, true where it is other than 0.

use super::Reply;

/// What `config --type=bool --get <name>` prints of `value`: `true` for `true`, `yes`, `on` in
/// any case and a number other than 0, `false` for `false`, `no`, `off`, 0 and the empty value,
/// and git's error for any other.
pub(super) fn flag(name: &str, value: &str) -> Reply {
    let word = value.to_ascii_lowercase();
    let read = match word.as_str() {
        "true" | "yes" | "on" => Some(true),
        "" | "false" | "no" | "off" => Some(false),
        _ => integer(value).map(|number| number != 0),
    };
    match read {
        Some(read) => Reply::ok(format!("{read}\n")),
        None => Reply::fail(
            128,
            format!("fatal: bad boolean config value '{value}' for '{name}'\n"),
        ),
    }
}

/// The integer git reads in `value`, as its `git_parse_int` reads one: after any white space, an
/// optional sign and digits in decimal, in octal after a `0` or in hexadecimal after `0x`, then
/// nothing or a unit `k`, `m` or `g` in any case, which multiplies it by 1024 once, twice or three
/// times; none where it reads no digit, the unit is another, or the integer leaves the range of
/// git's `int`.
fn integer(value: &str) -> Option<i64> {
    let rest = value.trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']);
    let (negative, rest) = match rest.as_bytes().first() {
        Some(b'-') => (true, &rest[1..]),
        Some(b'+') => (false, &rest[1..]),
        _ => (false, rest),
    };
    let (radix, digits) = radix(rest);
    let end = digits
        .find(|digit: char| !digit.is_digit(radix))
        .unwrap_or(digits.len());
    let (number, unit) = digits.split_at(end);
    if number.is_empty() {
        return None;
    }
    let magnitude = i64::from_str_radix(number, radix).ok()?;
    let factor = match unit.to_ascii_lowercase().as_str() {
        "" => 1,
        "k" => 1 << 10,
        "m" => 1 << 20,
        "g" => 1 << 30,
        _ => return None,
    };
    let max = i64::from(i32::MAX);
    (magnitude <= max / factor).then(|| magnitude * factor * if negative { -1 } else { 1 })
}

/// The base of the digits that open `rest`, as C's `strtoimax` reads them in base 0, and those
/// digits on: hexadecimal after a `0x` that a hexadecimal digit follows, octal after any other
/// `0`, else decimal.
fn radix(rest: &str) -> (u32, &str) {
    let lower = rest.get(..2).map(str::to_ascii_lowercase);
    let after = rest.get(2..).unwrap_or_default();
    if lower.as_deref() == Some("0x") && after.starts_with(|digit: char| digit.is_ascii_hexdigit())
    {
        (16, after)
    } else if rest.starts_with('0') {
        (8, rest)
    } else {
        (10, rest)
    }
}
