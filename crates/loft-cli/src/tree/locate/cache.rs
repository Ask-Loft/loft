//! Parse independent files ahead of the ordered reconciliation pass. Only the parse results
//! survive a worker's read. The reconciler reads the file itself for word and literal searches.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use loftspec::inspect::trace::{ParsedFile, TestFile, TestFiles, Trace};
use sha2::{Digest as _, Sha256};

use super::{Grammar, locate};

struct Cached {
    source: [u8; 32],
    parsed: Option<ParsedFile>,
}

struct Parsed<F, L> {
    files: F,
    locate: L,
    cache: RefCell<HashMap<String, Cached>>,
}

/// The test files, parsed once per unchanged source across acceptance and reporting.
pub fn parsed<F: TestFiles + Sync>(files: F, trace: &Trace) -> impl TestFiles + use<F> {
    let workers = thread::available_parallelism().map_or(1, usize::from);
    with_workers(files, trace, workers, locate)
}

pub(super) fn with_workers<F, L>(
    files: F,
    trace: &Trace,
    workers: usize,
    locate: L,
) -> impl TestFiles + use<F, L>
where
    F: TestFiles + Sync,
    L: Fn(&str, &str) -> Option<ParsedFile> + Sync,
{
    let paths: Vec<_> = trace
        .test_paths()
        .filter(|path| Grammar::of(path).is_some())
        .collect();
    let cache = prefetch(&files, &paths, workers.min(paths.len()), &locate);
    Parsed {
        files,
        locate,
        cache: RefCell::new(cache),
    }
}

fn prefetch(
    files: &(impl TestFiles + Sync),
    paths: &[&str],
    workers: usize,
    locate: &(impl Fn(&str, &str) -> Option<ParsedFile> + Sync),
) -> HashMap<String, Cached> {
    let mut cache = HashMap::new();
    if workers <= 1 {
        return cache;
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut results = Vec::new();
        while let Some(&path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
            if let TestFile::Text(text) = files.read(path) {
                results.push((
                    path.to_owned(),
                    Cached {
                        source: Sha256::digest(&text).into(),
                        parsed: locate(path, &text),
                    },
                ));
            }
        }
        results
    };
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 1..workers {
            // Canonical token traversal and script modifier chains recurse with syntax depth.
            let builder = thread::Builder::new().stack_size(8 * 1024 * 1024);
            let Ok(handle) = builder.spawn_scoped(scope, work) else {
                break; // The caller and any workers already started drain the same queue.
            };
            handles.push(handle);
        }
        cache.extend(work());
        for handle in handles {
            cache.extend(
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            );
        }
    });
    cache
}

impl<F: TestFiles, L: Fn(&str, &str) -> Option<ParsedFile>> TestFiles for Parsed<F, L> {
    fn read(&self, path: &str) -> TestFile {
        self.files.read(path)
    }

    fn tests(&self, path: &str, text: &str) -> Option<ParsedFile> {
        Grammar::of(path)?;
        let source = Sha256::digest(text).into();
        let mut cache = self.cache.borrow_mut();
        // The file may have changed since the worker read it or since acceptance.
        if let Some(hit) = cache.get(path)
            && hit.source == source
        {
            return hit.parsed.clone();
        }
        let parsed = (self.locate)(path, text);
        cache.insert(
            path.to_owned(),
            Cached {
                source,
                parsed: parsed.clone(),
            },
        );
        parsed
    }
}
