<img src="packaging/icons/io.github.Nariod.Partner.svg" alt="" width="80" align="right">

# Partner

**Encrypted audit notes for Linux and Windows.** Organize an engagement as a
tree of Markdown notes. Paste a screenshot next to a finding and keep both
in one encrypted `.partner` file. No account is required.

[Get Partner](#get-partner) · [First document](#your-first-document) · [Restore a backup](#restore-a-backup) · [Security](#security-and-privacy)

> [!IMPORTANT]
> **Pre-release software.** Evaluate Partner with synthetic data. Before using
> client material, have your organization review the build, storage location
> and recovery procedure. Test a restore on the workstation you plan to use.

## Get Partner

Check [GitHub Releases](https://github.com/Nariod/Partner/releases) for
published builds. Until a release is available, you can build the desktop
app from source. CI artifacts are test builds.

<details>
<summary><strong>Build and run on Linux or Windows</strong></summary>

Install Git and the current stable [Rust toolchain](https://rustup.rs/).
On Windows, install the Visual Studio C++ build tools and Windows SDK.
On Linux, use a graphical session with a C compiler, linker and `pkg-config`.

```sh
git clone https://github.com/Nariod/Partner.git
cd Partner
cargo test --workspace --locked
cargo build --release --workspace --locked
```

| Platform | Run from the repository root |
| --- | --- |
| Linux | `./target/release/partner` |
| Windows (PowerShell) | `.\target\release\partner.exe` |

For a repeatable evaluation, record the output of `git rev-parse HEAD`
and `rustc --version` alongside your test results.

</details>

## Your first document

1. Choose **File → New encrypted file…**. Pick a private local folder and
   a neutral filename such as `demo.partner`. Enter a title and confirm a
   strong, unique passphrase. Keep it in an approved password manager.
2. Create a note with **Ctrl+N**. Use **Edit → New sub-note** to group
   observations under a finding. **Ctrl+E** toggles the Markdown preview.
3. Choose **Edit → Paste image from clipboard** to embed a screenshot.
   **Ctrl+P** jumps to another note. **Ctrl+Shift+P** opens the command palette.
4. Save with **Ctrl+S** and check for **Saved** before switching documents,
   locking with **Ctrl+L** or quitting. Reopen with **Ctrl+O** and verify
   that the text and screenshot are there.

Under **Help → Settings**, the defaults are a 30-second autosave interval,
a 10-minute inactivity lock and five encrypted backups. Save explicitly
before leaving your workstation. Lock the operating system as well.

### Opening an existing file

Enter its passphrase or choose **Use an age secret key instead** for an
X25519 file. Partner needs the secret key that matches a recipient.
Treat multi-recipient files as read-only.
Saving with a single credential can remove access for other recipients.

**There is no password reset.** An encrypted backup still needs the
credential used when that version was saved.

### If a save fails

Keep the app open. Check free space and folder permissions, then use
**File → Save as…** to save under a new name in a private local folder.
Confirm the save before closing. A backup can only recover changes that
were written to disk.

## Restore a backup

Partner keeps previous versions beside the working file. For
`demo.partner`, the newest previous version is `demo.partner.bak1`.
Each save can rotate older versions out of this folder.

1. Preserve the original and its backups. Copy `demo.partner.bak1` to a
   separate private folder and name the copy `recovered.partner`.
2. Open the copy in Partner. Check the latest expected note and its images.
   If necessary, try `.bak2` and earlier versions using fresh copies.
3. Keep the verified recovery copy separate until you have confirmed which
   version to use. Maintain an independent encrypted backup on approved
   storage in case the device is lost or damaged.

## Security and privacy

| What to consider | How to handle it |
| --- | --- |
| File contents | Partner encrypts notes and embedded images with [age v1](https://age-encryption.org/v1). The decrypted payload uses Partner's [document format](docs/FORMAT.md). |
| Local traces | Filenames, paths, timestamps and approximate file size can be visible. Recent paths are stored in local settings. Avoid client identifiers in file and folder names. |
| Workstation | Protect the device, clipboard history and backups. Locking cannot guarantee that every copy in RAM, swap or graphics memory is erased. |
| Shared storage | Edit one local copy at a time. A local file lock cannot coordinate edits across devices. Transfer closed files through approved channels. |
| Network access | Native builds check GitHub Releases on startup and periodically by default. Change this under **Help → Settings**. The Flatpak manifest omits network access. |

**Report security issues privately** using the [security policy](SECURITY.md).
Keep client files, screenshots and credentials out of public issues and pull requests.

[Threat model](docs/THREAT_MODEL.md) · [Dependency updates](SECURITY.md#dependency-updates) · [Contributing](CONTRIBUTING.md) · [AGPL-3.0-only](LICENSE)
