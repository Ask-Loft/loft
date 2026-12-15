//! Published states for the remote's tests: the Reading List published once, then changed and
//! published again, each state as a remote holds it.

pub mod calls;
pub mod connected;
pub mod copies;
pub mod interfaces;
pub mod oauth;
pub mod others;
pub mod resources;
pub mod signed_in;

use std::collections::BTreeMap;
use std::process::Command;

use loftspec::change::publish;
use loftspec::change::publish::{Lock, Made, Publication, PublishedAt, ReadTree};
use loftspec::codec::Files;
use loftspec::paths::SpecPath;
use serde_json::Value;
use software_plant::http::{Answer, Request, Responder, Response};
use software_plant::remote::{Remote, StoredState, document_path};

use crate::common::{EPOCH, Scratch, reading_list, tree};

/// A document's published history: its key and each state, from publish sequence 1.
pub struct History {
    pub key: String,
    pub states: Vec<StoredState>,
}

/// `files` by their paths from the top of the tree, as the wire names them.
pub fn wire(files: &Files) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|(path, bytes)| {
            (
                format!("spec/{}", path.as_str()),
                String::from_utf8(bytes.clone()).unwrap(),
            )
        })
        .collect()
}

/// `files` from their paths on the wire.
pub fn spec(files: &BTreeMap<String, String>) -> Files {
    files
        .iter()
        .map(|(path, text)| {
            let under = path.strip_prefix("spec/").unwrap();
            (SpecPath::new(under), text.clone().into_bytes())
        })
        .collect()
}

/// `files` with one criterion added to the first Requirement that holds criteria, under
/// `key`, without a label.
pub fn with_criterion(files: &Files, key: &str) -> Files {
    let mut files = files.clone();
    let (path, text) = files
        .iter()
        .map(|(path, bytes)| (path.clone(), String::from_utf8(bytes.clone()).unwrap()))
        .find(|(_, text)| text.contains("    criteria:\n"))
        .expect("a Requirement with criteria");
    let added = format!("    criteria:\n      - key: {key}\n        name: \"A new criterion.\"\n");
    files.insert(
        path,
        text.replacen("    criteria:\n", &added, 1).into_bytes(),
    );
    files
}

/// The Reading List published `count` times, a criterion added before each publish after the
/// first, a minute apart from [`EPOCH`].
pub fn history(count: u64) -> History {
    let mut files = reading_list();
    let mut states = Vec::new();
    let mut previous = None;
    for sequence in 1..=count {
        if sequence > 1 {
            files = with_criterion(&files, &format!("01a18e30-0000-7000-8000-{sequence:012}"));
        }
        let (lock, published) = publish_at(&files, previous.as_ref(), EPOCH + 60 * sequence);
        files = published;
        states.push(stored(&lock, &files));
        previous = Some(lock);
    }
    let key = states[0].lock["documentKey"].as_str().unwrap().to_owned();
    History { key, states }
}

/// `files` published after `previous` at `seconds` past the Unix epoch: the publish's lock, and
/// `files` with the labels it gave.
pub fn publish_at(files: &Files, previous: Option<&Lock>, seconds: u64) -> (Lock, Files) {
    let tree = ReadTree::read(files).unwrap();
    let at = PublishedAt::from_unix_seconds(seconds).unwrap();
    let Publication::Published {
        lock,
        files: written,
        ..
    } = publish::publish(tree, None, previous, at, Made::NotAsRemote).unwrap()
    else {
        panic!("the change publishes");
    };
    let mut files = files.clone();
    files.extend(written);
    (lock, files)
}

/// The state `lock` names, whose files are `files`, as a remote holds it.
pub fn stored(lock: &Lock, files: &Files) -> StoredState {
    StoredState {
        lock: serde_json::from_slice::<Value>(&lock.to_bytes()).unwrap(),
        files: wire(files),
    }
}

/// The key of the decision `pull::DECISION`, which a test deletes.
pub const DECISION_KEY: &str = "00000000-0000-4000-8000-00000000008c";

/// Whether the binding of `key` in the text `labels` of `spec/labels.yaml` is marked departed.
pub fn departed(labels: &str, key: &str) -> bool {
    let binding = &labels[labels.find(key).expect("a binding of the key")..];
    binding[..binding.find("  - key:").unwrap_or(binding.len())].contains("departed: true")
}

/// A request `remote` received under the address of the document `key`: its method, its path
/// below that address, and whether it carried a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub method: String,
    pub path: String,
    pub token: bool,
}

/// Each request `remote` received under the address of the document `key`, in order.
pub fn sent_to(remote: &Remote, key: &str) -> Vec<Sent> {
    let document = document_path(key);
    remote
        .requests()
        .into_iter()
        .filter_map(|request| {
            Some(Sent {
                path: request.path.strip_prefix(&document)?.to_owned(),
                token: request.header("Authorization").is_some(),
                method: request.method,
            })
        })
        .collect()
}

/// A server's answer to every request: one response.
pub struct Always(pub Response);

impl Responder for Always {
    fn answer(&mut self, _: &Request) -> Answer {
        self.0.clone().into()
    }
}

/// The document key of the tree under `scratch`.
pub fn codec_key(scratch: &Scratch) -> String {
    loftspec::codec::read(&tree(&scratch.0))
        .unwrap()
        .id
        .key()
        .to_string()
}

/// The words every line on the visibility begins with.
pub const SAID: &str = "the remote serves this document";

/// The line said before the first publish of a document the remote serves to anyone.
pub const PUBLIC: &str = "the remote serves this document to anyone: anyone reads its published states without signing in";

/// The line said before the first publish of a document the remote serves to those it admits.
pub const PRIVATE: &str = "the remote serves this document privately: only those it admits read it";

/// `command` with no configuration directory on any platform: no home, no `XDG_CONFIG_HOME` and
/// no `APPDATA`.
pub fn homeless(command: &mut Command) -> &mut Command {
    for name in ["HOME", "USERPROFILE", "XDG_CONFIG_HOME", "APPDATA"] {
        command.env_remove(name);
    }
    command
}
