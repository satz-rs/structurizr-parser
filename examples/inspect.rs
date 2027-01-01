//! Run with cargo run --example inspect in the standalone parser crate.
use std::io::{self, Write};
use structurizr_parser::{parse, validate};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = r#"workspace {
    model {
        reader = person "Reader"
        library = softwareSystem "Library"
        reader -> library "Looks up books"
    }
    views {
        systemContext library {
            include *
        }
    }
}"#;
    let document = parse(source)?;
    let mut out = io::stdout().lock();
    for statement in &document.statements {
        writeln!(
            out,
            "{} starts on line {}",
            statement.keyword(),
            statement.span.line
        )?;
    }
    let model = validate(&document)?;
    writeln!(
        out,
        "{} elements in {} views",
        model.elements.len(),
        model.views.len()
    )?;
    // Inspect syntax before requiring that the identifiers resolve.
    let unresolved = parse(&source.replace("reader -> library", "reader -> missing"))?;
    let error = validate(&unresolved).expect_err("missing identifier");
    writeln!(out, "{error}")?;
    Ok(())
}
