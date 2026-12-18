# Threat model

## Assets

1. **Mission notes** inside a `.partner` file (findings, screenshots,
   command outputs, client data) — confidentiality and integrity are
   critical.
2. **The credential** (passphrase or age secret key) — compromise of the
   file *plus* credential yields the plaintext.
3. **The app binary and its updates** — a tampered update would be a total
   compromise of every user's notes.

## Threats and mitigations

| Threat | Mitigation |
|---|---|
| Stolen laptop / copied `.partner` file / cloud-sync folder leak | age encryption at rest (scrypt or X25519 recipients); AEAD detects any tampering |
| File left behind in Downloads/tmp, backups | backups (`.bakN`) are encrypted with the same credentials; Unix file permissions `0600`; no plaintext temp files (atomic write: tmp + fsync + rename) |
| Corruption / crash during save | Atomic replacement and five rotating encrypted backups by default. Local rotation does not protect against loss of the device. |
| Two instances editing the same file | Partner takes the destination lock before creating or replacing a document and holds it during a locked session. Use local storage. This lock does not coordinate copies across devices. |
| Weak passphrase | Use a strong, unique passphrase. The age implementation chooses the scrypt work factor. The editor keeps a credential in memory while the document is open. |
| Memory disclosure while the file is open | Locking releases the document, credential, search text, editor undo state and preview texture handles after encryption succeeds. Partner cannot guarantee erasure of every memory copy, GPU buffer, swap page or crash dump. |
| Clipboard screenshots | pasted images go to RAM then into the encrypted document as blobs; never written in clear |
| Tampered update (Windows/native builds) | update fetched over HTTPS from GitHub Releases API, **SHA-256 verified against the published `checksums.txt`** before install; Flatpak builds have **no network permission** and update via the system package manager; code-signing of installers is planned (v2) |
| Malicious dependency / vulnerable crate | CI runs `cargo-deny` (advisories + license policy) and gitleaks on every PR; `Cargo.lock` committed |
| Supply-chain on CI | CI uses read-only repository contents. The release workflow and the isolated [dependency merge job](../SECURITY.md#dependency-updates) can write to the repository. Review workflow changes before merging. |

## Session recovery and residual data

See [recovery instructions](FORMAT.md#saving-and-recovering-work) before quitting after a save error.

- On an ordinary save error, Partner keeps the editor open and displays a
  warning. On a lock-time write error it retains an encrypted draft in the
  running process. Recovery requires the original credential. A failed
  unlock preserves the draft. Normal navigation and close are blocked.
- If encryption itself fails during locking, the editor stays hidden. The
  document and credential remain in memory until a retry succeeds.
- A forced shutdown, process crash or loss of power can lose unsaved work.
  Restore the last committed version or a verified backup.
- Recent file paths are stored in the local JSON configuration after a
  successful open or save. Avoid client identifiers in file and directory names.
- Clipboard history, screen captures and external backups have their own
  retention rules. Removing a Markdown link does not guarantee removal of
  the embedded image. Check the contents before transferring a document.

## Out of scope (v1)

- Cold-boot / DMA attacks on RAM.
- Keyloggers / compromised OS.
- Post-quantum confidentiality (age `mlkem768x25519` recipients exist and can
  be enabled in v2).
- Metadata hiding beyond what age provides (filename, mtime and approximate
  size of the ciphertext are visible).
- Denial of service (e.g. filling the disk).

## Reporting

See [SECURITY.md](../SECURITY.md). Do not open public issues for
vulnerabilities.
