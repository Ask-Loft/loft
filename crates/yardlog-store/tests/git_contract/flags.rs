//! The git contract of the booleans Yard Client reads of git's configuration, such as the
//! `loft.yard` that turns it on: real git in a scratch repository and the simulator scripted with
//! the same value must read each value alike, byte for byte, as `true`, `false` or git's error, and
//! give the store the same answer.

use software_plant::GitScenario;
use software_plant::real_git::{git, real_git};
use yardlog_store::git::{CONFIG_BOOL, YardGit};

use super::{answered_alike, committed};
use crate::common::{Scratch, simulated};

/// The name each value is set to.
const NAME: &str = "loft.yard";

/// Values git reads as true: its words for it in any case, and each number other than 0 as git
/// reads a number, in decimal, octal or hexadecimal, signed, with a unit or after a space.
const TRUE: [&str; 11] = [
    "true", "TRUE", "Yes", "on", "1", "-3", "+2", "010", "0x10", "1k", " 7",
];

/// Values git reads as false: its words for it in any case, 0 however git writes it, and the empty
/// value.
const FALSE: [&str; 9] = ["false", "False", "NO", "off", "0", "00", "-0", "0x0", ""];

/// Values git reads no boolean in: any other word, a word with a space around it, a number with a
/// fraction or a unit git does not know, and a number too large for git's integer.
const NEITHER: [&str; 6] = ["maybe", " true", "true ", "0.5", "1x", "3000000000"];

/// What git reads of [`NAME`] from `dir`, as the store asks it: the boolean, none where it is
/// unset, or git's error.
fn read(git: &YardGit, dir: &std::path::Path) -> Result<Option<bool>, String> {
    git.flag(dir, NAME).map_err(|error| error.to_string())
}

#[test]
fn the_simulator_reads_each_boolean_of_git_s_configuration_as_real_git_does() {
    let repository = Scratch::new();
    let repo = committed(&repository);
    let call: Vec<&str> = CONFIG_BOOL.into_iter().chain([NAME]).collect();
    let real = YardGit::from_command(real_git);
    let values = (TRUE.iter().map(|value| (*value, Some(true))))
        .chain(FALSE.iter().map(|value| (*value, Some(false))))
        .chain(NEITHER.iter().map(|value| (*value, None)));
    for (value, boolean) in values {
        git(&repo, &["config", "--local", NAME, value]);
        let scenario = GitScenario::clean_on("main").with_config(NAME, value);
        let replies = answered_alike(&repo, &scenario, std::slice::from_ref(&call));
        let expected = if let Some(boolean) = boolean {
            (Some(0), format!("{boolean}\n").into_bytes(), String::new())
        } else {
            let bad = format!("fatal: bad boolean config value '{value}' for '{NAME}'\n");
            (Some(128), Vec::new(), bad)
        };
        assert_eq!(replies, [expected], "{value:?}");
        let plant = Scratch::new();
        let store = read(&simulated(&scenario, &plant.0), &repo);
        assert_eq!(store, read(&real, &repo), "{value:?}");
    }
}

#[test]
fn a_name_git_s_configuration_does_not_set_is_no_boolean_for_both() {
    let repository = Scratch::new();
    let repo = committed(&repository);
    let call: Vec<&str> = CONFIG_BOOL.into_iter().chain([NAME]).collect();
    let scenario = GitScenario::clean_on("main");
    let replies = answered_alike(&repo, &scenario, &[call]);
    assert_eq!(replies, [(Some(1), Vec::new(), String::new())]);
    let plant = Scratch::new();
    let real = YardGit::from_command(real_git);
    assert_eq!(read(&real, &repo), Ok(None));
    assert_eq!(read(&simulated(&scenario, &plant.0), &repo), Ok(None));
}
