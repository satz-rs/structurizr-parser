//! Source ranges and syntax diagnostics.
use rstest::rstest;
use structurizr_parser::{StatementKind, parse};

#[test]
fn syntax_precedes_resolution() {
    let src = r#"workspace "Demo" {
    // -> hidden
    model {
        a -> b "Uses"
        /*
        }
        */
        a = person "Zoë \"雪\"" \
             "two lines"
        # ignored
        b = softwareSystem B
    }
    views {
        systemContext b {
            include * unknown
        }
    }
}"#;
    let doc = parse(src).expect("syntax");
    let body = &doc.statements[0].children;
    let model = &body[0].children;
    assert_eq!(model.len(), 3);
    assert_eq!(model[0].kind, StatementKind::Relationship);
    assert_eq!(model[1].kind, StatementKind::Declaration);
    let name = &model[1].words[3];
    assert!(name.quoted);
    assert_eq!(name.text, "Zoë \"雪\"");
    assert_eq!(&src[name.span.start..name.span.end], r#""Zoë \"雪\"""#);
    assert_eq!((name.span.line, name.span.column), (8, 20));
    assert_eq!(model[1].words[4].span.line, 9);
    let view = &body[1].children[0];
    assert_eq!(view.kind, StatementKind::View);
    assert_eq!(view.children[0].kind, StatementKind::Reference);
    assert_eq!(view.children[0].words[2].text, "unknown");
}

#[rstest]
#[case("workspace {\n  model {", 2, 9)]
#[case("workspace {\n  } x", 2, 3)]
#[case("workspace {\n  name \"雪\"x\n}", 2, 11)]
#[case("workspace {\n  name \\\n   \"open", 3, 4)]
#[case("/*/", 1, 1)]
#[case("workspace {\n  /* x", 2, 3)]
#[case("workspace {\n  a ->\n}", 2, 5)]
#[case("workspace {\n  name \"x\u{1}\"\n}", 2, 10)]
fn malformed_input_is_located(#[case] source: &str, #[case] line: usize, #[case] column: usize) {
    let err = parse(source).expect_err("malformed");
    assert_eq!((err.line, err.column), (line, column));
    assert!(!err.message.is_empty());
}

#[test]
fn bounds_nesting_before_consuming_the_stack() {
    let source = format!(
        "workspace {{\n{}{}",
        "model {\n".repeat(4096),
        "}\n".repeat(4097)
    );
    assert!(
        parse(&source)
            .expect_err("depth")
            .message
            .contains("nesting")
    );
}
