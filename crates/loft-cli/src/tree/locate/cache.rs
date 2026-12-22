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
    if workers <= 1 {
        return HashMap::new();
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
        let starts = (1..workers).map(|n| {
            // Canonical token traversal and script modifier chains recurse with syntax depth.
            thread::Builder::new()
                .name(format!("locate-{n}"))
                .stack_size(8 * 1024 * 1024)
                .spawn_scoped(scope, work)
        });
        collect(starts, work)
    })
}

type Batch = Vec<(String, Cached)>;

fn collect<'scope>(
    starts: impl Iterator<Item = std::io::Result<thread::ScopedJoinHandle<'scope, Batch>>>,
    work: impl FnOnce() -> Batch,
) -> HashMap<String, Cached> {
    // On a failed start the caller and any workers already started drain the same queue.
    let handles: Vec<_> = starts.map_while(Result::ok).collect();
    let mut cache = HashMap::from_iter(work());
    for handle in handles {
        cache.extend(
            handle
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        );
    }
    cache
}

impl<F: TestFiles, L: Fn(&str, &str) -> Option<ParsedFile>> TestFiles for Parsed<F, L> {
    fn read(&self, path: &str) -> TestFile {
        self.files.read(path)
    }

    fn tests(&self, path: &str, text: &str) -> Option<ParsedFile> {
        Grammar::of(path)?;
        let source: [u8; 32] = Sha256::digest(text).into();
        let mut cache = self.cache.borrow_mut();
        // The file may have changed since the worker read it or since acceptance.
        if cache.get(path).is_none_or(|hit| hit.source != source) {
            let parsed = (self.locate)(path, text);
            cache.insert(path.to_owned(), Cached { source, parsed });
        }
        cache[path].parsed.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_start_leaves_the_rust_file_to_the_caller() {
        let starts = std::iter::once(Err(std::io::Error::other("no thread available")));
        let cache = collect(starts, || {
            let text = "fn first() {}";
            let entry = Cached {
                source: Sha256::digest(text).into(),
                parsed: locate("suite.rs", text),
            };
            vec![("suite.rs".to_owned(), entry)]
        });
        assert_eq!(
            cache["suite.rs"].parsed.as_ref().unwrap().tests[0].name,
            "first"
        );
    }

    #[test]
    #[should_panic(expected = "locator panicked")]
    fn a_worker_panic_reaches_the_caller() {
        thread::scope(|scope| {
            let worker = scope.spawn(|| panic!("locator panicked"));
            collect(std::iter::once(Ok(worker)), Vec::new);
        });
    }
}
