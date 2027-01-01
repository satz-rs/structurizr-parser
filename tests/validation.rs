//! Workspace resolution and custom limits.
use rstest::rstest;
use structurizr_parser::{Limits, parse, validate, validate_with_limits};
fn fixture(elements: usize, links: usize, views: usize) -> String {
    let people: String = (3..elements).map(|i| format!("person P{i}\n")).collect();
    // The first link to c implies one to s, further ones do not.
    let edges: String = (1..links).map(|i| format!("u -> c Uses{i}\n")).collect();
    let pictures: String = (0..views)
        .map(|i| format!("systemContext s View{i} {{\ninclude *\n}}\n"))
        .collect();
    format!(
        "workspace {{\nmodel {{\nu = person U\ns = softwareSystem S {{\nc = container C\n}}\n{people}{edges}}}\nviews {{\n{pictures}}}\n}}"
    )
}
#[rstest]
#[case(5, 6, 2, "")]
#[case(6, 2, 1, "5 elements")]
#[case(3, 7, 1, "6 relationships")]
#[case(3, 2, 3, "2 views")]
fn limits(#[case] e: usize, #[case] r: usize, #[case] v: usize, #[case] error: &str) {
    let document = parse(&fixture(e, r, v)).expect("syntax");
    validate(&document).expect("ordinary validation has no rendering limits");
    let result = validate_with_limits(
        &document,
        Limits {
            max_elements: 5,
            max_relationships: 6,
            max_views: 2,
        },
    );
    if error.is_empty() {
        let model = result.expect("model");
        assert_eq!(
            (
                model.elements.len(),
                model.relationships.len(),
                model.views.len()
            ),
            (e, r, v)
        );
        assert_eq!(model.elements[2].parent, Some(1));
        assert_eq!(model.relationships[1].key, "u->s");
        assert_eq!(model.views[0].elements, [0, 1]);
    } else {
        assert!(result.expect_err("limited").message.contains(error));
    }
}
#[rstest]
#[case("u -> missing", 6)]
#[case("u -> later\nlater = person Later", 6)]
#[case("U = person X", 1)]
#[case("container Nested", 1)]
#[case("!include secret", 1)]
fn invalid_model(#[case] extra: &str, #[case] column: usize) {
    let src = fixture(3, 2, 1).replace("u -> c Uses1", extra);
    let err = validate(&parse(&src).expect("syntax")).expect_err("invalid");
    assert_eq!((err.line, err.column), (7, column));
}

#[test]
fn model_only_workspace_resolves_edges_without_inventing_a_view() {
    let source = "workspace {\nmodel {\na = person A\nb = softwareSystem B\na -> b Reads\n}\n}";
    let doc = parse(source).expect("syntax");
    let workspace = validate(&doc).expect("resolved model");
    assert!(workspace.views.is_empty());
    assert_eq!(workspace.default_view, None);
    assert!(workspace.related(0, 1));
}

#[test]
fn rendering_limits_do_not_apply_to_ordinary_validation() {
    let doc = parse(&fixture(201, 601, 41)).expect("syntax");
    let w = validate(&doc).expect("valid workspace");
    assert_eq!(
        (w.elements.len(), w.relationships.len(), w.views.len()),
        (201, 601, 41)
    );
    assert_eq!(w.default_view, Some(0));
}

#[test]
fn explicit_default_and_selections_belong_to_the_model() {
    let src = fixture(3, 2, 2).replace(
        "View1 {\ninclude *",
        "View1 {\ninclude *\nexclude u\nautoLayout rl\ndefault",
    );
    let w = validate(&parse(&src).expect("syntax")).expect("workspace");
    assert_eq!(w.default_view, Some(1));
    assert_eq!(w.views[1].elements, [1]);
    assert!(w.views[1].relationships.is_empty());
    assert_eq!(
        w.views[1].direction,
        structurizr_parser::model::Direction::RightLeft
    );
}

#[test]
fn implied_relationships_count_toward_the_limit() {
    let doc = parse(&fixture(3, 2, 0)).expect("syntax");
    let limits = Limits {
        max_relationships: 1,
        ..Limits::default()
    };
    let problem = validate_with_limits(&doc, limits).expect_err("implied edge over limit");
    assert_eq!(problem.line, 7);
    assert!(problem.message.contains("counting implied ones"));
}

#[test]
fn views_cannot_refer_to_missing_elements() {
    let src = fixture(3, 2, 1).replace("include *", "include missing");
    let problem = validate(&parse(&src).expect("syntax")).expect_err("unknown id");
    assert!(problem.message.contains("missing"));
}
