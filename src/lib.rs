//! Read and validate a subset of the [Structurizr DSL](https://docs.structurizr.com/dsl).
//!
//! | If you need to… | Start with |
//! | --- | --- |
//! | Locate a declaration or underline a token in an editor | [`parse`] → [`Document`] → [`Statement`] → [`Word`] |
//! | Follow relationships and inspect C4 views | [`validate`] → [`model::Workspace`] |
//! | Cap the number of elements, relationships or views | [`validate_with_limits`] and [`Limits`] |
//! | Report a syntax or model error | [`Problem`] |
//!
//! # Follow a relationship across two views
//!
//! A reader opens a handbook through its web application. The model
//! declares one relationship. Containment implies a second relationship
//! to the handbook itself. The context view shows the system, while the
//! container view shows the application.
//!
//! ```
//! use structurizr_parser::{parse, validate};
//!
//! let source = r#"workspace {
//!     model {
//!         user = person "Reader"
//!         docs = softwareSystem "Handbook" {
//!             web = container "Web application"
//!         }
//!         user -> web "Reads"
//!     }
//!     views {
//!         systemContext docs Context {
//!             include *
//!             default
//!         }
//!         container docs Applications {
//!             include *
//!             autoLayout lr
//!         }
//!     }
//! }"#;
//! let workspace = validate(&parse(source)?)?;
//! assert_eq!(workspace.relationships.len(), 2);
//!
//! let start = workspace.default_view.expect("the example declares a default");
//! let context = &workspace.views[start];
//! let link = &workspace.relationships[context.relationships[0]];
//! assert_eq!(workspace.elements[link.to].name, "Handbook");
//!
//! let detail = workspace.inside(link.to).expect("a container view");
//! let link = &workspace.relationships[detail.relationships[0]];
//! assert_eq!(workspace.elements[link.to].name, "Web application");
//! # Ok::<(), structurizr_parser::Problem>(())
//! ```
//!
//! The example knows both views contain a relationship. For arbitrary
//! input, handle a missing [`model::Workspace::default_view`] and iterate
//! over [`model::View::relationships`]. A view may contain a single element
//! with no links.
//!
//! # What the parser retains
//!
//! A [`Document`] owns the decoded words and their positions. Keep the
//! original text to recover whitespace, comments or exact quoting.
//! Validation produces a separate, owned workspace. Drop the document
//! after validation if you only need the model.
//!
//! A workspace contains one model with people and software systems.
//! Systems contain containers, and containers contain components. An
//! optional views block selects elements from this hierarchy. See
//! [`model::View`] for the selection rules.
//!
//! This subset rejects includes, scripts, workspace extension, deployment
//! views and style definitions during validation. No file or network access
//! is needed. Rendering and page interaction belong to the caller.

mod ast;
pub mod model;
mod parse;
mod validate;
pub use ast::*;
pub use parse::parse;
pub use validate::{Limits, validate, validate_with_limits};
