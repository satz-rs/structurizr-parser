# structurizr-parser

Read a [Structurizr DSL](https://docs.structurizr.com/dsl) workspace in Rust.
Use the syntax tree to point to a statement in a file, or use the resolved
model to find out which systems communicate and what each C4 view shows.

## Get started

From a checkout, run the [example](examples/inspect.rs) and open the API guide.

```sh
cargo run --locked --example inspect
cargo doc --locked --no-deps --open
```

The example resolves two elements and one view, then changes a relationship
to point to an unknown identifier. The error on line 5 is intentional.

To try the checkout in another Rust project, run
`cargo add --path ../structurizr-parser` from that project. Adjust the path
to match your checkout. The crate name in Rust uses an underscore.

## Find the target of a relationship

```rust
use structurizr_parser::{parse, validate, Problem};

fn main() -> Result<(), Problem> {
    let source = r#"workspace {
        model {
            reader = person "Reader"
            library = softwareSystem "Library"
            reader -> library "Looks up books"
        }
    }"#;

    let document = parse(source)?;
    let workspace = validate(&document)?;
    let link = &workspace.relationships[0];
    assert_eq!(workspace.elements[link.to].name, "Library");
    assert_eq!(workspace.default_view, None);
    Ok(())
}
```

## What each step checks

- `parse` returns a tree of statements and words. Source spans have zero-based
  byte offsets and one-based lines and columns. Use the original source and
  the half-open byte range to recover the exact spelling of a quoted word.
- `validate` resolves identifiers in declaration order. It checks containment,
  explicit and implied relationships, view scopes, selections and defaults.
  A model can stand alone. With views, the default is the explicitly marked
  view or the first one.
- `validate_with_limits` accepts ceilings for elements, relationships and
  views. Implied relationships count toward the ceiling. Bound untrusted
  input size before parsing, since validation runs after the tree is built.

## Supported DSL

The parser handles a subset of the DSL. Write one statement per line,
put the opening brace at the end of the statement and close each block
on its own line. Nesting is limited to 32 blocks.

| Construct | What the library does |
| --- | --- |
| `workspace` | Requires one `model` block. An optional `views` block follows it. |
| `person`, `softwareSystem`, `container`, `component` | People and systems belong in the model. Systems contain containers, and containers contain components. |
| Identifiers | Declare before use. Names such as `web_api` and `WEB_API` refer to the same identifier. |
| `->` | Resolves a directed relationship. A link to a container can also imply a link to its system. |
| `systemContext`, `container`, `component` views | The first two take a system as their scope. A component view takes a container. |
| `include`, `exclude` | Select elements in statement order. The final view lists them in model order and keeps links whose endpoints are both visible. |
| `autoLayout`, `title`, `default` | Records a preferred direction, view title and initial view. |

The [shop workspace](tests/fixtures/shop.dsl) shows all three view levels.
The customer uses the storefront, a container inside the shop. The context
view shows the customer using the shop. Open the container view to see
which part of the shop handles that interaction.

The resolved model omits comments, styling tags and view descriptions.
Validation rejects `styles`, themes, deployment views, external includes,
scripts and workspace extension. The library reads only the supplied text.

Diagram layout, SVG generation and interactive controls belong to the
[Satz Structurizr plugin](https://github.com/satz-rs/satz-plugin-structurizr).

## Verify a release

Set `TAG` to the release tag you want to check. Run these commands in an
empty directory with GitHub CLI and Cosign installed.

```sh
repo=satz-rs/structurizr-parser
file=structurizr-parser.crate
workflow="$repo/.github/workflows/artifacts.yml"
gh release download "$TAG" --repo "$repo" -p "$file" -p "$file.sigstore.json"
cosign verify-blob --bundle "$file.sigstore.json" \
  --certificate-identity "https://github.com/$workflow@refs/tags/$TAG" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com "$file"
gh attestation verify "$file" --repo "$repo" \
  --signer-workflow "$workflow" --source-ref "refs/tags/$TAG" --deny-self-hosted-runners
```

[Contributing](CONTRIBUTING.md) · [Accessibility](ACCESSIBILITY.md) ·
[Security](SECURITY.md) · [Code of conduct](CODE_OF_CONDUCT.md)

Licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
