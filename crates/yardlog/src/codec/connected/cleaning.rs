//! The cleaning of a text before it leaves the machine: the name of an account in a home
//! directory's path becomes `user`, and everything else stays as it is. It reads the text alone,
//! so the same text gives the same result on every machine. Yard Server holds a version once by its
//! key and takes other contents under that key for a conflict, so the rule stays as the first
//! release that carries it has it.

use std::borrow::Cow;
use std::ops::Range;

use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// What takes the place of an account's name.
const USER: &str = "user";

/// The starts of a home directory's path from the root of the file system, up to the account's
/// name.
const HOMES: [&str; 3] = ["/Users/", "/home/", "/var/home/"];

/// `text` with the name of the account in each home directory's path that starts in it replaced by
/// `user`. A text it changes nothing in is borrowed. Cleaning a cleaned text changes nothing.
#[must_use]
pub fn clean(text: &str) -> Cow<'_, str> {
    if !may_name_a_home(text) {
        return Cow::Borrowed(text);
    }
    let names = Reader::new(text).names();
    if names.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut cleaned = String::with_capacity(text.len());
    let mut kept = 0;
    for name in names {
        cleaned.push_str(&text[kept..name.start]);
        cleaned.push_str(USER);
        kept = name.end;
    }
    cleaned.push_str(&text[kept..]);
    Cow::Owned(cleaned)
}

/// Whether `text` holds `users` or `home` in any case, or a `%`, which may write a letter of them:
/// no other text names a home directory.
fn may_name_a_home(text: &str) -> bool {
    let holds = |word: &[u8]| {
        let mut windows = text.as_bytes().windows(word.len());
        windows.any(|part| part.eq_ignore_ascii_case(word))
    };
    holds(b"users") || holds(b"home") || holds(b"%")
}

/// One character as a path reads it, with its place in the text: a percent-encoded ASCII byte is
/// the character it stands for, an encoded byte of any other character is a letter, and two
/// backslashes in a row, encoded or not, are one.
struct Unit {
    read: char,
    place: Range<usize>,
}

fn units(text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    // Whether the last unit is a backslash that a second one would join.
    let mut single = false;
    let mut at = 0;
    while let Some(written) = text[at..].chars().next() {
        let (read, length) =
            encoded(&text.as_bytes()[at..]).unwrap_or((written, written.len_utf8()));
        let place = at..at + length;
        at = place.end;
        match units.last_mut() {
            Some(last) if single && read == '\\' => {
                last.place.end = place.end;
                single = false;
            }
            _ => {
                units.push(Unit { read, place });
                single = read == '\\';
            }
        }
    }
    units
}

/// What the percent-encoded byte that `bytes` start with reads as, and its length.
fn encoded(bytes: &[u8]) -> Option<(char, usize)> {
    let [b'%', high, low, ..] = *bytes else {
        return None;
    };
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let byte = u8::try_from(digit(high)? * 16 + digit(low)?).ok()?;
    let read = if byte.is_ascii() {
        char::from(byte)
    } else {
        'é'
    };
    Some((read, 3))
}

/// Where an account's name starts, and whether it may hold spaces, as on a Windows drive.
struct Start {
    name: usize,
    spaces: bool,
}

/// What an address's scheme says of its path.
enum Address {
    /// `http` or `https`: the path is a site's, not the machine's.
    Web,
    /// Another scheme, such as `file` or `vscode`: the path is one of a machine.
    Machine,
}

/// One reading of a text from left to right.
struct Reader {
    units: Vec<Unit>,
    /// Where the last account's name found ends. What precedes that place in the cleaned text is
    /// `user`, and the reading goes by it, so that a second cleaning finds nothing more.
    replaced: Option<usize>,
    /// Where the path of the last address of another scheme than `http` and `https` starts.
    address_path: Option<usize>,
}

impl Reader {
    fn new(text: &str) -> Self {
        let mut reader = Self {
            units: units(text),
            replaced: None,
            address_path: None,
        };
        reader.read_escapes();
        reader
    }

    /// Reads a `\n`, `\r` or `\t` written out as the line break it stands for, both of its
    /// characters, where a path or an address starts right after it. Anywhere else it is a
    /// separator and a letter, as in `C:\Users\nina`.
    fn read_escapes(&mut self) {
        for after in 2..self.units.len() {
            let written = (self.units[after - 2].read, self.units[after - 1].read);
            if matches!(written, ('\\', 'n' | 'r' | 't')) && self.path_or_address_starts(after) {
                self.units[after - 2].read = '\n';
                self.units[after - 1].read = '\n';
            }
        }
    }

    /// Whether what stands at `at` starts a home directory's path from the root, a path on a drive
    /// or an address, whatever stands before it.
    fn path_or_address_starts(&self, at: usize) -> bool {
        let scheme = || {
            self.at(at).filter(char::is_ascii_alphabetic)?;
            self.after_exactly(self.end_of(at, in_scheme), "://")
        };
        self.home_from_the_root(at).is_some()
            || self.after_drive(at).is_some()
            || scheme().is_some()
    }

    /// The places in the text of the accounts' names, in order.
    fn names(mut self) -> Vec<Range<usize>> {
        let mut names = Vec::new();
        let mut at = 0;
        while at < self.units.len() {
            match self.address(at) {
                Some(Address::Web) => {
                    at = self.end_of(at + 3, in_web_address);
                    continue;
                }
                Some(Address::Machine) => {
                    self.address_path = Some(self.end_of(at + 3, in_host));
                }
                None => {}
            }
            if let Some(name) = self.name_from(at) {
                names.push(self.units[name.start].place.start..self.units[name.end - 1].place.end);
                self.replaced = Some(name.end);
                at = name.end;
            } else {
                at += 1;
            }
        }
        names
    }

    fn at(&self, at: usize) -> Option<char> {
        self.units.get(at).map(|unit| unit.read)
    }

    fn before(&self, at: usize) -> Option<char> {
        at.checked_sub(1).and_then(|before| self.at(before))
    }

    /// The character before `at`, or the one that a row of marks there stands on: an emoji often
    /// ends in a mark, which is no letter for that.
    fn stands_before(&self, at: usize) -> Option<char> {
        let mut before = self.units[..at].iter().rev().map(|unit| unit.read);
        before.find(|c| !is_mark(*c))
    }

    /// The first place from `at` on whose character `holds` does not hold for.
    fn end_of(&self, at: usize, holds: impl Fn(char) -> bool) -> usize {
        let run = self.units[at..].iter().take_while(|unit| holds(unit.read));
        at + run.count()
    }

    /// The place after `word`, where it stands at `at` as `same` compares two characters.
    fn after(&self, at: usize, word: &str, same: impl Fn(char, char) -> bool) -> Option<usize> {
        let mut end = at;
        for letter in word.chars() {
            if !same(self.at(end)?, letter) {
                return None;
            }
            end += 1;
        }
        Some(end)
    }

    fn after_exactly(&self, at: usize, word: &str) -> Option<usize> {
        self.after(at, word, |a, b| a == b)
    }

    /// What the address whose scheme ends at `at` is, where `://` stands there after a scheme.
    fn address(&self, at: usize) -> Option<Address> {
        self.after_exactly(at, "://")?;
        let before = self.units[..at].iter().rev();
        let length = before.take_while(|unit| in_scheme(unit.read)).count();
        if self.replaced.is_some_and(|end| at - length <= end) {
            return Some(Address::Machine);
        }
        let scheme: String = self.units[at - length..at]
            .iter()
            .map(|unit| unit.read)
            .skip_while(|c| !c.is_ascii_alphabetic())
            .collect();
        match scheme.to_ascii_lowercase().as_str() {
            "" => None,
            "http" | "https" => Some(Address::Web),
            _ => Some(Address::Machine),
        }
    }

    /// The account's name of the home directory's path that starts at `at`, where one does.
    fn name_from(&self, at: usize) -> Option<Range<usize>> {
        let start = self
            .home_from_the_root(at)
            .filter(|_| self.path_may_start(at))
            .or_else(|| self.home_on_a_drive(at))
            .or_else(|| self.home_in_a_folder_s_name(at))?;
        let end = self.end_of_name(&start);
        (end > start.name).then_some(start.name..end)
    }

    /// The start of the name in `/Users/<name>`, `/home/<name>`, `/var/home/<name>`,
    /// `/c/Users/<name>` or `/mnt/c/Users/<name>`.
    fn home_from_the_root(&self, at: usize) -> Option<Start> {
        self.at(at).filter(|c| *c == '/')?;
        let home = HOMES.iter().find_map(|home| self.after_exactly(at, home));
        if let Some(name) = home {
            return Some(Start {
                name,
                spaces: false,
            });
        }
        let drive = self.after_exactly(at, "/mnt/").unwrap_or(at + 1);
        self.drive_letter(drive)?;
        let name = self.after_exactly(drive + 1, "/Users/")?;
        Some(Start { name, spaces: true })
    }

    /// Whether nothing before the separator at `at` says that it goes on a path.
    fn path_may_start(&self, at: usize) -> bool {
        self.address_path == Some(at)
            || self.replaced != Some(at) && !self.stands_before(at).is_some_and(goes_on)
    }

    /// The start of the name in `C:\Users\<name>`.
    fn home_on_a_drive(&self, at: usize) -> Option<Start> {
        let folder = self.after_drive(at)?;
        if self.stands_before(at).is_some_and(is_letter) {
            return None;
        }
        let end = self.after(folder, "users", |a, b| a.eq_ignore_ascii_case(&b))?;
        self.at(end).filter(|c| is_separator(*c))?;
        Some(Start {
            name: end + 1,
            spaces: true,
        })
    }

    /// The start of the name in `-Users-<name>-<folders>`, `-home-<name>-<folders>` or
    /// `C--Users-<name>-<folders>`, a folder's name made from a whole path. The name and the
    /// folders cannot be told apart there, so all of them go as the name.
    fn home_in_a_folder_s_name(&self, at: usize) -> Option<Start> {
        self.before(at).filter(|c| is_separator(*c))?;
        let name = self
            .after_exactly(at, "-Users-")
            .or_else(|| self.after_exactly(at, "-home-"))
            .or_else(|| {
                self.drive_letter(at)?;
                self.after_exactly(at + 1, "--Users-")
            })?;
        Some(Start {
            name,
            spaces: false,
        })
    }

    /// The place after a drive's letter, its colon and a separator, where they stand at `at`.
    fn after_drive(&self, at: usize) -> Option<usize> {
        self.drive_letter(at)?;
        let separator = self.after_exactly(at + 1, ":")?;
        self.at(separator).filter(|c| is_separator(*c))?;
        Some(separator + 1)
    }

    fn drive_letter(&self, at: usize) -> Option<char> {
        self.at(at).filter(char::is_ascii_alphabetic)
    }

    /// Where the account's name that `start` begins ends, without the full stops that close it:
    /// `start` itself where there is none.
    fn end_of_name(&self, start: &Start) -> usize {
        let mut end = self.end_of(start.name, in_name);
        if start.spaces && end > start.name && self.at(end) == Some(' ') {
            let spaced = self.end_of(end, |c| in_name(c) || c == ' ');
            if self.at(spaced).is_some_and(is_separator) {
                end = spaced;
            }
        }
        while end > start.name && self.before(end) == Some('.') {
            end -= 1;
        }
        end
    }
}

fn is_separator(c: char) -> bool {
    matches!(c, '/' | '\\')
}

/// Whether `c` is a letter, a digit or a mark, the part of a letter that many scripts, and macOS in
/// a file's name, write as a character of its own. It goes by the Unicode tables the workspace
/// pins and not by `char`'s own, which move with the Rust toolchain: another toolchain would then
/// clean the same text otherwise.
fn is_letter(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    matches!(
        c.general_category_group(),
        GeneralCategoryGroup::Letter | GeneralCategoryGroup::Mark | GeneralCategoryGroup::Number
    )
}

fn is_mark(c: char) -> bool {
    !c.is_ascii() && c.general_category_group() == GeneralCategoryGroup::Mark
}

/// Whether an account's name holds `c`.
fn in_name(c: char) -> bool {
    is_letter(c) || matches!(c, '.' | '_' | '-' | '+' | '@' | '~')
}

/// Whether a separator after `c` goes on a path that started before it.
fn goes_on(c: char) -> bool {
    is_letter(c)
        || is_separator(c)
        || matches!(c, '_' | '.' | '…' | '~' | '@' | '#' | ')' | ']' | '}')
}

fn in_scheme(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')
}

/// Whether the host of an address holds `c`: its path starts at the first separator after it.
fn in_host(c: char) -> bool {
    let closes = matches!(c, '"' | '\'' | '`' | '<' | '>' | '(' | ')' | '=');
    !closes && !c.is_whitespace() && !is_separator(c)
}

/// Whether the host and the path of an `http` address hold `c`. Its query and its fragment, which
/// may carry a path of the machine, start at a character that they do not.
fn in_web_address(c: char) -> bool {
    in_name(c) || matches!(c, '/' | ':')
}
