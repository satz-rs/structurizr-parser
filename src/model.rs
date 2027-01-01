//! Resolved elements, relationships and C4 views.
//!
//! Use a [`Workspace`] as the owner of all three collections. Indices in a
//! [`View`] refer to the full workspace, even if the view shows only a few
//! elements. Reordering those collections invalidates the indices.

/// An element’s role in the C4 hierarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A human actor.
    Person,
    /// A software system.
    System,
    /// An application or data store inside a system.
    Container,
    /// A component within a container.
    Component,
}

impl Kind {
    /// Human-readable name of this kind.
    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::System => "Software system",
            Self::Container => "Container",
            Self::Component => "Component",
        }
    }
}

/// A named entity in the model.
#[derive(Debug)]
pub struct Element {
    /// The explicit identifier in ASCII lowercase. Without an explicit identifier,
    /// the key appends `/name` to the parent's key, or uses `/name` at the root.
    pub key: String,
    /// Role in the hierarchy.
    pub kind: Kind,
    /// Display name.
    pub name: String,
    /// Description or an empty string.
    pub description: String,
    /// Technology or an empty string.
    pub technology: String,
    /// Index of the containing element, if any.
    pub parent: Option<usize>,
}

/// A directed relationship, explicit or implied by containment.
///
/// A link to a container also connects its source to the containing system
/// unless that connection already exists or would link an element to itself
/// or one of its own parts. Use the syntax tree to count only the arrows
/// written in the source.
#[derive(Debug)]
pub struct Relationship {
    /// `from->to`, then `#2`, `#3` for further ones between the same pair.
    pub key: String,
    /// Source index in the workspace elements.
    pub from: usize,
    /// Destination index in the workspace elements.
    pub to: usize,
    /// What the source does.
    pub description: String,
    /// Technology or protocol, when supplied.
    pub technology: String,
}

/// Preferred flow for automatic layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Top to bottom.
    TopBottom,
    /// Bottom to top.
    BottomTop,
    /// Left to right.
    LeftRight,
    /// Right to left.
    RightLeft,
}

/// An ordered selection of workspace elements and relationships.
///
/// | DSL view | Scope | Starting selection for `include *` |
/// | --- | --- | --- |
/// | `systemContext` | Software system | The system |
/// | `container` | Software system | Its containers |
/// | `component` | Container | Its components |
///
/// The wildcard also includes directly connected neighbors allowed at the
/// view's level. Named `include` and `exclude` statements run in source order.
/// A view must contain at least one element. The result follows model order
/// and keeps relationships only when both endpoints are visible.
///
/// `autoLayout` records a direction (`tb`, `bt`, `lr` or `rl`). The caller
/// chooses how to position the elements.
#[derive(Debug)]
pub struct View {
    /// Declared or generated view key.
    pub key: String,
    /// The kind of element the view shows inside its scope.
    pub level: Kind,
    /// Index of the system or container being described.
    pub scope: usize,
    /// Declared or generated title.
    pub title: String,
    /// Requested flow direction.
    pub direction: Direction,
    /// Indices into the workspace elements.
    pub elements: Vec<usize>,
    /// Indices into the workspace relationships.
    pub relationships: Vec<usize>,
}

/// A resolved model. All indices refer to vectors in this workspace.
#[derive(Debug, Default)]
pub struct Workspace {
    /// Workspace name, or an empty string if omitted.
    pub name: String,
    /// Elements in declaration order.
    pub elements: Vec<Element>,
    /// Direct and implied edges in resolution order.
    pub relationships: Vec<Relationship>,
    /// Declared views in source order. May be empty.
    pub views: Vec<View>,
    /// Index of the declared default or first view. Absent for a model without views.
    pub default_view: Option<usize>,
}

impl Workspace {
    /// The element and everything that contains it, innermost first.
    pub(crate) fn lineage(&self, element: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(element), |&e| self.elements[e].parent)
    }

    /// Adds a relationship and the ones it implies between containing
    /// elements, unless those already have one, as Structurizr does by default.
    pub(crate) fn relate(&mut self, from: usize, to: usize, description: &str, technology: &str) {
        self.add(from, to, description, technology);
        let (sources, targets): (Vec<_>, Vec<_>) =
            (self.lineage(from).collect(), self.lineage(to).collect());
        for &a in &sources {
            for &b in &targets {
                let nested = sources.contains(&b) || targets.contains(&a);
                if !nested && !self.related(a, b) {
                    self.add(a, b, description, technology);
                }
            }
        }
    }

    fn add(&mut self, from: usize, to: usize, description: &str, technology: &str) {
        let pair = |r: &&Relationship| r.from == from && r.to == to;
        let earlier = self.relationships.iter().filter(pair).count();
        let mut key = format!("{}->{}", self.elements[from].key, self.elements[to].key);
        if earlier > 0 {
            key.push_str(&format!("#{}", earlier + 1));
        }
        self.relationships.push(Relationship {
            key,
            from,
            to,
            description: description.to_owned(),
            technology: technology.to_owned(),
        });
    }

    /// Whether an explicit or implied relationship goes from `from` to `to`.
    /// This checks one hop, without following a chain of relationships.
    pub fn related(&self, from: usize, to: usize) -> bool {
        self.relationships
            .iter()
            .any(|r| r.from == from && r.to == to)
    }

    /// The first container or component view scoped to this element, in
    /// declaration order. Pass an element index, such as [`Relationship::to`].
    /// A system context view never counts as a drill-down destination.
    pub fn inside(&self, element: usize) -> Option<&View> {
        self.views
            .iter()
            .find(|v| v.scope == element && v.level != Kind::System)
    }
}
