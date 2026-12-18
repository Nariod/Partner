use crate::i18n::strings;
use partner_core::{
    crypto::{encrypt_document, open_document, Credential},
    model::{Document, NodeId},
    storage::{self, FileLock},
    Error, Result,
};
use std::path::PathBuf;
use zeroize::Zeroizing;

pub struct OpenDoc {
    pub path: PathBuf,
    pub doc: Document,
    pub dirty: bool,
    pub selected: NodeId,
    pub read_only: bool,
    credential: Credential,
    armored: bool,
    lock: FileLock,
}

impl OpenDoc {
    pub fn create(
        path: PathBuf,
        title: String,
        credential: Credential,
        armored: bool,
        backups: usize,
    ) -> Result<Self> {
        let lock = storage::acquire_lock(&path)?;
        let doc = Document::new(title);
        let mut open = Self {
            path,
            selected: first_note(&doc),
            doc,
            dirty: true,
            read_only: false,
            credential,
            armored,
            lock,
        };
        open.save(backups)?;
        Ok(open)
    }

    fn encrypt(&self) -> Result<Vec<u8>> {
        if self.read_only {
            return Err(Error::Format(strings().read_only.into()));
        }
        encrypt_document(
            &self.doc,
            std::slice::from_ref(&self.credential),
            self.armored,
        )
    }

    fn lock(self, backups: usize) -> Screen {
        let pending = if self.dirty {
            let Ok(data) = self.encrypt() else {
                // There is no ciphertext to retain. Keep the masked state and
                // lock guard, and allow retry without exposing the editor.
                return Screen::Locking {
                    open: self,
                    step: LockStep::Retry,
                };
            };
            storage::save_atomic(&self.path, &data, backups)
                .err()
                .map(|_| data)
        } else {
            None
        };
        let use_key = matches!(self.credential, Credential::Key(_));
        Screen::Unlock(UnlockForm::new(self.path, self.lock, use_key, pending))
    }

    pub fn save(&mut self, backups: usize) -> Result<()> {
        let data = self.encrypt()?;
        storage::save_atomic(&self.path, &data, backups)?;
        self.dirty = false;
        Ok(())
    }

    pub fn save_as(&mut self, path: PathBuf, backups: usize) -> Result<()> {
        if self.path == path {
            return self.save(backups);
        }
        // Keep the source locked until the new destination is committed.
        let lock = storage::acquire_lock(&path)?;
        let data = self.encrypt()?;
        storage::save_atomic(&path, &data, backups)?;
        self.path = path;
        self.lock = lock;
        self.dirty = false;
        Ok(())
    }
}

fn first_note(doc: &Document) -> NodeId {
    doc.nodes
        .keys()
        .copied()
        .find(|&id| id != doc.meta.root)
        .unwrap_or(doc.meta.root)
}

pub struct UnlockForm {
    pub path: PathBuf,
    pub pass: Zeroizing<String>,
    pub key: Zeroizing<String>,
    pub use_key: bool,
    pub error: Option<String>,
    lock: FileLock,
    // If writing failed, keep exactly the ciphertext we tried to commit. A
    // failed unlock must never fall back to the older version on disk.
    pending: Option<Vec<u8>>,
}

impl UnlockForm {
    pub fn open(path: PathBuf) -> Result<Self> {
        let lock = storage::acquire_lock(&path)?;
        Ok(Self::new(path, lock, false, None))
    }

    fn new(path: PathBuf, lock: FileLock, use_key: bool, pending: Option<Vec<u8>>) -> Self {
        Self {
            path,
            lock,
            use_key,
            pending,
            pass: Zeroizing::default(),
            key: Zeroizing::default(),
            error: None,
        }
    }

    pub fn recovering(&self) -> bool {
        self.pending.is_some()
    }

    fn unlock(mut self) -> Screen {
        let credential = if self.use_key {
            Credential::key(self.key.trim().to_owned())
        } else {
            Credential::passphrase(std::mem::take(&mut *self.pass))
        };
        let decode = |data: &[u8]| open_document(data, std::slice::from_ref(&credential));
        let result = match &self.pending {
            Some(data) => decode(data),
            None => storage::load(&self.path).and_then(|data| decode(&data)),
        };
        match result {
            Ok(envelope) => Screen::Editor(OpenDoc {
                dirty: self.recovering(),
                path: self.path,
                lock: self.lock,
                selected: first_note(&envelope.document),
                doc: envelope.document,
                credential,
                armored: envelope.armored,
                read_only: envelope.read_only,
            }),
            Err(e) => {
                self.key = Zeroizing::default();
                self.pass = Zeroizing::default();
                self.error = Some(match e {
                    Error::BadCredentials => strings().wrong_credentials.to_owned(),
                    other => other.to_string(),
                });
                Screen::Unlock(self)
            }
        }
    }
}

pub enum LockStep {
    Mask,
    Save,
    Retry,
}

// Exactly one screen owns the document and its file lock. In particular, a
// background editor cannot receive commands while the unlock form is active.
#[derive(Default)]
pub enum Screen {
    #[default]
    Welcome,
    Editor(OpenDoc),
    Locking {
        open: OpenDoc,
        step: LockStep,
    },
    Unlock(UnlockForm),
}

impl Screen {
    pub fn editor(&self) -> Option<&OpenDoc> {
        match self {
            Self::Editor(open) => Some(open),
            _ => None,
        }
    }

    pub fn can_edit(&self) -> bool {
        self.editor().is_some_and(|o| !o.read_only)
    }

    pub fn must_recover(&self) -> bool {
        match self {
            Self::Locking { .. } => true,
            Self::Unlock(form) => form.recovering(),
            _ => false,
        }
    }

    pub fn unlock(&mut self) {
        *self = match std::mem::take(self) {
            Self::Unlock(form) => form.unlock(),
            other => other,
        };
    }

    pub fn begin_lock(&mut self) {
        *self = match std::mem::take(self) {
            Self::Editor(open) => Self::Locking {
                open,
                step: LockStep::Mask,
            },
            other => other,
        };
    }

    // Render a neutral frame before doing potentially slow encryption or I/O.
    pub fn finish_lock(&mut self, backups: usize) {
        *self = match std::mem::take(self) {
            Self::Locking { open, .. } => open.lock(backups),
            other => other,
        };
    }
}
