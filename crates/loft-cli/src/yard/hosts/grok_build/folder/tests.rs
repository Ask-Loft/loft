//! What a folder gives where another process puts something else in a place on the way, between one step and
//! the next.

use std::fs;
use std::path::{Path, PathBuf};

use super::read;

/// A folder of the test's own, by its name, gone with it.
struct Root(PathBuf);

impl Root {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("loft-folder-{test}-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A home whose `way/on` holds `text` in `usage.json`, under `name`.
fn holding(root: &Path, name: &str, text: &str) -> PathBuf {
    let home = root.join(name);
    fs::create_dir_all(home.join("way/on")).unwrap();
    fs::write(home.join("way/on/usage.json"), text).unwrap();
    home
}

#[test]
fn a_file_is_read_whole_up_to_its_most_bytes_and_a_folder_is_none() {
    let root = Root::new("whole");
    let home = holding(root.path(), "home", "own");
    let of = |way: &[&str], name: &str, most: u64| read(&home, way, name, most);
    assert_eq!(of(&["way", "on"], "usage.json", 3).unwrap(), b"own");
    assert_eq!(of(&["way", "on"], "usage.json", 2), None);
    assert_eq!(of(&["way"], "on", 3), None);
    assert_eq!(of(&["way", "off"], "usage.json", 3), None);
    assert_eq!(of(&["way", "on", "usage.json"], "usage.json", 3), None);
}

#[cfg(unix)]
mod replaced {
    use std::fs::File;
    use std::io::Read as _;
    use std::os::unix::fs::symlink;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::super::Folder;
    use super::{Root, fs, holding};

    fn text_of(mut file: File) -> String {
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn a_folder_replaced_once_it_is_open_leads_where_it_did() {
        let root = Root::new("folder");
        let (home, other) = (
            holding(root.path(), "home", "own"),
            holding(root.path(), "other", "another's"),
        );
        let way = Folder::at(&home).unwrap().within("way").unwrap();
        fs::rename(home.join("way"), root.path().join("moved")).unwrap();
        symlink(other.join("way"), home.join("way")).unwrap();
        let on = way.within("on").unwrap();
        fs::rename(root.path().join("moved/on"), root.path().join("gone")).unwrap();
        symlink(other.join("way/on"), root.path().join("moved/on")).unwrap();
        assert_eq!(text_of(on.file("usage.json").unwrap()), "own");
        // One replaced before it is opened is a link, which leads nowhere.
        assert!(Folder::at(&home).unwrap().within("way").is_none());
    }

    #[test]
    fn a_file_replaced_once_it_was_seen_is_neither_followed_nor_waited_for() {
        let root = Root::new("file");
        let home = holding(root.path(), "home", "own");
        let file = home.join("way/on/usage.json");
        let on = || {
            let way = Folder::at(&home).unwrap().within("way").unwrap();
            way.within("on").unwrap()
        };
        // `opened` is what comes after a look that found a file there.
        assert!(on().opened("usage.json").is_some());
        fs::rename(&file, root.path().join("own")).unwrap();
        symlink(root.path().join("own"), &file).unwrap();
        assert!(on().opened("usage.json").is_none(), "a link");
        fs::remove_file(&file).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&file).status();
        assert!(made.unwrap().success());
        let (says, said) = mpsc::channel();
        let on = on();
        std::thread::spawn(move || says.send(on.opened("usage.json").is_none()));
        let refused = said.recv_timeout(Duration::from_secs(10));
        assert_eq!(refused, Ok(true), "a pipe nothing writes to");
    }
}

#[cfg(windows)]
mod held {
    use std::path::Path;
    use std::process::Command;

    use super::super::Folder;
    use super::{Root, fs, holding, read};

    /// Has `link` lead to the folder `to`, as any account may.
    fn joins(link: &Path, to: &Path) {
        let mut made = Command::new("cmd");
        let made = made.args(["/c", "mklink", "/J"]).arg(link).arg(to).output();
        assert!(made.unwrap().status.success());
    }

    #[test]
    fn a_junction_on_the_way_leads_nowhere_and_one_to_the_home_does() {
        let root = Root::new("junction");
        let home = holding(root.path(), "home", "own");
        let other = holding(root.path(), "other", "another's");
        fs::rename(home.join("way/on"), root.path().join("moved")).unwrap();
        joins(&home.join("way/on"), &other.join("way/on"));
        assert_eq!(read(&home, &["way", "on"], "usage.json", 9), None);
        joins(&root.path().join("elsewhere"), &other);
        let read = read(
            &root.path().join("elsewhere"),
            &["way", "on"],
            "usage.json",
            9,
        );
        assert_eq!(read.unwrap(), b"another's");
    }

    #[test]
    fn a_folder_that_is_open_cannot_be_replaced_and_its_file_can() {
        let root = Root::new("held");
        let home = holding(root.path(), "home", "own");
        let on = Folder::at(&home).unwrap().within("way").unwrap();
        let on = on.within("on").unwrap();
        for held in ["way", "way/on"] {
            let moved = fs::rename(home.join(held), root.path().join("moved"));
            assert!(moved.is_err(), "{held}");
        }
        let fresh = home.join("way/on/fresh.json");
        fs::write(&fresh, "new").unwrap();
        fs::rename(&fresh, home.join("way/on/usage.json")).unwrap();
        assert!(on.file("usage.json").is_some());
    }
}
