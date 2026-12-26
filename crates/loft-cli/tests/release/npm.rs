//! The npm packages (the Feature "The npm package"): the packages `scripts/npm-packages.sh`
//! packs, and the launcher of `@ask-loft/loft`, which runs the binary of the platform it is
//! installed on. `scripts/npm-smoke.sh` runs that launcher from the tarballs, as the release does
//! before it publishes them.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::common::npm::{
    assembled, assembled_with, executable, host, launch, launcher, manifest, project, project_from,
    smoke, stand_in, unpacked,
};
use crate::common::{PLATFORMS, Scratch, config_under, isolate, stderr, stdout, workspace};

#[test]
fn every_package_carries_the_version_of_loft() {
    let scratch = Scratch::empty();
    let out = assembled();
    let main = manifest(&unpacked(&scratch, &out, "loft"));
    assert_eq!(main["version"], env!("CARGO_PKG_VERSION"));
    let mut optional = json!({});
    for platform in PLATFORMS {
        let package = manifest(&unpacked(&scratch, &out, &format!("loft-{platform}")));
        assert_eq!(package["version"], env!("CARGO_PKG_VERSION"), "{platform}");
        optional[format!("@ask-loft/loft-{platform}")] = json!(env!("CARGO_PKG_VERSION"));
    }
    assert_eq!(main["optionalDependencies"], optional);
}

#[test]
fn each_platform_package_declares_its_platform_and_holds_its_binary() {
    let scratch = Scratch::empty();
    let out = assembled();
    let host = host();
    for platform in PLATFORMS {
        let dir = unpacked(&scratch, &out, &format!("loft-{platform}"));
        let package = manifest(&dir);
        let (os, cpu) = platform.split_once('-').unwrap();
        assert_eq!(package["name"], format!("@ask-loft/loft-{platform}"));
        assert_eq!(package["os"], json!([os]));
        assert_eq!(package["cpu"], json!([cpu]));
        let binary = dir.join("bin").join(executable(platform));
        let own = if platform == host {
            fs::read(env!("CARGO_BIN_EXE_loft")).unwrap()
        } else {
            stand_in(platform).into_bytes()
        };
        let held = fs::read(&binary).unwrap();
        // A stand-in names its platform; a whole `loft`, which is no text, is told by its length.
        let named = str::from_utf8(&held).map_or_else(
            |_| format!("a binary of {} bytes", held.len()),
            str::to_owned,
        );
        assert!(held == own, "{platform} holds {named}");
        if os != "win32" {
            let mode = fs::metadata(&binary).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "{platform}: {mode:o}");
        }
    }
}

#[test]
fn every_package_holds_the_license_and_the_notices() {
    let out = assembled();
    let ours = ["LICENSE", "NOTICE"].map(|file| {
        let text = fs::read_to_string(workspace().join(file)).unwrap();
        assert!(!text.is_empty(), "{file}");
        (file, text)
    });
    let platforms = PLATFORMS.map(|platform| format!("loft-{platform}"));
    for name in platforms.iter().map(String::as_str).chain(["loft"]) {
        // Each file alone: a package also holds a whole `loft`.
        for (file, text) in &ours {
            let output = Command::new("tar")
                .arg("-xzOf")
                .arg(out.join(format!("{name}.tgz")))
                .arg(format!("package/{file}"))
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
            assert_eq!(stdout(&output), *text, "{name}: {file}");
        }
    }
}

#[test]
fn the_launcher_runs_the_binary_with_its_arguments_streams_and_exit_code() {
    let scratch = Scratch::empty();
    let project = project(&scratch, true);
    let home = scratch.home();
    for args in [&["--version"][..], &["check"][..], &["no-such-command"][..]] {
        let launched = launch(&project, &home, None, args);
        let mut direct = Command::new(env!("CARGO_BIN_EXE_loft"));
        isolate(&mut direct, &home);
        let direct = direct.args(args).current_dir(&project).output().unwrap();
        assert_eq!(launched.status.code(), direct.status.code(), "{args:?}");
        assert_eq!(stdout(&launched), stdout(&direct), "{args:?}");
        assert_eq!(stderr(&launched), stderr(&direct), "{args:?}");
    }
}

#[test]
fn a_platform_without_a_package_is_reported_with_the_other_way_to_install() {
    let scratch = Scratch::empty();
    let project = project(&scratch, true);
    let elsewhere = "Object.defineProperty(process, 'platform', { value: 'aix' });";
    let output = launch(&project, &scratch.home(), Some(elsewhere), &["--version"]);
    assert_eq!(output.status.code(), Some(1));
    let report = stderr(&output);
    let arch = host().split_once('-').unwrap().1.to_owned();
    assert!(report.contains("aix") && report.contains(&arch), "{report}");
    assert!(report.contains("cargo install loft-cli"), "{report}");
}

#[test]
fn a_missing_platform_package_is_named_with_the_optional_dependencies() {
    let scratch = Scratch::empty();
    let project = project(&scratch, false);
    let output = launch(&project, &scratch.home(), None, &["--version"]);
    assert_eq!(output.status.code(), Some(1));
    let report = stderr(&output);
    assert!(
        report.contains(&format!("@ask-loft/loft-{}", host())),
        "{report}"
    );
    assert!(report.contains("optional"), "{report}");
}

#[test]
fn the_smoke_check_runs_loft_from_the_tarballs_and_reports_its_version() {
    let output = smoke(&assembled());
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains(env!("CARGO_PKG_VERSION")),
        "{}",
        stdout(&output)
    );
}

#[test]
fn the_smoke_check_fails_where_the_packed_binary_cannot_run() {
    let scratch = Scratch::empty();
    // The fixture cache is never written: the other platforms' tarballs are linked from it, or
    // copied where the scratch directory lies on another file system, and this machine's is
    // packed anew beside them.
    let name = format!("loft-{}", host());
    let out = scratch.0.join("out");
    fs::create_dir_all(&out).unwrap();
    for entry in fs::read_dir(assembled()).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().unwrap() != format!("{name}.tgz").as_str() {
            let to = out.join(path.file_name().unwrap());
            fs::hard_link(&path, &to)
                .or_else(|_| fs::copy(&path, &to).map(drop))
                .unwrap();
        }
    }
    let staged = scratch.0.join("repack");
    fs::create_dir_all(&staged).unwrap();
    fs::rename(
        unpacked(&scratch, &assembled(), &name),
        staged.join("package"),
    )
    .unwrap();
    let binary = staged.join("package/bin/loft");
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o644)).unwrap();
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(out.join(format!("{name}.tgz")))
        .arg("-C")
        .arg(&staged)
        .arg("package")
        .output()
        .unwrap();
    assert_eq!(packed.status.code(), Some(0), "{}", stderr(&packed));
    let output = smoke(&out);
    assert_ne!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[test]
fn the_binary_reads_the_standard_input_given_to_the_launcher() {
    let scratch = Scratch::empty();
    // In place of `loft`, a binary that copies its standard input to its output and its error.
    let copies = scratch.0.join("copies");
    let script = "#!/bin/sh\ninput=$(cat)\nprintf '%s' \"$input\"\nprintf '%s' \"$input\" >&2\n";
    fs::write(&copies, script).unwrap();
    let project = project_from(&scratch, &assembled_with(&copies), true);
    let mut child = launcher(&project, &scratch.home(), None)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"a tree on standard input").unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "a tree on standard input");
    assert_eq!(stderr(&output), "a tree on standard input");
}

#[test]
fn npm_installs_the_platform_binary_executable() {
    let scratch = Scratch::empty();
    let out = assembled();
    let project = scratch.0.join("installed");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("package.json"),
        r#"{"name": "installed", "private": true}"#,
    )
    .unwrap();
    let platform = format!("loft-{}", host());
    let home = scratch.home();
    let mut npm = Command::new("npm");
    isolate(&mut npm, &home);
    let output = npm
        .args(["install", "--offline", "--no-audit", "--no-fund"])
        .arg(out.join(format!("{platform}.tgz")))
        .arg(out.join("loft.tgz"))
        .env("npm_config_cache", scratch.0.join("npm-cache"))
        .env("npm_config_userconfig", scratch.0.join("npmrc"))
        .env("npm_config_update_notifier", "false")
        .current_dir(&project)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let binary = project.join(format!("node_modules/@ask-loft/{platform}/bin/loft"));
    let mode = fs::metadata(&binary).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "{}: {mode:o}", binary.display());
    // npm ran the install script, which recorded the install for the user who ran npm.
    let records: Value =
        serde_json::from_slice(&fs::read(config_under(&home).join("install.json")).unwrap())
            .unwrap();
    assert_eq!(records["installs"][0]["way"], json!("npm"));
    let launched = launch(&project, &home, None, &["--version"]);
    assert_eq!(launched.status.code(), Some(0), "{}", stderr(&launched));
    assert!(
        stdout(&launched).contains(env!("CARGO_PKG_VERSION")),
        "{}",
        stdout(&launched)
    );
}

/// The names of the packages `package` depends on, in each field that lists dependencies.
fn dependencies(package: &Value) -> Vec<String> {
    let fields = [
        "dependencies",
        "optionalDependencies",
        "peerDependencies",
        "bundleDependencies",
        "bundledDependencies",
    ];
    let mut names = Vec::new();
    for field in fields {
        match &package[field] {
            Value::Null | Value::Bool(_) => {}
            Value::Object(listed) => names.extend(listed.keys().cloned()),
            Value::Array(listed) => names.extend(
                listed
                    .iter()
                    .map(|name| name.as_str().expect(field).to_owned()),
            ),
            other => panic!("{field}: {other}"),
        }
    }
    names
}

/// The quoted text at the start of `rest`, with a template's leading `${name}` replaced by the
/// text the script's `const name` holds; a module named by anything but a quote is refused.
fn quoted(script: &str, rest: &str) -> String {
    let rest = rest.trim_start();
    let quote = rest.chars().next().unwrap_or(' ');
    assert!(
        ['"', '\'', '`'].contains(&quote),
        "a module named by an expression: {rest}"
    );
    let text = rest[1..].split(quote).next().unwrap().to_owned();
    let Some(name) = text
        .strip_prefix("${")
        .and_then(|after| after.split('}').next())
    else {
        return text;
    };
    let definition = format!("const {name} = ");
    let (_, value) = script
        .split_once(&definition)
        .unwrap_or_else(|| panic!("no {definition}in the script"));
    text.replacen(&format!("${{{name}}}"), &quoted(script, value), 1)
}

/// The module each `require(…)`, `require.resolve(…)` and `import` in `script` names.
fn required(script: &str) -> Vec<String> {
    let mut modules = Vec::new();
    for call in ["require(", "require.resolve(", "import("] {
        for (at, _) in script.match_indices(call) {
            modules.push(quoted(script, &script[at + call.len()..]));
        }
    }
    for line in script.lines().map(str::trim_start) {
        let rest = if line.starts_with("import ") || line.starts_with("} from ") {
            line.rsplit_once("from ")
                .map_or(line.strip_prefix("import "), |(_, rest)| Some(rest))
        } else {
            None
        };
        modules.extend(rest.map(|rest| quoted(script, rest)));
    }
    modules
}

/// Whether `module`, required by the script at `script` in the package at `root`, is a built-in
/// of Node, a file of the package itself or a package of the `@ask-loft` scope.
fn within_reach(module: &str, script: &Path, root: &Path) -> bool {
    if module.starts_with("./") || module.starts_with("../") {
        let root = fs::canonicalize(root).unwrap();
        return fs::canonicalize(script.parent().unwrap().join(module))
            .is_ok_and(|target| target.starts_with(root));
    }
    module.starts_with("node:") || module.starts_with("@ask-loft/")
}

/// Every JavaScript file under `dir`.
fn scripts(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            scripts(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| ["js", "cjs", "mjs"].contains(&extension.to_str().unwrap()))
        {
            found.push(path);
        }
    }
}

#[test]
fn the_launcher_depends_on_no_package_outside_the_ask_loft_scope() {
    let scratch = Scratch::empty();
    let root = unpacked(&scratch, &assembled(), "loft");
    let package = manifest(&root);
    let names = dependencies(&package);
    assert!(
        !names.is_empty(),
        "the launcher lists its platform packages"
    );
    for name in names {
        assert!(name.starts_with("@ask-loft/"), "{name}");
    }
    let launcher = root.join(package["bin"]["loft"].as_str().unwrap());
    assert_eq!(
        fs::read(&launcher).unwrap(),
        fs::read(workspace().join("npm/loft/bin/loft.js")).unwrap(),
        "the packed launcher is npm/loft/bin/loft.js"
    );
    let mut found = Vec::new();
    scripts(&root, &mut found);
    assert!(found.contains(&launcher), "{found:?}");
    for script in found {
        let modules = required(&fs::read_to_string(&script).unwrap());
        assert!(
            !modules.is_empty(),
            "{}: requires nothing",
            script.display()
        );
        for module in modules {
            assert!(
                within_reach(&module, &script, &root),
                "{}: {module}",
                script.display()
            );
        }
    }
}
