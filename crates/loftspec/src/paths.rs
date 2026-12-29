//! The paths of a `spec/` tree: a path under `spec/`, the names of the files the Format fixes,
//! and what a file is from its path (F-6).

use std::fmt;

/// A path under `spec/`, with `/` between its parts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpecPath(String);

impl SpecPath {
    #[must_use]
    pub fn new(path: &str) -> Self {
        Self(path.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The parts of the path.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }
}

impl fmt::Display for SpecPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "spec/{}", self.0)
    }
}

pub const MANIFEST: &str = "loftspec.yaml";
pub const LABELS: &str = "labels.yaml";
pub const TAGS: &str = "tags.yaml";
pub const CATEGORIES: &str = "categories.yaml";
pub const TERMS: &str = "terms.yaml";
pub const LINT: &str = "lint.yaml";
pub const MONITORING: &str = "berth.yaml";

/// What a file is, from its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Manifest,
    Labels,
    Tags,
    Categories,
    Terms,
    Lint,
    Monitoring,
    Product {
        product: String,
    },
    Feature {
        product: String,
        group: String,
        feature: String,
    },
    Component {
        slug: String,
    },
    Interface {
        slug: String,
    },
    Decision {
        slug: String,
    },
    /// A copy of another document's Interface, which the tree keeps as its bytes: only
    /// `loft interface` writes it.
    Copy {
        handle: String,
        slug: String,
    },
}

impl Role {
    /// The role of a path, or none for a path the Format does not name (AC-93).
    #[must_use]
    pub fn of(path: &SpecPath) -> Option<Self> {
        let parts: Vec<&str> = path.parts().collect();
        let stem = |name: &str| name.strip_suffix(".yaml").map(str::to_owned);
        Some(match parts.as_slice() {
            [MANIFEST] => Self::Manifest,
            [LABELS] => Self::Labels,
            [TAGS] => Self::Tags,
            [CATEGORIES] => Self::Categories,
            [TERMS] => Self::Terms,
            [LINT] => Self::Lint,
            [MONITORING] => Self::Monitoring,
            ["products", product, "product.yaml"] => Self::Product {
                product: (*product).to_owned(),
            },
            ["products", product, group, feature] => Self::Feature {
                product: (*product).to_owned(),
                group: (*group).to_owned(),
                feature: stem(feature)?,
            },
            ["components", component] => Self::Component {
                slug: stem(component)?,
            },
            ["interfaces", interface] => Self::Interface {
                slug: stem(interface)?,
            },
            ["decisions", decision] => Self::Decision {
                slug: stem(decision)?,
            },
            ["documents", handle, interface] => Self::Copy {
                handle: (*handle).to_owned(),
                slug: stem(interface)?,
            },
            _ => return None,
        })
    }

    /// The path of a file of this role: the inverse of [`Role::of`].
    #[must_use]
    pub fn path(&self) -> SpecPath {
        SpecPath::new(&match self {
            Self::Manifest => MANIFEST.to_owned(),
            Self::Labels => LABELS.to_owned(),
            Self::Tags => TAGS.to_owned(),
            Self::Categories => CATEGORIES.to_owned(),
            Self::Terms => TERMS.to_owned(),
            Self::Lint => LINT.to_owned(),
            Self::Monitoring => MONITORING.to_owned(),
            Self::Product { product } => format!("products/{product}/product.yaml"),
            Self::Feature {
                product,
                group,
                feature,
            } => format!("products/{product}/{group}/{feature}.yaml"),
            Self::Component { slug } => format!("components/{slug}.yaml"),
            Self::Interface { slug } => format!("interfaces/{slug}.yaml"),
            Self::Decision { slug } => format!("decisions/{slug}.yaml"),
            Self::Copy { handle, slug } => format!("documents/{handle}/{slug}.yaml"),
        })
    }

    /// The file or directory name the file's record's slug must equal (RQ-211).
    #[must_use]
    pub fn slug(&self) -> Option<&str> {
        match self {
            Self::Product { product } => Some(product),
            Self::Feature { feature, .. } => Some(feature),
            Self::Component { slug } | Self::Interface { slug } | Self::Decision { slug } => {
                Some(slug)
            }
            _ => None,
        }
    }

    /// Whether the writer writes a file of this role from the document: a file of records, or a
    /// copy. The document holds no other file that the tree keeps as its bytes.
    #[must_use]
    pub const fn is_written(&self) -> bool {
        !self.is_bytes() || matches!(self, Self::Copy { .. })
    }

    /// Whether the tree keeps the file as its bytes: the lint configuration, the monitoring
    /// declaration and each copy.
    #[must_use]
    pub const fn is_bytes(&self) -> bool {
        match self {
            Self::Lint | Self::Monitoring | Self::Copy { .. } => true,
            Self::Manifest
            | Self::Labels
            | Self::Tags
            | Self::Categories
            | Self::Terms
            | Self::Product { .. }
            | Self::Feature { .. }
            | Self::Component { .. }
            | Self::Interface { .. }
            | Self::Decision { .. } => false,
        }
    }

    /// Whether the file holds a sequence of records rather than one.
    pub(crate) const fn is_registry(&self) -> bool {
        matches!(self, Self::Tags | Self::Categories | Self::Terms)
    }
}
