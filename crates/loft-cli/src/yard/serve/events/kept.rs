//! What one session keeps in one branch's Yard Log, its activity, its token totals and its
//! consultation, as each event adds to them, and the text of each file that holds one.

use std::collections::BTreeMap;

use yardlog::Delegate;
use yardlog::session::adapter::Descriptor;
use yardlog::session::consult::{Consultation, Live};
use yardlog::session::totals::{Totals, Toward};
use yardlog_store::session::SessionFile;

use super::activity::Activity;
use super::consulted;
use crate::yard::session::event::Event;
use crate::yard::session::totals::{self, BEFORE};

/// What one session keeps in one branch's Yard Log.
#[derive(Default)]
pub(super) struct Kept {
    activity: Option<Activity>,
    activity_written: bool,
    totals: Option<Totals>,
    consultation: Option<Consultation>,
}

/// What one session keeps, by the tree and branch of each Yard Log it keeps it in. Boxed: a
/// map's leaf holds eleven slots, mostly empty for the one Yard Log a session usually keeps in.
pub(super) type ByLog = BTreeMap<(String, String), Box<Kept>>;

/// What is known of a session as an event of it is kept: the last descriptor it posted, and the
/// launch of its main agent, where that is a T3 delegate.
#[derive(Clone, Copy, Default)]
pub(super) struct Known<'a> {
    pub(super) adapter: Option<&'a Descriptor>,
    pub(super) delegate: Option<&'a Delegate>,
}

impl Kept {
    /// Keeps what `event` adds, with what is `known` of its session and its session's estimate state
    /// `live`; gives the files whose text changed. Their text is left to
    /// [`Kept::texts`], so that a replay renders none.
    pub(super) fn apply(
        &mut self,
        event: &Event,
        toward: Toward<'_>,
        known: Known<'_>,
        live: &mut Live,
    ) -> Vec<SessionFile> {
        let stage = toward.stage;
        let mut changed = Vec::new();
        let totals = self
            .totals
            .get_or_insert_with(|| Totals::new(&event.session));
        let named = known.delegate.is_some_and(|known| totals.launched(known));
        if totals::count(totals, event, toward) || named {
            changed.push(SessionFile::Tokens);
        }
        // What the session spent before is counted, and is no event of its activity or
        // consultation.
        if event.kind == BEFORE {
            return changed;
        }
        let activity = self
            .activity
            .get_or_insert_with(|| Activity::new(&event.session));
        if activity.apply(event, stage, known) {
            self.activity_written = true;
            changed.push(SessionFile::Activity);
        }
        let consultation = self
            .consultation
            .get_or_insert_with(|| Consultation::new(&event.session, &event.host));
        let named = known
            .delegate
            .is_some_and(|known| consultation.launched(known));
        if consulted::count(consultation, live, event, stage, known.adapter) || named {
            changed.push(SessionFile::Consultation);
        }
        changed
    }

    /// The text of each of `files` that is written.
    pub(super) fn texts(
        &self,
        files: impl IntoIterator<Item = SessionFile>,
    ) -> Vec<(SessionFile, String)> {
        let text = |file| match file {
            SessionFile::Activity => self
                .activity
                .as_ref()
                .filter(|_| self.activity_written)
                .map(Activity::text),
            SessionFile::Tokens => self
                .totals
                .as_ref()
                .filter(|totals| totals.counted())
                .map(Totals::text),
            SessionFile::Consultation => self
                .consultation
                .as_ref()
                .filter(|consultation| consultation.counted())
                .map(Consultation::text),
        };
        files
            .into_iter()
            .filter_map(|file| Some((file, text(file)?)))
            .collect()
    }
}
