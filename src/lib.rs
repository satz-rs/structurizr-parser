//! Read a subset of the Structurizr DSL in two steps.
//!
//! [`parse`] preserves statement order, spelling and source locations.
//! [`validate`] resolves references and builds a [`model::Workspace`].
//! A workspace may describe a model without declaring any views.
//!
//! ```
//! use structurizr_parser::{parse, validate};
//!
//! let source = r#"workspace {
//!     model {
//!         user = person "Reader"
//!         docs = softwareSystem "Handbook"
//!         user -> docs "Reads"
//!     }
//! }"#;
//! let document = parse(source)?;
//! let workspace = validate(&document)?;
//! let link = &workspace.relationships[0];
//! assert_eq!(workspace.elements[link.to].name, "Handbook");
//! assert!(workspace.views.is_empty());
//! assert_eq!(workspace.default_view, None);
//! # Ok::<(), structurizr_parser::Problem>(())
//! ```
//!
//! For untrusted inputs, bound the input size before parsing and use
//! [`validate_with_limits`] to restrict the size of the resolved model.

mod ast;
pub mod model;
mod parse;
mod validate;
pub use ast::*;
pub use parse::parse;
pub use validate::{Limits, validate, validate_with_limits};
