//! An Assembly's labels file, `labels.yaml` beside its root (the Feature "Label a shipped
//! Assembly"): read under the branch's lock, and written only by `loft publish`, through the same
//! journal as every other file of the folder. No write of Yard Log changes or removes it.

use loft_ports::journal::Changes;
use loft_ports::path::RelPath;
use yardlog::assembly::labels::Labels;
use yardlog::codec::labels::{LABELS, read_labels, write_labels};

use super::YardStore;
use crate::YardStoreError;

impl YardStore {
    /// The Assembly's labels, where its folder holds a labels file.
    ///
    /// # Errors
    ///
    /// The labels file does not read, an interrupted write cannot be finished, or the lock
    /// cannot be taken.
    pub fn labels(&self) -> Result<Option<Labels>, YardStoreError> {
        let _locked = self.locked()?;
        let Some(bytes) = self.folder.read(LABELS)? else {
            return Ok(None);
        };
        read_labels(&bytes)
            .map(Some)
            .map_err(|error| YardStoreError::Unreadable {
                folder: self.folder.rel().to_owned(),
                error,
            })
    }

    /// Writes `labels` as the Assembly's labels file, through the journal, and gives the file's
    /// path from the top of the worktree; none where the file already holds them.
    ///
    /// # Errors
    ///
    /// An interrupted write cannot be finished, the lock cannot be taken, or the file cannot be
    /// read or written.
    pub fn write_labels(&self, labels: &Labels) -> Result<Option<String>, YardStoreError> {
        let _locked = self.locked()?;
        let text = write_labels(labels);
        if self.folder.read(LABELS)?.as_deref() == Some(text.as_bytes()) {
            return Ok(None);
        }
        let path = format!("{}/{LABELS}", self.folder.rel());
        let mut changes = Changes::default();
        changes
            .write
            .insert(RelPath::new(path.clone()), text.into_bytes());
        self.journal().save(&changes)?;
        Ok(Some(path))
    }
}
