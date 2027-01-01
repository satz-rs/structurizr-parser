# structurizr-parser

Read a Structurizr DSL workspace in Rust. Use the syntax tree to locate a
statement in the source, or resolve the model to trace relationships and
inspect the contents of a C4 view.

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

Run `cargo run --locked --example inspect` from a checkout for a
[complete example](examples/inspect.rs) with a view and a missing identifier.
The [shop workspace](tests/fixtures/shop.dsl) shows all three view levels.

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

The parser handles a subset of Structurizr DSL. It supports people, software
systems, containers and components, plus system context, container and
component views. See the [workspace tests](tests/workspace.rs) for examples
of accepted and rejected statements. Nesting is limited to 32 blocks.
Validation rejects external includes, scripts and workspace extension.
The library reads only the text supplied by the caller.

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
