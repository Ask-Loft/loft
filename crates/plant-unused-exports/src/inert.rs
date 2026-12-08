//! The places in a source file where a reference does not make its item used: a `use` item, which
//! only names it, and an implementation block, which only implements the type it names.

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ItemImpl, ItemUse, Type};

/// A position in a file: its line and its column, both counted from 0, as the index counts them.
pub(crate) type Position = (u32, u32);

/// The places of one source file where a reference does not make its item used.
#[derive(Debug, Default)]
pub(crate) struct Inert {
    /// The span of each `use` item.
    uses: Vec<(Position, Position)>,
    /// The name of the type each implementation block implements, and the block's span.
    impls: Vec<(String, (Position, Position))>,
}

impl Inert {
    /// The places of the Rust source `text`; none where it does not parse.
    pub(crate) fn of(text: &str) -> Self {
        let mut inert = Self::default();
        if let Ok(file) = syn::parse_file(text) {
            inert.visit_file(&file);
        }
        inert
    }

    /// Whether a reference at `at` to the item named `name` does not make it used: it lies in a
    /// `use` item, or in an implementation block of a type named `name`.
    pub(crate) fn holds(&self, name: &str, at: Position) -> bool {
        self.uses.iter().any(|span| within(*span, at))
            || self
                .impls
                .iter()
                .any(|(implemented, span)| implemented == name && within(*span, at))
    }
}

impl Visit<'_> for Inert {
    fn visit_item_use(&mut self, item: &ItemUse) {
        self.uses.push(extent(item.span()));
    }

    fn visit_item_impl(&mut self, item: &ItemImpl) {
        if let Type::Path(path) = item.self_ty.as_ref()
            && let Some(last) = path.path.segments.last()
        {
            self.impls
                .push((last.ident.to_string(), extent(item.span())));
        }
        visit::visit_item_impl(self, item);
    }
}

/// The start and the end of `span`, with lines counted from 0.
fn extent(span: Span) -> (Position, Position) {
    let (start, end) = (span.start(), span.end());
    let position = |line: usize, column: usize| {
        (
            u32::try_from(line.saturating_sub(1)).unwrap_or(u32::MAX),
            u32::try_from(column).unwrap_or(u32::MAX),
        )
    };
    (
        position(start.line, start.column),
        position(end.line, end.column),
    )
}

/// Whether `at` lies within `span`, its start included and its end not.
pub(crate) fn within((start, end): (Position, Position), at: Position) -> bool {
    start <= at && at < end
}
