# Security audit — Partner (deep pass)

Scope: the whole repository `Nariod/Partner` — application code, `partner-core`,
packaging, CI/CD workflows, and the GitHub repository configuration. Motivation:
Partner handles **extremely sensitive client data**, so the bar is
"state of the art".

Method: manual code review + `cargo fmt --check` + `cargo clippy -D warnings` +
`cargo test --workspace` + `cargo deny check` (RUSTSEC advisory DB, licenses,
bans, sources) + CodeQL (Rust) + gitleaks in CI + GitHub API review of the
repository settings and workflow permissions.

## 1. Architecture (what we protect)

- `partner-core` (library): document model, `.partner` payload framing
  (`PARTNER` magic + version + zstd + postcard), **age v1** encryption
  (scrypt passphrase or X25519 recipients), atomic storage, file locking,
  update-release parsing/verification.
- `partner` (egui/eframe binary): UI, Markdown rendering, embedded images,
  in-app updater (non-Flatpak builds only).
- Packaging: Flatpak (no network permission), native Linux, Windows MSI.

## 2. Findings and fixes (this pass, on top of current main)

### Dependencies / supply chain

- `age` is on **0.13** (the previous crypto-bigint transitive advisory is gone
  with it); `postcard` serializes the payload (bincode was unmaintained).
- Lockfile refreshed off yanked versions (`url 2.5.9`, `serde_json 1.0.157`,
  `serde 1.0.230`, `curve25519-dalek 4.1.4`, `zbus 5.19.1`, `ab_glyph 0.2.33`,
  `owned_ttf_parser 0.25.3`, `pin-project-lite 0.2.19`).
- `RUSTSEC-2026-0724` (zbus < 6.9.0, local D-Bus DoS via the AT-SPI
  accessibility bridge) is **ignored with a written rationale** in
  `deny.toml`: `atspi 0.30` still pins `zbus ^5`, so no patched version is
  reachable; impact is local-only (CVSS AV:L) and the Flatpak build exposes no
  a11y bus. Re-evaluated on every dependency-watch run.
- Automation already on main: `dependency-watch.yml` (daily locked-dependency
  check) + `dependency-merge.yml` (gated auto-merge of reviewed dep updates);
  `cargo deny check` blocks yanked crates, non-allow-listed licenses, wildcard
  deps, and non-crates.io sources.

### Code

- `Document::drop` **zeroizes all plaintext** (titles, bodies, image blobs) on
  lock/close; framing buffers are `Zeroizing`; passphrases/keys are
  `SecretString`/`Zeroizing<String>` and are never persisted or logged.
- Payload decompression capped at 512 MiB (defense-in-depth; the plaintext is
  AEAD-authenticated by age before parsing).
- Embedded images are rejected above 64 MP **before** decoding (dimensions read
  first — no huge allocation on open).
- Updater: downloads restricted to `github.com` / `objects.githubusercontent.com`
  / `codeload.github.com` over HTTPS, stored in a `0700` dir / `0600` file,
  SHA-256-verified against `checksums.txt`, and **re-verified from disk
  immediately before `msiexec`** (anti-TOCTOU).
- Storage: sensitive files created `0600` from the start; atomic
  write+fsync+rename with hard-link backup rotation (crash-safe); single
  instance lock.
- CLI argument honored: `partner mission.partner` opens the file (desktop
  `Exec=partner %f`).
- Zero `unsafe` blocks in `src/` and `core/src/`.

### CI/CD and GitHub configuration

- **All** third-party GitHub Actions are pinned by commit SHA across all four
  workflows (tags kept as comments).
- Least-privilege workflow permissions: `ci.yml` = `contents: read`;
  `release.yml` = `contents: read` at top level, `contents: write` only on the
  `publish` job; `codeql` job gets `security-events: write`; gitleaks gets
  `pull-requests: read` + explicit `GITHUB_TOKEN` (required by
  gitleaks-action v2 for PR scans).
- CI gates on every PR to `main`: fmt, clippy `-D warnings`, tests on
  Linux + Windows, cargo-deny, gitleaks (full history), CodeQL Rust, release
  builds. Releases are cut from `v*.*.*` tags with published `checksums.txt`.
- `.github/CODEOWNERS` (review required on workflows, `deny.toml`, security
  docs, `core/`, `packaging/`) + PR template with a security checklist.

### GitHub repository settings — manual admin steps still required

The token available to automation here has no admin scope (API 403), so a repo
admin must enable:

1. **Branch protection on `main`**: require PR + ≥ 1 review (code-owner
   reviews on), dismiss stale reviews, require conversation resolution,
   required checks = the CI job names (`fmt`, `clippy`, `test (ubuntu-latest)`,
   `test (windows-latest)`, `cargo-deny (advisories, licenses, bans)`,
   `gitleaks (secret scan)`, `codeql (Rust)`, `build (ubuntu-latest)`,
   `build (windows-latest)`), no force-push, no deletions, enforce admins;
   optionally required signed commits.
2. **Secret scanning + push protection** (Settings → Code security).
3. **Vulnerability alerts** (Settings → Code security) as a second net on top
   of cargo-deny + dependency-watch.
4. **Actions default permissions = read-only** (Settings → Actions → General).
5. A **`release` environment with required reviewers**, referenced from
   `release.yml`, so tagging a release needs human approval.

## 3. Code security review — details

- **Cryptography**: only the `age` crate (HMAC-SHA-256 header MAC +
  ChaCha20-Poly1305 STREAM; scrypt passphrases; X25519 keys). No hand-rolled
  crypto. age's "no scrypt+X25519 mixing" rule is enforced with a clear error.
  Wrong passphrase / tampered file → explicit error, never partial output.
- **Key material**: never written to disk/config/logs; wiped on lock/close.
- **Data at rest**: `.partner` = age ciphertext only; encrypted rotating
  backups; no plaintext temp files; `0600` on Unix (Windows: per-user profile
  ACLs, documented in THREAT_MODEL).
- **Data in memory**: plaintext only while unlocked; auto-lock wipes it.
  Residual: RAM scraping while unlocked (cold-boot/DMA out of scope); `mlock`
  is a v2 hardening item.
- **Untrusted input**: age parsing inside `age` (fuzzed upstream); postcard
  only on AEAD-authenticated plaintext with a size cap; Markdown rendered as
  plain egui text (no HTML execution); images decoded with a pixel cap.
- **Network**: Flatpak = none. Native builds only call the GitHub Releases API
  (rustls, 20 s timeout) and download from allow-listed GitHub hosts with
  SHA-256 verification. No telemetry/accounts/analytics.
- **Concurrency**: updater runs on background threads, messages via mpsc only;
  the UI thread owns the document.
- **Panics**: remaining `unwrap()`s are on internally-valid invariants; writes
  are atomic+encrypted so a crash cannot corrupt the file.

## 4. Residual risks and roadmap

1. Authenticode/minisign **code signing** of installers (SHA-256 is the current
   baseline) — v2.
2. age post-quantum recipients (`mlkem768x25519`) when stable — v2.
3. `mlock`/guard pages for unlocked plaintext — v2.
4. Manual GitHub admin steps in §2 (branch protection, secret scanning,
   release environment).
5. Re-watch `deny.toml` ignores on every `atspi`/`zbus`/`age` upgrade
   (dependency-watch runs daily).
6. GUI smoke test on real desktops (CI covers logic; egui is not launched
   headless in CI).
7. Flathub submission needs vendored cargo sources (`flatpak-cargo-generator`).

## 5. Reproduce

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
grep -rn "unsafe" src core/src   # expect no matches
```
