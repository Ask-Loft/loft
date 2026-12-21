//! The class of a path among the known trees, by its words alone.

pub use yardlog::session::consult::Class;

/// The distinct classes of `classes`, in the order `spec`, `code`, `other`.
pub fn ordered(classes: impl IntoIterator<Item = Class>) -> Vec<Class> {
    let mut distinct: Vec<Class> = classes.into_iter().collect();
    distinct.sort_unstable();
    distinct.dedup();
    distinct
}

/// `path` made absolute against `dir`, with `.` and `..` resolved; none for a path from `~`. One on
/// a Windows drive or share is written with `/`, as git writes it: `C:/work/a.rs`, and one that
/// begins with a single `/` or `\` there starts at the root of that volume. What it gives
/// resolves to itself from any directory of that volume. A path that begins with `//` names a
/// share only from such a directory: anywhere else it is a plain path with a `/` too many.
pub fn resolve(path: &str, dir: &str) -> Option<String> {
    if path == "~" || path.starts_with("~/") {
        return None;
    }
    let here = on_volume(dir);
    let named = on_volume(path).filter(|_| here.is_some() || !path.starts_with('/'));
    if let Some((volume, rest)) = named {
        return Some(format!("{volume}{}", settled(&rest)));
    }
    let Some((volume, from)) = here else {
        let absolute = path.starts_with('/');
        let from = if absolute { "" } else { dir };
        return Some(settled(&format!("{from}/{path}")));
    };
    let path = path.replace('\\', "/");
    Some(if path.starts_with("//") {
        // The start of a share, and none of this volume's.
        settled(&path)
    } else if path.starts_with('/') {
        format!("{volume}{}", settled(&path))
    } else {
        format!("{volume}{}", settled(&format!("{from}/{path}")))
    })
}

/// The absolute path the parts of `path` between its `/` lead to.
fn settled(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

/// The Windows drive or share that `path` names from its root, and the rest of it, both written
/// with `/`: `C:\a`, `C:/a`, `\\host\share\a` and `//host/share/a`, each also as Windows resolves it,
/// after `\\?\`.
fn on_volume(path: &str) -> Option<(String, String)> {
    let doubled = path.starts_with("//") || path.starts_with(r"\\");
    let path = path.replace('\\', "/");
    let plain = path.strip_prefix("//?/");
    let share = match plain {
        Some(plain) => plain.strip_prefix("UNC/"),
        None => path.strip_prefix("//"),
    };
    if let Some(share) = share.filter(|_| doubled) {
        let mut parts = share.splitn(3, '/');
        let mut name = || parts.next().filter(|name| !name.is_empty());
        let volume = format!("//{}/{}", name()?, name()?);
        return Some((volume, parts.next().unwrap_or_default().to_owned()));
    }
    let (drive, rest) = plain.unwrap_or(&path).split_once(':')?;
    let letter = drive.len() == 1 && drive.as_bytes()[0].is_ascii_alphabetic();
    let rooted = letter && rest.starts_with('/');
    rooted.then(|| (format!("{}:", drive.to_ascii_uppercase()), rest.to_owned()))
}

/// `absolute` within the tree `root`, when the tree holds it: empty for the tree itself.
fn within<'a>(absolute: &'a str, root: &str) -> Option<&'a str> {
    if absolute == root {
        return Some("");
    }
    absolute
        .strip_prefix(root.trim_end_matches('/'))?
        .strip_prefix('/')
}

/// The class of `path`, named by an agent in `dir`, among the known `trees`.
pub fn class_of(path: &str, dir: &str, trees: &[String]) -> Class {
    class_in(path, dir, trees).unwrap_or(Class::Other)
}

/// The class of `path`, named by an agent in `dir`, in the nearest of the known `trees` that holds
/// it; none where none does.
pub fn class_in(path: &str, dir: &str, trees: &[String]) -> Option<Class> {
    let absolute = resolve(path, dir)?;
    // The nearest tree is the one that leaves the shortest path within it.
    let inside = trees
        .iter()
        .filter_map(|tree| within(&absolute, &resolve(tree, tree)?).map(str::to_owned))
        .min_by_key(String::len)?;
    Some(match inside.split('/').next() {
        Some("spec") => Class::Spec,
        Some(".git" | ".yard") => Class::Other,
        _ => Class::Code,
    })
}
