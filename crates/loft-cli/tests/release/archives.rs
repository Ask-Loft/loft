//! The archives of the GitHub release (the Feature "Releases"), which
//! `scripts/release-archives.sh` packs, inspects and compares. A test opens an archive only once
//! its bytes have the SHA-256 the script gave, and reads no more of it than it expects.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest as _, Sha256};

use crate::common::workflow::read;
use crate::common::{PLATFORMS, Scratch, stderr, stdout, workspace};

const VERSION: &str = "1.2.3";
const SCRIPT: &str = "scripts/release-archives.sh";

/// The script of `root`, run with no file for a workflow step's outputs, which GitHub's runner
/// names to the step that runs these tests.
fn script(root: &Path, args: &[&str]) -> Output {
    Command::new(root.join(SCRIPT))
        .env_remove("GITHUB_OUTPUT")
        .args(args)
        .output()
        .unwrap()
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn executable(platform: &str) -> &'static str {
    if platform.starts_with("win32") {
        "loft.exe"
    } else {
        "loft"
    }
}

fn archive(platform: &str) -> String {
    let extension = if platform.starts_with("win32") {
        "zip"
    } else {
        "tar.gz"
    };
    format!("loft-{VERSION}-{platform}.{extension}")
}

/// What the stand-in binary of `platform` holds.
fn stand_in(platform: &str) -> String {
    format!("the binary for {platform}\n")
}

/// A stand-in binary for each platform, without its execute bits, as a download of the build's
/// artifacts leaves it.
fn binaries(scratch: &Scratch) -> PathBuf {
    let binaries = scratch.0.join("binaries");
    for platform in PLATFORMS {
        let dir = binaries.join(platform);
        fs::create_dir_all(&dir).unwrap();
        let binary = dir.join(executable(platform));
        fs::write(&binary, stand_in(platform)).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o644)).unwrap();
    }
    binaries
}

/// The archives of a release and the digests the script printed as it packed them.
struct Packed {
    scratch: Scratch,
    binaries: PathBuf,
    archives: PathBuf,
    digests: String,
}

/// A stand-in binary for each platform, and no archive yet.
fn unpacked() -> Packed {
    let scratch = Scratch::empty();
    let archives = scratch.0.join("archives");
    fs::create_dir_all(&archives).unwrap();
    Packed {
        binaries: binaries(&scratch),
        scratch,
        archives,
        digests: String::new(),
    }
}

/// An archive for each platform, as the script packed it.
fn packed() -> Packed {
    let mut packed = unpacked();
    let (binaries, archives) = (text(&packed.binaries), text(&packed.archives));
    let output = script(&workspace(), &["pack", binaries, archives, VERSION]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    stdout(&output).trim_end().clone_into(&mut packed.digests);
    packed
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The digests of the archives in `dir` as they are now, in the form the script prints.
fn digests_now(dir: &Path) -> String {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort_unstable();
    let lines: Vec<_> = names
        .iter()
        .map(|name| format!("{}  {name}", sha256(&fs::read(dir.join(name)).unwrap())))
        .collect();
    lines.join("\n")
}

impl Packed {
    /// The bytes of the archive `name`, which have the digest the script printed for it.
    fn bytes(&self, name: &str) -> Vec<u8> {
        let bytes = fs::read(self.archives.join(name)).unwrap();
        let line = format!("{}  {name}", sha256(&bytes));
        assert!(
            self.digests.lines().any(|each| each == line),
            "{name} is not the archive the script packed: {}",
            self.digests
        );
        bytes
    }

    fn inspect(&self, digests: &str) -> Output {
        let (binaries, archives) = (text(&self.binaries), text(&self.archives));
        script(&workspace(), &["inspect", binaries, archives, digests])
    }

    fn check(&self, digests: &str) -> Output {
        script(&workspace(), &["check", text(&self.archives), digests])
    }

    /// Packs `files` in an archive of `platform`, which has none yet.
    fn pack(&self, platform: &str, files: &[(&str, &str)]) {
        let staged = self.scratch.0.join("staged");
        fs::create_dir_all(&staged).unwrap();
        for (name, content) in files {
            fs::write(staged.join(name), content).unwrap();
        }
        let path = self.archives.join(archive(platform));
        let mut command = if platform.starts_with("win32") {
            let mut zip = Command::new("zip");
            zip.arg("-qX");
            zip
        } else {
            let mut tar = Command::new("tar");
            tar.env("COPYFILE_DISABLE", "1").arg("-czf");
            tar
        };
        let output = command
            .arg(&path)
            .args(files.iter().map(|(name, _)| name))
            .current_dir(&staged)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    }
}

/// A file as an archive holds it: its name, its text and whether it is executable.
type Held = (String, String, bool);

/// The files the gzip-compressed tar archive `bytes` holds, reading at most `limit` bytes of it
/// unpacked.
fn in_tar(bytes: &[u8], limit: u64) -> Vec<Held> {
    let unpacked = flate2::read::GzDecoder::new(bytes).take(limit);
    tar::Archive::new(unpacked)
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_str().unwrap().to_owned();
            let executable = entry.header().mode().unwrap() & 0o111 == 0o111;
            let mut content = String::new();
            entry.read_to_string(&mut content).unwrap();
            (name, content, executable)
        })
        .collect()
}

/// The files the zip archive `bytes` holds, reading at most `limit` bytes of each.
fn in_zip(scratch: &Scratch, bytes: &[u8], limit: u64) -> Vec<Held> {
    let path = scratch.0.join("read.zip");
    fs::write(&path, bytes).unwrap();
    let listed = Command::new("unzip")
        .arg("-Z1")
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(listed.status.code(), Some(0), "{}", stderr(&listed));
    stdout(&listed)
        .lines()
        .map(|name| {
            let mut unzip = Command::new("unzip")
                .arg("-p")
                .arg(&path)
                .arg(name)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let mut content = String::new();
            let mut unpacked = unzip.stdout.take().unwrap().take(limit);
            unpacked.read_to_string(&mut content).unwrap();
            drop(unpacked);
            unzip.wait().unwrap();
            (name.to_owned(), content, false)
        })
        .collect()
}

#[test]
fn each_platform_s_archive_holds_the_binary_the_license_and_the_notices() {
    let packed = packed();
    let (license, notice) = (read("LICENSE"), read("NOTICE"));
    let limit = (license.len() + notice.len() + 64 * 1024) as u64;
    for platform in PLATFORMS {
        let bytes = packed.bytes(&archive(platform));
        let windows = platform.starts_with("win32");
        let held = if windows {
            in_zip(&packed.scratch, &bytes, limit)
        } else {
            in_tar(&bytes, limit)
        };
        let expected = [
            (
                executable(platform).to_owned(),
                stand_in(platform),
                !windows,
            ),
            ("LICENSE".to_owned(), license.clone(), false),
            ("NOTICE".to_owned(), notice.clone(), false),
        ];
        assert_eq!(held, expected, "{platform}");
    }
}

#[test]
fn the_sha_256_of_each_archive_and_nothing_else_is_printed_as_it_is_packed() {
    let packed = packed();
    assert_eq!(packed.digests, digests_now(&packed.archives));
    let named: Vec<_> = packed
        .digests
        .lines()
        .map(|line| line.split_once("  ").unwrap().1.to_owned())
        .collect();
    assert_eq!(named, PLATFORMS.map(archive));
}

#[test]
fn a_workflow_is_given_the_digests_as_an_output_of_the_step_that_packs() {
    let release = unpacked();
    let outputs = release.scratch.0.join("outputs");
    fs::write(&outputs, "earlier=kept\n").unwrap();
    let root = workspace();
    let output = Command::new(root.join(SCRIPT))
        .env("GITHUB_OUTPUT", &outputs)
        .args(["pack", text(&release.binaries), text(&release.archives)])
        .arg(VERSION)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let digests = digests_now(&release.archives);
    assert_eq!(
        fs::read_to_string(&outputs).unwrap(),
        format!("earlier=kept\ndigests<<END\n{digests}\nEND\n")
    );
}

/// The script, `LICENSE` and `NOTICE` under a root of their own, for a test that changes them.
fn root_of_its_own(scratch: &Scratch) -> PathBuf {
    let root = scratch.0.join("root");
    fs::create_dir_all(root.join("scripts")).unwrap();
    for file in [SCRIPT, "LICENSE", "NOTICE"] {
        fs::copy(workspace().join(file), root.join(file)).unwrap();
    }
    root
}

#[test]
fn a_missing_or_empty_license_or_notice_stops_the_packing_before_any_archive() {
    for notice in ["LICENSE", "NOTICE"] {
        for empty in [false, true] {
            let scratch = Scratch::empty();
            let binaries = binaries(&scratch);
            let root = root_of_its_own(&scratch);
            let out = scratch.0.join("archives");
            if empty {
                fs::write(root.join(notice), "").unwrap();
            } else {
                fs::remove_file(root.join(notice)).unwrap();
            }
            let output = script(&root, &["pack", text(&binaries), text(&out), VERSION]);
            assert_eq!(output.status.code(), Some(1), "{notice}");
            assert!(stderr(&output).contains(notice), "{}", stderr(&output));
            assert_eq!(stdout(&output), "");
            let left = fs::read_dir(&out).map_or(0, Iterator::count);
            assert_eq!(left, 0, "{notice}");
        }
    }
}

#[test]
fn a_missing_binary_stops_the_packing_and_is_named() {
    let scratch = Scratch::empty();
    let binaries = binaries(&scratch);
    fs::remove_file(binaries.join("win32-x64/loft.exe")).unwrap();
    let out = scratch.0.join("archives");
    let output = script(
        &workspace(),
        &["pack", text(&binaries), text(&out), VERSION],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("win32-x64/loft.exe"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_archive_changed_since_it_was_packed_is_refused_before_it_is_read() {
    let packed = packed();
    let as_packed = packed.inspect(&packed.digests);
    assert_eq!(as_packed.status.code(), Some(0), "{}", stderr(&as_packed));
    // Not an archive at all, so reading it would be reported as well.
    fs::write(packed.archives.join(archive("linux-x64")), "changed").unwrap();
    let output = packed.inspect(&packed.digests);
    assert_eq!(output.status.code(), Some(1));
    let report = stderr(&output);
    assert_eq!(report.lines().count(), 1, "{report}");
    assert!(report.contains("not the ones packed"), "{report}");
}

#[test]
fn an_archive_that_does_not_hold_exactly_the_packed_files_is_refused() {
    let license = read("LICENSE");
    let notice = read("NOTICE");
    for platform in ["linux-x64", "win32-x64"] {
        let binary = stand_in(platform);
        let name = executable(platform);
        let whole = [
            (name, binary.as_str()),
            ("LICENSE", license.as_str()),
            ("NOTICE", notice.as_str()),
        ];
        let mut added = whole.to_vec();
        added.push(("extra", "more"));
        let mut changed = whole.to_vec();
        changed[2].1 = "another notice";
        for (files, accepted) in [
            (whole.to_vec(), true),
            (whole[..2].to_vec(), false),
            (added, false),
            (changed, false),
        ] {
            let release = unpacked();
            release.pack(platform, &files);
            let output = release.inspect(&digests_now(&release.archives));
            let names: Vec<_> = files.iter().map(|(name, _)| name).collect();
            assert_eq!(
                output.status.success(),
                accepted,
                "{platform} {names:?}: {}",
                stderr(&output)
            );
            if !accepted {
                assert!(
                    stderr(&output).contains(&archive(platform)),
                    "{}",
                    stderr(&output)
                );
            }
        }
    }
}

/// How far the bombs of the tests below unpack: far past the packed files, yet quick to make.
const BOMB: usize = 8 * 1024 * 1024;

/// The refusal of an archive that unpacks to too much, and nothing else: each bomb is broken at
/// its end, so a tool that read it that far would have reported it.
fn assert_refused_unread(release: &Packed, platform: &str) {
    let output = release.inspect(&digests_now(&release.archives));
    assert_eq!(output.status.code(), Some(1));
    let report = stderr(&output);
    assert_eq!(report.lines().count(), 1, "{report}");
    assert!(
        report.contains(&archive(platform)) && report.contains("unpacks to more"),
        "{report}"
    );
}

#[test]
fn a_tar_archive_that_unpacks_to_too_much_is_refused_without_being_read_to_its_end() {
    let release = unpacked();
    let mut bomb = GzEncoder::new(Vec::new(), Compression::best());
    bomb.write_all(&vec![0; BOMB]).unwrap();
    let mut bytes = bomb.finish().unwrap();
    // The checksum and the length that close the stream.
    bytes.truncate(bytes.len() - 8);
    fs::write(release.archives.join(archive("linux-x64")), bytes).unwrap();
    assert_refused_unread(&release, "linux-x64");
}

#[test]
fn a_zip_archive_that_unpacks_to_too_much_is_refused_without_being_read_to_its_end() {
    let release = unpacked();
    let zeros = "\0".repeat(BOMB);
    release.pack("win32-x64", &[("loft.exe", &zeros)]);
    let path = release.archives.join(archive("win32-x64"));
    let mut bytes = fs::read(&path).unwrap();
    // The checksum of the one file, in its own header and in the directory at the end.
    let directory = bytes
        .windows(4)
        .rposition(|window| window == b"PK\x01\x02")
        .unwrap();
    for checksum in [14, directory + 16] {
        bytes[checksum] ^= 0xff;
    }
    fs::write(&path, bytes).unwrap();
    assert_refused_unread(&release, "win32-x64");
}

#[test]
fn an_archive_missing_added_or_changed_since_it_was_packed_fails_the_check() {
    type Change = fn(&Path);
    let changes: [(&str, Change); 3] = [
        ("missing", |dir| {
            fs::remove_file(dir.join(archive("darwin-x64"))).unwrap();
        }),
        ("added", |dir| {
            fs::write(dir.join("loft-1.2.3-other.zip"), "added").unwrap();
        }),
        ("changed", |dir| {
            let path = dir.join(archive("darwin-x64"));
            let mut bytes = fs::read(&path).unwrap();
            *bytes.last_mut().unwrap() ^= 1;
            fs::write(&path, bytes).unwrap();
        }),
    ];
    for (name, change) in changes {
        let packed = packed();
        let output = packed.check(&packed.digests);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        change(&packed.archives);
        let output = packed.check(&packed.digests);
        assert_eq!(output.status.code(), Some(1), "{name}");
    }
}

#[test]
fn a_check_without_digests_or_archives_fails() {
    let packed = packed();
    assert_eq!(packed.check("").status.code(), Some(1));
    for archive in fs::read_dir(&packed.archives).unwrap() {
        fs::remove_file(archive.unwrap().path()).unwrap();
    }
    for digests in ["", &packed.digests] {
        assert_eq!(packed.check(digests).status.code(), Some(1), "{digests}");
    }
}

#[test]
fn the_notices_hold_the_whole_text_of_mermaid_s_license() {
    let license = read("crates/loft-cli/yard-page/vendor/mermaid.LICENSE");
    assert!(license.contains("Permission is hereby granted"));
    let notice = read("NOTICE");
    assert!(notice.contains(license.trim_end()), "{notice}");
}
