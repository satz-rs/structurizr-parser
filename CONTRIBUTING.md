# Contributing

For a grammar change, add a small DSL example to the syntax tests. For a
change to identifier resolution or view membership, test the resolved
workspace. Assert the error location when rejecting an input.

```sh
git config core.hooksPath .githooks
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo nextest run --locked
cargo test --locked --doc
cargo doc --locked --no-deps
cargo llvm-cov nextest --locked --fail-under-lines 80
```

Use a Conventional Commit subject such as `fix(parser): preserve escaped quotes`.
See [the hook](.githooks/commit-msg) for accepted types. Sign commits and
include your [Developer Certificate of Origin](https://developercertificate.org/)
sign-off with `git commit -S -s`.

## Releases

Review the release-plz PR before merging. Its merge creates a tag and draft.
The artifacts workflow packages the crate, signs it with Cosign, verifies
the uploaded archive and attestation, and publishes the draft. The published
release starts the crates.io workflow, which skips an existing version.
To retry publication, select the published release tag in **Publish crate**.
Keep the registry token in the protected `crates-io` environment.
