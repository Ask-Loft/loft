//! What the script finds in an archive once it reads one: archives that hold too little, too much
//! or something else than was packed, and how far it reads one that unpacks to too much.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output};

use flate2::Compression;
use flate2::write::GzEncoder;

use super::{Packed, archive, digests_now, executable, packed, script, stand_in, text, unpacked};
use crate::common::workflow::read;
use crate::common::{stderr, workspace};

impl Packed {
    fn inspect(&self, digests: &str) -> Output {
        let (binaries, archives) = (text(&self.binaries), text(&self.archives));
        script(&workspace(), &["inspect", binaries, archives, digests])
    }

    /// Packs `files`, the first of them with the permissions `mode`, in an archive of `platform`,
    /// which has none yet.
    fn pack(&self, platform: &str, mode: u32, files: &[(&str, &str)]) {
        let staged = self.scratch.0.join("staged");
        fs::create_dir_all(&staged).unwrap();
        for (name, content) in files {
            fs::write(staged.join(name), content).unwrap();
        }
        let first = staged.join(files[0].0);
        fs::set_permissions(first, fs::Permissions::from_mode(mode)).unwrap();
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
        // Empty, so that its name alone gives it away.
        added.push(("extra", ""));
        let mut changed = whole.to_vec();
        changed[2].1 = "another notice";
        for (files, accepted) in [
            (whole.to_vec(), true),
            (whole[..2].to_vec(), false),
            (added, false),
            (changed, false),
        ] {
            let release = unpacked();
            release.pack(platform, 0o755, &files);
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

#[test]
fn a_tar_archive_whose_binary_cannot_be_run_is_refused() {
    let release = unpacked();
    let binary = stand_in("linux-x64");
    let (license, notice) = (read("LICENSE"), read("NOTICE"));
    let files = [
        ("loft", binary.as_str()),
        ("LICENSE", license.as_str()),
        ("NOTICE", notice.as_str()),
    ];
    release.pack("linux-x64", 0o644, &files);
    let output = release.inspect(&digests_now(&release.archives));
    assert_eq!(output.status.code(), Some(1));
    let report = stderr(&output);
    assert!(
        report.contains(&archive("linux-x64")) && report.contains("not executable"),
        "{report}"
    );
}

#[test]
fn an_archive_that_unpacks_to_one_byte_more_than_the_packed_files_is_refused_for_its_size() {
    let (license, notice) = (read("LICENSE"), read("NOTICE"));
    for platform in ["linux-x64", "win32-x64"] {
        let release = unpacked();
        let longer = stand_in(platform) + "\n";
        let files = [
            (executable(platform), longer.as_str()),
            ("LICENSE", license.as_str()),
            ("NOTICE", notice.as_str()),
        ];
        release.pack(platform, 0o755, &files);
        let output = release.inspect(&digests_now(&release.archives));
        assert_eq!(output.status.code(), Some(1), "{platform}");
        let report = stderr(&output);
        assert!(report.contains("unpacks to more"), "{platform}: {report}");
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
    release.pack("win32-x64", 0o755, &[("loft.exe", &zeros)]);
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
