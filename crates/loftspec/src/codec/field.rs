//! The name of every field of the text form, used by the schema tables and at every call site,
//! so a field is spelled once.

pub const AGGREGATION: &str = "aggregation";
pub const ALGORITHM: &str = "algorithm";
pub const ALIASES: &str = "aliases";
pub const ASSESSMENTS: &str = "assessments";
pub const AUTHORED_STATE_ID: &str = "authoredStateId";
pub const BAND: &str = "band";
pub const BASE: &str = "base";
pub const BINDINGS: &str = "bindings";
pub const BODY: &str = "body";
pub const BOUNDARY: &str = "boundary";
pub const CATEGORY: &str = "category";
pub const COMPONENTS: &str = "components";
pub const CONFLICTS: &str = "conflicts";
pub const CONNECTED: &str = "connected";
pub const CONSEQUENCES: &str = "consequences";
pub const CONSERVATION_KIND: &str = "conservationKind";
pub const CONSTRAINTS: &str = "constraints";
pub const CONSTRAINT_BINDING: &str = "constraintBinding";
pub const CONTENT_ADDRESS: &str = "contentAddress";
pub const CONTEXT: &str = "context";
pub const COUNTERS: &str = "counters";
pub const CRITERIA: &str = "criteria";
pub const DEFINITION: &str = "definition";
pub const DEPARTED: &str = "departed";
pub const DERIVED_FROM: &str = "derivedFrom";
pub const DESCRIPTION: &str = "description";
pub const DOCUMENT: &str = "document";
pub const DOCUMENTS: &str = "documents";
pub const DOCUMENT_KEY: &str = "documentKey";
pub const DRIVER: &str = "driver";
pub const DRIVERS: &str = "drivers";
/// The pseudo-field that names a registry's list of entries, which the file holds at its top
/// as one sequence.
pub const ENTRIES: &str = "entries";
pub const ENVIRONMENT: &str = "environment";
pub const FEATURES: &str = "features";
pub const FEATURE_GROUPS: &str = "featureGroups";
pub const FIELD: &str = "field";
pub const FORM: &str = "form";
pub const FORMAT: &str = "format";
pub const FORMER_LABEL: &str = "formerLabel";
pub const IF: &str = "if";
pub const HANDLE: &str = "handle";
pub const INTERFACE: &str = "interface";
pub const INTERFACE_HASH: &str = "interfaceHash";
pub const KEY: &str = "key";
pub const LABELS: &str = "labels";
pub const KIND: &str = "kind";
pub const LABEL: &str = "label";
pub const LOWER: &str = "lower";
pub const MENTIONS: &str = "mentions";
pub const EXT: &str = "ext";
pub const METRIC: &str = "metric";
pub const NAME: &str = "name";
pub const NODE: &str = "node";
pub const OPTION: &str = "option";
pub const OPTIONS: &str = "options";
pub const OURS: &str = "ours";
pub const OUTCOME: &str = "outcome";
/// The pseudo-field a conflict over the parent that a record was moved to names.
pub const PARENT: &str = "parent";
/// The pseudo-field a conflict over a record's place in its list names (AC-861).
pub const POSITION: &str = "position";
pub const PRODUCTS: &str = "products";
pub const PUBLISH_BRANCH: &str = "publishBranch";
pub const PUBLISHED_HISTORY: &str = "publishedHistory";
pub const PUBLISHED_STATE: &str = "publishedState";
pub const PUBLISH_SEQUENCE: &str = "publishSequence";
pub const QA_KIND: &str = "qaKind";
pub const QUALITY_ATTRIBUTES: &str = "qualityAttributes";
pub const QUALITY_TARGET: &str = "qualityTarget";
pub const RATING: &str = "rating";
pub const RATIONALE: &str = "rationale";
pub const REALIZES: &str = "realizes";
/// The pseudo-field a conflict over a record that one side deleted names.
pub const RECORD: &str = "record";
/// The pseudo-field a conflict over the kind that a side gave a record names.
pub const RECORD_KIND: &str = "recordKind";
pub const REMOTE: &str = "remote";
pub const STATE_ROOT: &str = "stateRoot";
pub const REQUIRED_VALUE: &str = "requiredValue";
pub const REQUIREMENTS: &str = "requirements";
pub const ROLE: &str = "role";
pub const SCENARIO: &str = "scenario";
pub const SCOPED_TO: &str = "scopedTo";
pub const PROVIDES: &str = "provides";
pub const REQUIRES: &str = "requires";
pub const SECTIONS: &str = "sections";
pub const SELECTED_OPTION: &str = "selectedOption";
pub const SHALL: &str = "shall";
pub const SLUG: &str = "slug";
pub const STATE: &str = "state";
pub const STATEMENT: &str = "statement";
pub const SUBJECT: &str = "subject";
pub const SUBJECTS: &str = "subjects";
pub const SUCCESSOR: &str = "successor";
pub const SYSTEM: &str = "system";
pub const TAGS: &str = "tags";
pub const TEXT: &str = "text";
pub const THEIRS: &str = "theirs";
pub const TITLE: &str = "title";
pub const UNIT: &str = "unit";
pub const UPPER: &str = "upper";
pub const VALUE: &str = "value";
pub const VERIFICATION_FATE: &str = "verificationFate";
pub const WHEN: &str = "when";
pub const WHERE: &str = "where";
pub const WHILE: &str = "while";
pub const WITHDRAWN: &str = "withdrawn";

/// The fields that may hold a reference into another document: a Component's `provides` and
/// `requires`, any record's `mentions` and a subject's `node`.
pub const CROSSING: [&str; 4] = [PROVIDES, REQUIRES, MENTIONS, NODE];
