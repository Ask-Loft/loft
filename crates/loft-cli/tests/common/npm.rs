//! The npm packages as the tests build them: `scripts/npm-packages.sh` packs them into tarballs
//! from a binary for each platform, here the `loft` under test for this machine's and a stand-in
//! for each other one; a project installs them as npm does, and Node runs their launcher. The tests
//! of the release's archives (`release::archives`) pack the same stand-ins.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use plant_fixture_cache::{Inputs, cached};

use super::{PLATFORMS, Scratch, isolate, stderr, stdout, workspace};
use serde_json::Value;

/// The tarballs packed from the binary under test for this machine's platform, and from
/// [`stand_in`] for every other one: npm takes seconds to compress each `loft`, and no test runs
/// another platform's. They are packed once for each build of `loft`, in the fixture cache; a
/// test reads them and never writes there.
pub fn assembled() -> PathBuf {
    assembled_with(Path::new(env!("CARGO_BIN_EXE_loft")))
}

/// The file name of the binary for `platform`.
pub fn executable(platform: &str) -> &'static str {
    if platform.starts_with("win32") {
        "loft.exe"
    } else {
        "loft"
    }
}

/// What the stand-in for the binary of `platform` holds, which no test runs. It names its
/// platform, so that a package or an archive holding another platform's binary shows.
pub fn stand_in(platform: &str) -> String {
    format!("the binary for {platform}\n")
}

/// A stand-in binary for each platform, written under `binaries` as `<platform>/loft`, or
/// `<platform>/loft.exe` for Windows, without its execute bits, as a download of the build's
/// artifacts leaves it.
pub fn stand_ins(binaries: &Path) {
    for platform in PLATFORMS {
        let dir = binaries.join(platform);
        fs::create_dir_all(&dir).unwrap();
        let binary = dir.join(executable(platform));
        fs::write(&binary, stand_in(platform)).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o644)).unwrap();
    }
}

/// [`assembled`], with `binary` in place of `loft`, for a test that puts its own program there.
pub fn assembled_with(binary: &Path) -> PathBuf {
    let root = workspace();
    let host = host();
    let inputs = Inputs::default()
        .bytes("version", env!("CARGO_PKG_VERSION").as_bytes())
        .bytes("host", host.as_bytes())
        .file(binary)
        .file(&root.join("scripts/npm-packages.sh"))
        .file(&root.join("LICENSE"))
        .file(&root.join("NOTICE"))
        .tree(&root.join("npm/loft"));
    let inputs = PLATFORMS.iter().fold(inputs, |inputs, platform| {
        inputs.bytes(platform, stand_in(platform).as_bytes())
    });
    // Each program has an entry of its own, since the tests of one run ask for more than one.
    let program = binary.file_name().unwrap().to_string_lossy();
    cached(&format!("npm-packages-{program}"), &inputs, |out| {
        let binaries = out.join("binaries");
        stand_ins(&binaries);
        // Written over the stand-in, whose missing execute bits it keeps. A machine of a platform
        // `loft` is not released for has no package, and the tests that run none still pass there.
        if PLATFORMS.contains(&host.as_str()) {
            let own = binaries.join(&host).join(executable(&host));
            fs::write(&own, fs::read(binary).unwrap()).unwrap();
        }
        let output = Command::new(workspace().join("scripts/npm-packages.sh"))
            .arg(&binaries)
            .arg(out)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        fs::remove_dir_all(&binaries).unwrap();
    })
}

/// The package packed as `<out>/<name>.tgz`, extracted into `into` as npm installs it.
fn unpack(out: &Path, name: &str, into: &Path) -> PathBuf {
    fs::create_dir_all(into).unwrap();
    let output = Command::new("tar")
        .arg("-xzf")
        .arg(out.join(format!("{name}.tgz")))
        .args(["--strip-components", "1", "-C"])
        .arg(into)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
    into.to_path_buf()
}

/// The package packed as `<out>/<name>.tgz`, extracted in the scratch directory.
pub fn unpacked(scratch: &Scratch, out: &Path, name: &str) -> PathBuf {
    unpack(out, name, &scratch.0.join("unpacked").join(name))
}

pub fn manifest(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("package.json")).unwrap()).unwrap()
}

/// Node's name for this machine's platform and architecture.
pub fn host() -> String {
    let output = Command::new("node")
        .args(["-p", "process.platform + '-' + process.arch"])
        .output()
        .expect("node runs the launcher's tests");
    stdout(&output).trim().to_owned()
}

/// A project whose `node_modules` holds `@ask-loft/loft` and, with `platform`, this machine's
/// platform package, extracted from their tarballs as npm installs them.
pub fn project(scratch: &Scratch, platform: bool) -> PathBuf {
    project_from(scratch, &assembled(), platform)
}

/// [`project`], from the tarballs in `out`.
pub fn project_from(scratch: &Scratch, out: &Path, platform: bool) -> PathBuf {
    let scope = scratch.0.join("project/node_modules/@ask-loft");
    unpack(out, "loft", &scope.join("loft"));
    if platform {
        let name = format!("loft-{}", host());
        unpack(out, &name, &scope.join(&name));
    }
    scratch.0.join("project")
}

/// The launcher installed in `project`, run there by Node for a user whose home is `home`, with
/// Node first loading `preload` if given.
pub fn launcher(project: &Path, home: &Path, preload: Option<&str>) -> Command {
    let mut node = Command::new("node");
    isolate(&mut node, home);
    if let Some(script) = preload {
        let path = project.join("preload.js");
        fs::write(&path, script).unwrap();
        node.arg("--require").arg(path);
    }
    node.arg(project.join("node_modules/@ask-loft/loft/bin/loft.js"))
        .current_dir(project);
    node
}

/// The launcher run with `args` in `project` for a user whose home is `home`, with Node first
/// loading `preload` if given.
pub fn launch(project: &Path, home: &Path, preload: Option<&str>, args: &[&str]) -> Output {
    launcher(project, home, preload)
        .args(args)
        .output()
        .unwrap()
}

/// `scripts/npm-smoke.sh` run over the tarballs in `out`.
pub fn smoke(out: &Path) -> Output {
    Command::new(workspace().join("scripts/npm-smoke.sh"))
        .arg(out)
        .output()
        .unwrap()
}
