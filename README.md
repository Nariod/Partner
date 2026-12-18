# Partner

**Encrypted single-file hierarchical notes, built for security auditors.**

Partner takes the best of CherryTree (one encrypted file per mission) and
Obsidian (fast, pleasant note-taking): every mission lives in a single
`.partner` file, encrypted with the [age](https://age-encryption.org/v1)
format. Edit on a local disk and use your organization’s approved channels
for backups and transfers. Keep an independent encrypted backup.

- Linux (native binary or **Flatpak**) and Windows (MSI).
- Pure Rust, egui UI, no telemetry, no accounts, no cloud.
- Flatpak builds request **no network permission**; file access goes through
  the xdg-document portal.

## Features (v1)

- One `.partner` file per mission: hierarchical note tree (drag & drop,
  rename, search), Markdown editor with live preview split view.
- Screenshots pasted from the clipboard are embedded **inside the encrypted
  file** (`partner://blob/…`).
- Create passphrase-protected files (scrypt). Open existing age v1 files
  with a passphrase or an X25519 key. Files with multiple recipients open
  read-only to preserve access for all recipients.
- Auto-lock after inactivity, atomic saves, 5 rotating encrypted backups
  by default, `0600` permissions on Unix, single-instance file lock.
- Shortcuts: `Ctrl+P` quick switcher, `Ctrl+Shift+P` command palette,
  `Ctrl+S` save, `Ctrl+L` lock, `Ctrl+E` toggle preview.
- In-app updater for native builds (checks GitHub Releases, verifies
  SHA-256 against `checksums.txt` before install). Flatpak builds update via
  the system package manager and have no network access.

## Security

- File format and threat model: [`docs/FORMAT.md`](docs/FORMAT.md),
  [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md).
- Report vulnerabilities privately: see [`SECURITY.md`](SECURITY.md).
- CI on every PR: fmt, clippy `-D warnings`, tests (Linux + Windows),
  `cargo-deny` (advisories/licenses), gitleaks (secrets), CodeQL (Rust).
  `main` is protected; releases are built by CI on `v*.*.*` tags with
  published SHA-256 checksums. See [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Build

Requires Rust ≥ 1.89.

```sh
cargo build --release        # native binary: target/release/partner
cargo test --workspace       # tests (core crypto/storage/model/update)
```

### Flatpak (Linux)

```sh
flatpak-builder --force-clean build-dir packaging/io.github.Nariod.Partner.yml
flatpak build-bundle repo partner.flatpak io.github.Nariod.Partner
```

The manifest uses the GNOME 47 runtime/SDK (ships cargo/rustc) and requests
only wayland/x11/ipc/dri + the document portal — no network, no home access.

### Windows

```sh
cargo build --release        # target\release\partner.exe
```

The release workflow also builds an MSI (WiX) — see
`packaging/windows/partner.wxs`.

## Usage

1. **File → New encrypted file**: pick a location (`mission.partner`), set a
   strong passphrase and keep it in an approved password manager. For an
   existing key-encrypted file, select the key option at unlock time.
2. Create notes in the left tree, write Markdown, paste screenshots (🖼 or
   **Edit → Paste image**).
3. `Ctrl+S` saves (also auto-saves every 30 s); the app auto-locks after 10
   min idle (configurable in Settings).
4. The `.partner` file can be opened with `rage -d -i key.txt mission.partner`
   too — the format is standard age around a documented payload.

## Saving and recovering work

Partner saves changes before switching documents or quitting normally. If
writing fails, the current document stays open. Use **Save as…** to choose a
writable location. The existing document stays locked until the copy succeeds.
The ASCII armor setting in Settings is a default for new files. Existing
documents retain their encoding across saves.

Manual and automatic lock hide the editor and save pending changes. If the
write fails after encryption, Partner keeps the encrypted draft in memory
and requires you to unlock it before leaving. Unlock with the same credential
and save the recovered draft immediately. **Do not force quit or restart the
computer.** In-memory recovery cannot survive process termination or power loss.
If encryption itself fails, the editor stays hidden and Partner offers a retry.

## Roadmap

- v2: French UI, age PQ recipients (mlkem768x25519), code signing of
  installers, in-app encrypted history/snapshots, PDF/HTML export (with a
  cleartext warning), graph view, backlinks, templates.
- The `.partner` container stays age; only the inner payload version may
  evolve (versioned, see `docs/FORMAT.md`).

## License

AGPL-3.0 — see [LICENSE](LICENSE).
