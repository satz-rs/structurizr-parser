//! Resolution of declarations, implied edges and view membership.
use rstest::rstest;
use structurizr_parser::{Problem, model::Workspace, parse, validate};
fn resolve(source: &str) -> Result<Workspace, Problem> {
    validate(&parse(source)?)
}
const SHOP: &str = include_str!("fixtures/shop.dsl");

fn names(w: &Workspace, view: usize) -> Vec<&str> {
    w.views[view]
        .elements
        .iter()
        .map(|&e| w.elements[e].name.as_str())
        .collect()
}

#[test]
fn the_example_gives_three_levels() {
    let w = resolve(SHOP).expect("workspace");
    let keys: Vec<_> = w.views.iter().map(|v| v.key.as_str()).collect();
    assert_eq!(keys, ["Context", "Containers", "Api"]);
    assert_eq!(
        names(&w, 0),
        [
            "Customer",
            "Support agent",
            "Web shop",
            "Payment provider",
            "Email service"
        ]
    );
    assert!(!names(&w, 1).contains(&"Web shop"));
    assert_eq!(
        w.inside(w.views[0].scope).map(|v| v.key.as_str()),
        Some("Containers")
    );
    for view in &w.views {
        assert!(!view.relationships.is_empty(), "{}", view.key);
    }
}

#[test]
fn relationships_between_parts_imply_one_between_their_wholes() {
    let w = resolve(
            "workspace {\nmodel {\nu = person U\ns = softwareSystem S {\nc = container C {\nk = component K\n}\n}\nu -> k Uses\nu -> k Reads\n}\nviews {\nsystemContext s {\ninclude *\n}\n}\n}",
        )
        .expect("workspace");
    let keys: Vec<_> = w.relationships.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["u->k", "u->c", "u->s", "u->k#2"]);
}

#[test]
fn ids_survive_edits_elsewhere() {
    let ids = |source: &str| -> Vec<String> {
        let w = resolve(source).expect("workspace");
        w.elements.into_iter().map(|e| e.key).collect()
    };
    let edited = SHOP.replace("Customer\"", "Shopper\"").replacen(
        "model {",
        "model {\n        person \"Auditor\"",
        1,
    );
    let (before, after) = (ids(SHOP), ids(&edited));
    assert_eq!(after[0], "/Auditor");
    assert_eq!(before[..], after[1..]);
}

/// Wraps model lines and view lines in a valid workspace.
fn within(model: &str, view: &str) -> String {
    // Use balanced syntax so unsupported blocks reach semantic validation.
    let balance = |s: &str| {
        if s.ends_with('{') {
            format!("{s}\n}}")
        } else {
            s.to_owned()
        }
    };
    let model = balance(model);
    let view = balance(view);
    format!(
        "workspace {{\nmodel {{\nu = person U\ns = softwareSystem S {{\nc = container C\n}}\n{model}\n}}\nviews {{\ncontainer s {{\ninclude *\n{view}\n}}\n}}\n}}"
    )
}

#[rstest]
#[case::include_url("!include https://example.org/x.dsl", "", "never reads other files")]
#[case::script("!script groovy {", "", "runs scripts")]
#[case::plugin("!plugin com.example.Evil", "", "never reads other files")]
#[case::docs("!docs docs", "", "never reads other files")]
#[case::constant("!const A B", "", "not supported")]
#[case::group("group \"G\" {", "", "not supported")]
#[case::deployment("deploymentEnvironment Live {", "", "not supported")]
#[case::url("url https://example.org", "", "not supported")]
#[case::unknown("u -> nobody Uses", "", "not an identifier")]
#[case::to_itself("s -> c Uses", "", "its own parts")]
#[case::twice("u -> c Uses\nu -> c Uses", "", "already defined")]
#[case::same_identifier("U = person X", "", "already an identifier")]
#[case::same_name("person u", "", "already defined")]
#[case::misplaced("container X", "", "belongs inside")]
#[case::unnamed("person", "", "name")]
#[case::too_many("person a b c d", "", "too many values")]
#[case::open_quote("person \"a", "", "closing quote")]
#[case::stuck_brace("person a{", "", "on a line of its own")]
#[case::control("person \"a\u{1}\"", "", "control characters")]
#[case::expression("", "include ->u->", "not an identifier")]
#[case::scope_itself("", "include s", "cannot appear")]
#[case::animation("", "animation {", "not supported")]
#[case::direction("", "autoLayout up", "takes")]
fn anything_else_is_refused_with_its_line(
    #[case] model: &str,
    #[case] view: &str,
    #[case] message: &str,
) {
    let problem = resolve(&within(model, view)).expect_err("refused");
    assert!(problem.message.contains(message), "{}", problem.message);
    let first = if view.is_empty() { 7 } else { 12 } + model.lines().count().saturating_sub(1);
    assert_eq!(problem.line, if view.is_empty() { first } else { 12 });
}

#[rstest]
#[case::empty("")]
#[case::not_a_workspace("graph TD")]
#[case::extends("workspace extends https://example.org/w.dsl {\n}")]
#[case::unclosed("workspace {\nmodel {")]
#[case::missing_model("workspace {\n}")]
#[case::trailing("workspace {\nmodel {\n}\n}\nx")]
#[case::open_comment("/* x\nworkspace {")]
#[case::styles("workspace {\nmodel {\n}\nviews {\nstyles {")]
fn broken_workspaces_are_errors(#[case] source: &str) {
    assert!(resolve(source).is_err());
}

#[test]
fn comments_continuations_and_quotes_read_as_in_structurizr() {
    let w = resolve(&within(
        "# note\n// note\n/* a\n} b */\nx = person \"A \\\"b\\\"\" \\\n \"{ d }\"",
        "",
    ))
    .expect("workspace");
    let x = w.elements.last().expect("x");
    assert_eq!(
        (x.name.as_str(), x.description.as_str()),
        ("A \"b\"", "{ d }")
    );
}
