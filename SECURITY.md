# Security policy

## Reporting a vulnerability

Please report vulnerabilities **privately** via GitHub's private vulnerability
reporting:

- <https://github.com/Nariod/Partner/security/advisories/new>

or by email to the maintainer if listed in the repository profile.

Do **not** open a public issue, PR, or discussion for a security
vulnerability.

You can expect an acknowledgement within 72 hours. We will coordinate a fix
and a release, and credit you in the release notes unless you prefer to stay
anonymous.

## Scope

In scope: the Partner application, the `.partner` file format (see
`docs/FORMAT.md`), the release/update pipeline, and the CI configuration.

Out of scope: the age format itself (report to
<https://github.com/FiloSottile/age>), the Rust standard library, and
vulnerabilities in third-party dependencies that are not exploitable through
Partner's usage (report those upstream; our CI tracks advisories via
`cargo-deny`).

## Supported versions

Only the latest release (`v*.*.*` tag on `main`) receives security fixes.

## Update channel integrity

- Releases are published on GitHub Releases with a `checksums.txt`
  (SHA-256) covering every artifact.
- The in-app updater (non-Flatpak builds) verifies the SHA-256 of the
  downloaded installer against `checksums.txt` before running it.
- Flatpak builds request **no network permission**; updates come from the
  system/Flathub.
- Code signing of Windows installers is planned; until then, verify the
  SHA-256 yourself: `certutil -hashfile partner.msi SHA256` and compare with
  `checksums.txt`.

## Dependency updates

Enable the dependency graph, Dependabot alerts and Dependabot security
updates in the repository's Code security settings. Check the Dependabot
dashboard after merging configuration changes. GitHub opens security PRs
when it can resolve a published fix. The schedules in `.github/dependabot.yml`
do not control alert delivery. Routine version PRs are disabled.

The read-only **Dependency watch** workflow also checks the locked graph
daily at 05:23 UTC and on manual dispatch. Watch failed runs and the
Dependabot alerts inbox. An alert may have no patch or the current
constraints may prevent resolution. In that case, assess impact, arrange a
manual remediation or mitigate affected use before releasing. Never dismiss
an alert just to allow a merge.

Only a signed Dependabot commit from the `cargo-security` security update
group can be merged automatically. The change must affect only `Cargo.lock`.
Every version change must be a stable crates.io upgrade compatible with
Cargo's caret rules. New or removed packages, ambiguous version changes,
manifest edits, workflow updates, drafts and PRs with reviews or requested
reviewers stay open for a maintainer. Convert a PR to draft to stop automation.

All ten CI jobs must succeed on the same head, including Linux and Windows
tests and release builds. The base must still match the tested commit's
parent. Rebase through Dependabot if the base moves. A failed, incomplete
or skipped check requires investigation. Re-run the full CI workflow after
resolving it. Review the job list in `.github/scripts/dependency_policy.py`
when changing CI. Require these checks and an up-to-date branch in the
`main` ruleset for server-side enforcement on all merges.

Only default-branch policy code runs in the read-only verification job.
The write job uses GitHub's regular pull request merge API with the tested
head SHA and no bypass or approval. No personal token or repository
auto-merge setting is required. If a repository rule blocks the merge,
resolve it through normal review. Merging does not publish a release or
upgrade installed copies of Partner.
