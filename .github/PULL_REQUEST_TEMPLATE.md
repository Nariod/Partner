## Summary

-

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Security fix
- [ ] Docs / CI / packaging

## Security checklist (required for this project)

- [ ] No secrets, credentials, or note content anywhere in code, tests, logs, or screenshots
- [ ] New/changed dependencies justified; `cargo deny check` passes (watch ignored advisories in `deny.toml`)
- [ ] Sensitive files still go through `partner_core::storage` (atomic write, `0600`, fsync)
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass locally

## Verification

-
