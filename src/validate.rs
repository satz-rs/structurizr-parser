//! Resolve identifiers and select views in declaration order.
use crate::model::{Direction, Element, Kind, View, Workspace};
use crate::{Document, Problem, Span, Statement as Line, Word};
use std::collections::BTreeMap;

/// Inclusive ceilings for the resolved model. Defaults impose no count limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Total number of elements, including nested elements.
    pub max_elements: usize,
    /// Number of relationships, including those implied by containment.
    pub max_relationships: usize,
    /// Number of declared views across all levels.
    pub max_views: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_elements: usize::MAX,
            max_relationships: usize::MAX,
            max_views: usize::MAX,
        }
    }
}

type Result<T> = std::result::Result<T, Problem>;

impl Line {
    fn fail<T>(&self, message: impl Into<String>) -> Result<T> {
        Err(Problem::at(self.span, message))
    }
    /// Up to `max` arguments after the first `skip` words.
    fn arguments(&self, skip: usize, max: usize) -> Result<impl Iterator<Item = &str>> {
        let rest = &self.words[skip..];
        if rest.len() > max {
            return Err(Problem::at(
                self.words[skip + max].span,
                "this statement has too many values; put text with spaces in quotes",
            ));
        }
        Ok(rest.iter().map(|word| word.text.as_str()))
    }

    fn no_block(&self) -> Result<()> {
        if self.opens {
            return self.fail("a `{` block is not supported on this statement");
        }
        Ok(())
    }
}

/// Keeps a stray word from filling an error message.
fn shown(text: &str) -> String {
    let mut out: String = text.chars().take(40).collect();
    if out.len() < text.len() {
        out.push('…');
    }
    format!("`{out}`")
}

#[derive(Default)]
struct Validator {
    limits: Limits,
    workspace: Workspace,
    names: BTreeMap<String, usize>,
}

/// Validate in source order. The subset requires identifiers to be declared before use.
///
/// Identifiers are case-insensitive ASCII letters, digits, underscores and
/// hyphens. Their scope is the whole workspace. An element without an explicit
/// identifier has a generated key, but cannot be referenced by that key in DSL.
///
/// # Errors
///
/// Returns a [`Problem`] for invalid containment, duplicate declarations,
/// unresolved references, invalid views or unsupported statements. The
/// example below locates an unknown target in the original text.
///
/// ```
/// use structurizr_parser::{parse, validate};
///
/// let source = "workspace {\nmodel {\nu = person User\nu -> missing\n}\n}";
/// let document = parse(source)?;
/// let problem = validate(&document).expect_err("missing was never declared");
/// assert_eq!((problem.line, problem.column), (4, 6));
/// assert!(source[problem.offset..].starts_with("missing"));
/// # Ok::<(), structurizr_parser::Problem>(())
/// ```
pub fn validate(document: &Document) -> Result<Workspace> {
    validate_with_limits(document, Limits::default())
}

/// Resolve the workspace with inclusive limits on the resulting collections.
///
/// The defaults leave all three counts unrestricted. Set only the fields
/// your application needs. Limit input bytes separately before parsing
/// untrusted text, since the syntax tree already exists at this point.
///
/// ```
/// use structurizr_parser::{parse, validate_with_limits, Limits};
///
/// let document = parse("workspace {\nmodel {\nperson A\nperson B\n}\n}")?;
/// let limits = Limits { max_elements: 1, ..Limits::default() };
/// let problem = validate_with_limits(&document, limits).expect_err("second person");
/// assert_eq!(problem.line, 4);
/// # Ok::<(), structurizr_parser::Problem>(())
/// ```
///
/// # Errors
///
/// Returns the same errors as [`validate`], plus a [`Problem`] at the first
/// declaration that exceeds a limit. A single arrow can add several
/// relationships through containment.
pub fn validate_with_limits(document: &Document, limits: Limits) -> Result<Workspace> {
    let mut validator = Validator {
        limits,
        ..Validator::default()
    };
    let Some(first) = document.statements.first() else {
        return Err(Problem::at(
            Span {
                line: 1,
                column: 1,
                start: 0,
                end: 0,
            },
            "start with `workspace {`",
        ));
    };
    validator.document(first)?;
    if let Some(extra) = document.statements.get(1) {
        return extra.fail("nothing may follow the end of the workspace");
    }
    Ok(validator.workspace)
}

fn check(line: &Line) -> Result<()> {
    if line.words.is_empty() {
        return line.fail("expected a statement");
    }
    if line.keyword().starts_with('!') {
        return line.fail(format!("{} is not supported: this reader never reads other files, runs scripts or loads addresses", shown(&line.words[0].text)));
    }
    Ok(())
}

impl Validator {
    fn document(&mut self, first: &Line) -> Result<()> {
        check(first)?;
        if first.keyword() != "workspace" || !first.opens {
            return first.fail("start with `workspace {`");
        }
        if first
            .words
            .get(1)
            .is_some_and(|w| !w.quoted && w.text.eq_ignore_ascii_case("extends"))
        {
            return first.fail(
                "`workspace extends` is not supported: this reader never loads another workspace",
            );
        }
        let mut header = first.arguments(1, 2)?;
        self.workspace.name = header.next().unwrap_or_default().to_owned();
        let (mut model, mut default) = (false, None);
        let mut views = false;
        for line in &first.children {
            check(line)?;
            match line.keyword().as_str() {
                "name" => self.workspace.name = one(line)?,
                "description" => drop(one(line)?),
                "model" if line.opens && !model => {
                    let _ = line.arguments(1, 0)?;
                    model = true;
                    self.elements(line, None)?;
                }
                "views" if line.opens && model && !views => {
                    let _ = line.arguments(1, 0)?;
                    views = true;
                    self.views(line, &mut default)?;
                }
                "model" | "views" => {
                    return line.fail(
                        "use one `model {` block, optionally followed by one `views {` block",
                    );
                }
                _ => {
                    return unsupported(line, "`name`, `description`, `model` and `views`");
                }
            }
        }
        if !model {
            return first.fail("add a model block to the workspace");
        }
        self.workspace.default_view =
            default.or_else(|| (!self.workspace.views.is_empty()).then_some(0));
        Ok(())
    }

    fn find(&self, word: &Word) -> Result<usize> {
        match self.names.get(&word.text.to_ascii_lowercase()) {
            Some(&element) => Ok(element),
            None => Err(Problem::at(
                word.span,
                format!(
                    "{} is not an identifier defined above this line",
                    shown(&word.text)
                ),
            )),
        }
    }

    /// The model block, or the block of one element.
    fn elements(&mut self, opening: &Line, parent: Option<usize>) -> Result<()> {
        for line in &opening.children {
            check(line)?;
            let arrow = line
                .words
                .iter()
                .take(2)
                .position(|w| !w.quoted && w.text == "->");
            match (arrow, parent) {
                (Some(1), _) => {
                    let from = self.find(&line.words[0])?;
                    self.relationship(line, from, 2)?;
                    continue;
                }
                (Some(_), Some(from)) => {
                    self.relationship(line, from, 1)?;
                    continue;
                }
                (Some(_), None) => {
                    return line.fail("name the element before `->`");
                }
                (None, _) => {}
            }
            let named = line
                .words
                .get(1)
                .is_some_and(|w| !w.quoted && w.text == "=");
            let skip = if named { 2 } else { 0 };
            let keyword = match line.words.get(skip) {
                Some(word) if !word.quoted => word.text.to_ascii_lowercase(),
                _ => String::new(),
            };
            let kind = match keyword.as_str() {
                "person" => Kind::Person,
                "softwaresystem" => Kind::System,
                "container" => Kind::Container,
                "component" => Kind::Component,
                "description" | "technology" if !named => {
                    let Some(parent) = parent else {
                        return unsupported(line, "people, software systems and relationships");
                    };
                    let text = one(line)?;
                    let element = &mut self.workspace.elements[parent];
                    if keyword == "description" {
                        element.description = text;
                    } else if matches!(element.kind, Kind::Container | Kind::Component) {
                        element.technology = text;
                    } else {
                        return line.fail("only containers and components have a `technology`");
                    }
                    continue;
                }
                // Tags only select styles, which this reader does not read.
                "tags" if !named => {
                    line.no_block()?;
                    continue;
                }
                _ => {
                    return unsupported(
                        line,
                        "`person`, `softwareSystem`, `container`, `component`, `description`, `technology`, `tags` and `->`",
                    );
                }
            };
            self.element(line, kind, parent, skip)?;
        }
        Ok(())
    }

    fn element(
        &mut self,
        line: &Line,
        kind: Kind,
        parent: Option<usize>,
        skip: usize,
    ) -> Result<()> {
        let expected = match kind {
            Kind::Person | Kind::System => None,
            Kind::Container => Some(Kind::System),
            Kind::Component => Some(Kind::Container),
        };
        if parent.map(|p| self.workspace.elements[p].kind) != expected {
            return line.fail(match kind {
                Kind::Container => "a `container` belongs inside a `softwareSystem` block",
                Kind::Component => "a `component` belongs inside a `container` block",
                _ => "people and software systems belong directly inside `model`",
            });
        }
        let technical = expected.is_some();
        let mut values = line.arguments(skip + 1, if technical { 4 } else { 3 })?;
        let name = values.next().unwrap_or_default();
        if name.trim().is_empty() {
            return line.fail("give this element a name");
        }
        if self
            .workspace
            .elements
            .iter()
            .any(|e| e.parent == parent && e.name.eq_ignore_ascii_case(name))
        {
            return line.fail(format!("{} is already defined here", shown(name)));
        }
        let index = self.workspace.elements.len();
        let limit = self.limits.max_elements;
        if index >= limit {
            return line.fail(format!("a workspace may have {limit} elements"));
        }
        let key = if skip == 2 {
            let identifier = &line.words[0];
            let valid = !identifier.quoted
                && identifier
                    .text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
            if !valid {
                return line.fail("an identifier may only use letters, digits, `_` and `-`");
            }
            // Identifiers ignore case, so the key does too.
            let key = identifier.text.to_ascii_lowercase();
            if self.names.insert(key.clone(), index).is_some() {
                return line.fail(format!("{} is already an identifier", shown(&key)));
            }
            key
        } else {
            // A `/` can never appear in an identifier, so the two never clash.
            let path = parent.map_or("", |p| self.workspace.elements[p].key.as_str());
            format!("{path}/{name}")
        };
        self.workspace.elements.push(Element {
            key,
            kind,
            name: name.to_owned(),
            description: values.next().unwrap_or_default().to_owned(),
            technology: if technical {
                values.next().unwrap_or_default().to_owned()
            } else {
                String::new()
            },
            parent,
        });
        if line.opens {
            self.elements(line, Some(index))?;
        }
        Ok(())
    }

    fn relationship(&mut self, line: &Line, from: usize, at: usize) -> Result<()> {
        line.no_block()?;
        let mut values = line.arguments(at, 4)?;
        let Some(_target) = values.next() else {
            return line.fail("name the element after `->`");
        };
        let to = self.find(&line.words[at])?;
        let nested = self.workspace.lineage(from).any(|e| e == to)
            || self.workspace.lineage(to).any(|e| e == from);
        if nested {
            return line.fail("an element cannot have a relationship with itself or its own parts");
        }
        let description = values.next().unwrap_or_default();
        let technology = values.next().unwrap_or_default();
        if self
            .workspace
            .relationships
            .iter()
            .any(|r| r.from == from && r.to == to && r.description == description)
        {
            return line.fail("this relationship is already defined, directly or by its parts");
        }
        self.workspace.relate(from, to, description, technology);
        let limit = self.limits.max_relationships;
        if self.workspace.relationships.len() > limit {
            return line.fail(format!(
                "a workspace may have {limit} relationships, counting implied ones"
            ));
        }
        Ok(())
    }

    fn views(&mut self, opening: &Line, default: &mut Option<usize>) -> Result<()> {
        for line in &opening.children {
            check(line)?;
            let (level, scope) = match line.keyword().as_str() {
                "systemcontext" => (Kind::System, Kind::System),
                "container" => (Kind::Container, Kind::System),
                "component" => (Kind::Component, Kind::Container),
                "styles" | "theme" | "themes" => {
                    return line.fail(format!(
                        "{} is not supported in a views block",
                        shown(&line.words[0].text)
                    ));
                }
                _ => {
                    return unsupported(line, "`systemContext`, `container` and `component` views");
                }
            };
            if !line.opens {
                return line.fail("open the view with `{` and add `include *`");
            }
            let limit = self.limits.max_views;
            if self.workspace.views.len() >= limit {
                return line.fail(format!("a workspace may have {limit} views"));
            }
            let mut values = line.arguments(1, 3)?;
            let Some(_name) = values.next() else {
                return line.fail("say which element this view shows");
            };
            let element = self.find(&line.words[1])?;
            if self.workspace.elements[element].kind != scope {
                return line.fail(format!(
                    "this view needs a {}",
                    scope.label().to_ascii_lowercase()
                ));
            }
            let label = match level {
                Kind::System => "System context",
                Kind::Container => "Containers",
                _ => "Components",
            };
            let mut view = View {
                key: values.next().map(str::to_owned).unwrap_or_else(|| {
                    format!(
                        "{}-{}",
                        line.keyword(),
                        self.workspace.elements[element].key
                    )
                }),
                level,
                scope: element,
                title: format!("{label}: {}", self.workspace.elements[element].name),
                direction: Direction::TopBottom,
                elements: vec![],
                relationships: vec![],
            };
            let valid = !view.key.is_empty()
                && view
                    .key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
            if !valid {
                return line.fail("a view key may only use letters, digits, `_` and `-`");
            }
            if self.workspace.views.iter().any(|v| v.key == view.key) {
                return line.fail(format!("{} is already a view key", shown(&view.key)));
            }
            if self.view(line, &mut view)? && default.replace(self.workspace.views.len()).is_some()
            {
                return line.fail("only one view can be the `default`");
            }
            self.workspace.views.push(view);
        }
        Ok(())
    }

    /// Reads a view block. Returns whether it is the default view.
    fn view(&mut self, opening: &Line, view: &mut View) -> Result<bool> {
        let mut default = false;
        for line in &opening.children {
            check(line)?;
            line.no_block()?;
            match line.keyword().as_str() {
                "include" => {
                    for name in &line.words[1..] {
                        if name.text == "*" {
                            self.include_all(view);
                        } else {
                            let element = self.find(name)?;
                            self.include(line, view, element)?;
                        }
                    }
                }
                "exclude" => {
                    for name in &line.words[1..] {
                        let element = self.find(name)?;
                        view.elements.retain(|&e| e != element);
                    }
                }
                "autolayout" => {
                    let mut values = line.arguments(1, 3)?;
                    view.direction = match values.next().map(|v| v.to_ascii_lowercase()).as_deref()
                    {
                        None | Some("tb") => Direction::TopBottom,
                        Some("bt") => Direction::BottomTop,
                        Some("lr") => Direction::LeftRight,
                        Some("rl") => Direction::RightLeft,
                        _ => return line.fail("`autoLayout` takes `tb`, `bt`, `lr` or `rl`"),
                    };
                }
                "title" => view.title = one(line)?,
                "description" => drop(one(line)?),
                "default" => {
                    let _ = line.arguments(1, 0)?;
                    default = true;
                }
                _ => {
                    return unsupported(
                        line,
                        "`include`, `exclude`, `autoLayout`, `title`, `description` and `default` in a view",
                    );
                }
            }
        }
        if view.elements.is_empty() {
            return opening.fail("this view is empty; add `include *`");
        }
        // Model order, so the order of `include` lines cannot move the picture.
        view.elements.sort_unstable();
        view.relationships = (0..self.workspace.relationships.len())
            .filter(|&r| {
                let r = &self.workspace.relationships[r];
                view.elements.contains(&r.from) && view.elements.contains(&r.to)
            })
            .collect();
        Ok(default)
    }

    /// `include *`: the parts of the scope, and what they talk to directly.
    fn include_all(&self, view: &mut View) {
        let w = &self.workspace;
        let core: Vec<_> = if view.level == Kind::System {
            vec![view.scope]
        } else {
            (0..w.elements.len())
                .filter(|&e| w.elements[e].parent == Some(view.scope))
                .collect()
        };
        for e in 0..w.elements.len() {
            let near = core.iter().any(|&c| w.related(c, e) || w.related(e, c));
            if (core.contains(&e) || near && self.fits(view, e)) && !view.elements.contains(&e) {
                view.elements.push(e);
            }
        }
    }

    /// Whether an element may stand in a view: not deeper than the view goes,
    /// not a container of the scope, and not a part or whole of one shown. A
    /// part of another system gives way to that system.
    fn fits(&self, view: &View, element: usize) -> bool {
        let w = &self.workspace;
        let e = &w.elements[element];
        let depth = match e.kind {
            Kind::Person | Kind::System => true,
            Kind::Container => {
                view.level == Kind::Container && e.parent == Some(view.scope)
                    || view.level == Kind::Component && e.parent == w.elements[view.scope].parent
            }
            Kind::Component => view.level == Kind::Component && e.parent == Some(view.scope),
        };
        depth && (view.level == Kind::System || !w.lineage(view.scope).any(|s| s == element))
    }

    fn include(&self, line: &Line, view: &mut View, element: usize) -> Result<()> {
        if !self.fits(view, element) {
            return line.fail(format!(
                "{} cannot appear in this view",
                shown(&self.workspace.elements[element].name)
            ));
        }
        if !view.elements.contains(&element) {
            view.elements.push(element);
        }
        Ok(())
    }
}

fn one(line: &Line) -> Result<String> {
    line.no_block()?;
    match line.arguments(1, 1)?.next() {
        Some(text) => Ok(text.to_owned()),
        None => line.fail("this statement needs a value"),
    }
}

fn unsupported<T>(line: &Line, supported: &str) -> Result<T> {
    line.fail(format!(
        "{} is not supported here; this reader reads {supported}",
        shown(&line.words[0].text)
    ))
}
