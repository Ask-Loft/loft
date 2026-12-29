//! The tree a publish or a verification reads: from its files, or as the writer writes it for a
//! document held in memory.

use std::borrow::Cow;

use crate::canonical::Digest;
use crate::codec::{self, Files, ReadError, Sites, companions, read_sited};
use crate::inspect::check::{Placed, hashed};
use crate::model::document::{Companions, Document};
use crate::model::hash::{Roots, StateView, state_root};

/// A tree read for a publish or a verification: its files, its document and where each of its
/// elements sits. Reading it first is what makes a read error come before every other answer.
pub struct ReadTree<'a> {
    pub(super) files: Cow<'a, Files>,
    pub(super) document: Document,
    pub(super) sites: Sites,
    /// The texts of the files the tree holds beside its document.
    pub(super) companions: Companions<&'a str>,
}

impl<'a> ReadTree<'a> {
    /// Reads a `spec/` tree.
    ///
    /// # Errors
    ///
    /// Every read error the tree holds.
    pub fn read(files: &'a Files) -> Result<Self, Vec<ReadError>> {
        let (document, sites) = read_sited(files)?;
        let companions = companions(files).map_err(|error| vec![error])?;
        Ok(Self {
            files: Cow::Borrowed(files),
            document,
            sites,
            companions,
        })
    }

    /// The tree of the files the writer writes for a document held in memory, with each text of
    /// `companions` in its file: the tree [`ReadTree::read`] reads from those files, its document
    /// in the order the reader reads it. A document whose records hold only what the strict
    /// reader accepts is read without parsing its files.
    ///
    /// # Errors
    ///
    /// Every read error those files hold, as [`ReadTree::read`] gives them.
    pub fn of_document(
        document: &Document,
        companions: Companions<&'a str>,
    ) -> Result<Self, Vec<ReadError>> {
        let (files, read) = codec::write_and_read(document, companions);
        let (document, sites) = read?;
        Ok(Self {
            files: Cow::Owned(files),
            document,
            sites,
            companions,
        })
    }

    /// The tree's document.
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// Where each of the tree's elements sits.
    #[must_use]
    pub const fn sites(&self) -> &Sites {
        &self.sites
    }

    /// The texts of the files the tree holds beside its document.
    #[must_use]
    pub const fn companions(&self) -> Companions<&'a str> {
        self.companions
    }

    /// The tree's roots and its state root under the highest state view, the one a publish
    /// records.
    ///
    /// # Errors
    ///
    /// The tree holds a merge conflict, or its references do not resolve, so it has no roots.
    pub fn roots(&self) -> Result<(Roots, Digest), Vec<Placed>> {
        let roots = hashed(&self.document, &self.sites)?.roots;
        let state = state_root(&self.document, &roots, StateView::HIGHEST, self.companions);
        Ok((roots, state))
    }
}
