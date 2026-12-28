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
/// name, with `?` for the letter of a Windows drive.
const HOMES: [&str; 6] = [
    "/Users/",
    "/home/",
    "/var/home/",
    "/System/Volumes/Data/Users/",
    "/?/Users/",
    "/mnt/?/Users/",
];

/// The start of a home directory's path on a Windows drive, as [`HOMES`] writes one.
const HOME_ON_A_DRIVE: &str = "?:/users/";

/// The folder of the home directories on a Windows drive, as [`HOMES`] writes one.
const USERS_ON_A_DRIVE: &str = "?:/users";

/// `text` with the name of the account in each home directory's path that starts in it replaced by
/// `user`. A text it changes nothing in is borrowed. Cleaning a cleaned text changes nothing.
#[must_use]
pub fn clean(text: &str) -> Cow<'_, str> {
    // Each form of a path holds a separator, as it is or percent-encoded.
    if !text.contains(['/', '\\', '%']) {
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
    /// Where the path of the last address of another scheme than `http` and `https` starts: at the
    /// last of the separators that follow its host.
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
    /// separator and a letter, as in `C:\Users\nina`. Right after `C:\Users`, where a name is
    /// looked for, a path on a drive counts only where it is a home directory's: the name in
    /// `C:\Users\tj:/work` is `tj`.
    fn read_escapes(&mut self) {
        for after in 2..self.units.len() {
            let written = (self.units[after - 2].read, self.units[after - 1].read);
            if matches!(written, ('\\', 'n' | 'r' | 't')) && self.path_or_address_starts(after) {
                self.units[after - 2].read = '\n';
                self.units[after - 1].read = '\n';
            }
        }
    }

    /// Whether what stands at `at`, after an escape of two characters, starts a home directory's
    /// path from the root, a path on a drive or an address. Where the escape follows
    /// [`USERS_ON_A_DRIVE`], the path on a drive is a home directory's.
    fn path_or_address_starts(&self, at: usize) -> bool {
        let scheme = || {
            self.at(at).filter(char::is_ascii_alphabetic)?;
            self.after_exactly(self.end_of(at, in_scheme), "://")
        };
        let users = (at - 2)
            .checked_sub(USERS_ON_A_DRIVE.len())
            .and_then(|users| self.after(users, USERS_ON_A_DRIVE, on_a_drive));
        let drive = if users.is_some() {
            HOME_ON_A_DRIVE
        } else {
            "?:/"
        };
        self.home_from_the_root(at, in_a_path).is_some()
            || self.after(at, drive, on_a_drive).is_some()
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
                    let host = self.end_of(at + 3, in_host);
                    let path = self.end_of(host, is_separator);
                    self.address_path = Some(path.saturating_sub(1).max(host));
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
            .home_from_the_root(at, in_a_path)
            .filter(|_| self.path_may_start(at))
            .or_else(|| self.home_on_a_drive(at))
            .or_else(|| self.home_in_a_folder_s_name(at))?;
        let end = self.end_of_name(&start);
        (end > start.name).then_some(start.name..end)
    }

    /// The start of the name in a path from the root, one of [`HOMES`], whose characters `stands`
    /// compares with the text's.
    fn home_from_the_root(&self, at: usize, stands: fn(char, char) -> bool) -> Option<Start> {
        // This runs at every character of a text, and few of them start a path.
        self.at(at).filter(|c| stands(*c, '/'))?;
        HOMES.iter().find_map(|home| {
            Some(Start {
                name: self.after(at, home, stands)?,
                spaces: home.contains('?'),
            })
        })
    }

    /// Whether nothing before the separator at `at` says that it goes on a path.
    fn path_may_start(&self, at: usize) -> bool {
        self.address_path == Some(at)
            || self.replaced != Some(at) && !self.stands_before(at).is_some_and(goes_on)
    }

    /// The start of the name in `C:\Users\<name>`.
    fn home_on_a_drive(&self, at: usize) -> Option<Start> {
        let name = self.after(at, HOME_ON_A_DRIVE, on_a_drive)?;
        let starts = !self.stands_before(at).is_some_and(is_letter);
        starts.then_some(Start { name, spaces: true })
    }

    /// The start of the name in a folder's name made from a whole path, such as
    /// `-Users-<name>-<folders>` or `C--Users-<name>-<folders>`, in each form a path has. The name
    /// and the folders cannot be told apart there, so all of them go as the name, which holds no
    /// spaces.
    fn home_in_a_folder_s_name(&self, at: usize) -> Option<Start> {
        self.before(at).filter(|c| is_separator(*c))?;
        let from_the_root = self.home_from_the_root(at, in_a_folder_s_name);
        let name = from_the_root.map(|start| start.name).or_else(|| {
            self.after(at, HOME_ON_A_DRIVE, |c, of| {
                in_a_folder_s_name(c.to_ascii_lowercase(), of)
            })
        })?;
        Some(Start {
            name,
            spaces: false,
        })
    }

    /// Where the account's name that `start` begins ends, without the full stops that close it:
    /// `start` itself where there is none. It holds spaces only where a separator of the kind that
    /// stands before the name follows it, and never ends with one: otherwise the spaces are those
    /// of a sentence or of a command, which goes on after the path.
    fn end_of_name(&self, start: &Start) -> usize {
        let end = self.end_of(start.name, in_name);
        if start.spaces && end > start.name && self.at(end) == Some(' ') {
            let spaced = self.end_of(end, |c| in_name(c) || c == ' ');
            let name = self.without_full_stops(start.name, spaced);
            if self.at(spaced).is_some_and(is_separator)
                && self.at(spaced) == self.before(start.name)
                && self.before(name) != Some(' ')
            {
                return name;
            }
        }
        self.without_full_stops(start.name, end)
    }

    /// The end of the name from `start` to `end` without the full stops that close it.
    fn without_full_stops(&self, start: usize, end: usize) -> usize {
        let name = self.units[start..end].iter().rev();
        end - name.take_while(|unit| unit.read == '.').count()
    }
}

/// Whether `c` stands for `of`, a character of a form, in a path from the root.
fn in_a_path(c: char, of: char) -> bool {
    match of {
        '?' => c.is_ascii_alphabetic(),
        _ => c == of,
    }
}

/// Whether `c` stands for `of` in a path on a drive, which writes `Users` in any case.
fn on_a_drive(c: char, of: char) -> bool {
    match of {
        '/' => is_separator(c),
        _ => in_a_path(c.to_ascii_lowercase(), of),
    }
}

/// Whether `c` stands for `of` in a folder's name made from a whole path.
fn in_a_folder_s_name(c: char, of: char) -> bool {
    match of {
        '/' | ':' => c == '-',
        _ => in_a_path(c, of),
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
