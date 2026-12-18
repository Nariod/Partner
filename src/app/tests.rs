use super::*;
use eframe::App;
use egui::{Context, RawInput, ViewportCommand, ViewportEvent, ViewportId};
use partner_core::{
    crypto::{decrypt_document, encrypt_document},
    model::Document,
    storage::{self, acquire_lock, backup_path},
    Error,
};
use std::{fs, path::Path};
use tempfile::TempDir;

fn app() -> PartnerApp {
    let mut config = Config::default();
    config.settings.check_updates = false;
    PartnerApp::with_config(config)
}

fn key() -> String {
    identity_secret_string(&generate_keypair().0)
}

fn write(path: &Path, keys: &[&str], armor: bool) {
    let creds: Vec<_> = keys
        .iter()
        .map(|k| Credential::key(k.to_string()))
        .collect();
    let data = encrypt_document(&Document::new("Example"), &creds, armor).unwrap();
    storage::save_atomic(path, &data, 5).unwrap();
}

fn read(path: &Path, k: &str) -> Document {
    decrypt_document(
        &storage::load(path).unwrap(),
        &[Credential::key(k.to_string())],
    )
    .unwrap()
}

fn unlock(app: &mut PartnerApp, k: &str) {
    let Screen::Unlock(form) = &mut app.screen else {
        panic!("expected unlock form")
    };
    form.use_key = true;
    *form.key = k.to_owned();
    app.do_unlock();
}

fn editor(app: &mut PartnerApp) -> &mut OpenDoc {
    let Screen::Editor(open) = &mut app.screen else {
        panic!("expected editor")
    };
    open
}

fn edited(dir: &TempDir) -> (PartnerApp, PathBuf, String) {
    let path = dir.path().join("first.partner");
    let k = key();
    write(&path, &[&k], false);
    let mut app = app();
    app.do_open_path(path.clone());
    unlock(&mut app, &k);
    assert!(app.screen.can_edit());
    let open = editor(&mut app);
    open.doc.meta.title = "revision".into();
    open.dirty = true;
    (app, path, k)
}

fn frame(app: &mut PartnerApp, ctx: &Context, input: RawInput) -> Vec<ViewportCommand> {
    let mut frame = eframe::Frame::_new_kittest();
    let mut output = ctx.run_ui(input, |ui| {
        app.logic(ui.ctx(), &mut frame);
        app.ui(ui, &mut frame);
    });
    output.textures_delta.clear();
    output.viewport_output[&ViewportId::ROOT].commands.clone()
}

fn request_close() -> RawInput {
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(ViewportEvent::Close);
    input
}

fn finish_lock(app: &mut PartnerApp, ctx: &Context) {
    for _ in 0..3 {
        if matches!(app.screen, Screen::Unlock(_)) {
            return;
        }
        frame(app, ctx, RawInput::default());
    }
    assert!(matches!(app.screen, Screen::Unlock(_)));
}

#[test]
fn manual_lock_saves_the_last_edit_and_clears_editor_state() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    let ctx = Context::default();
    let id = egui::Id::unique("note");
    egui::text_edit::TextEditState::default().store(&ctx, id);
    app.search = "old filter".into();
    app.textures.insert(
        "preview".into(),
        ctx.load_texture(
            "image",
            egui::ColorImage::filled([2, 2], egui::Color32::WHITE),
            Default::default(),
        ),
    );
    app.actions.push(Action::Lock);
    frame(&mut app, &ctx, RawInput::default());
    assert!(app.screen.editor().is_none());
    finish_lock(&mut app, &ctx);
    assert!(app.textures.is_empty() && app.search.is_empty());
    assert!(egui::text_edit::TextEditState::load(&ctx, id).is_none());
    assert_eq!(read(&path, &k).meta.title, "revision");
    assert_eq!(read(&backup_path(&path, 1), &k).meta.title, "Example");
    assert!(matches!(acquire_lock(&path), Err(Error::Locked)));
    unlock(&mut app, &k);
    assert!(!editor(&mut app).dirty);
}

#[test]
fn locking_after_an_explicit_save_does_not_rotate_twice() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    assert!(app.do_save());
    app.do_lock();
    finish_lock(&mut app, &Context::default());
    assert_eq!(read(&path, &k).meta.title, "revision");
    assert!(!backup_path(&path, 2).exists());
}

#[test]
fn coincident_timers_work_even_when_minimized() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    app.last_activity -= Duration::from_secs(601);
    app.last_autosave -= Duration::from_secs(31);
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .minimized = Some(true);
    let _ = Context::default().run_logic(&input, |ctx| {
        app.logic(ctx, &mut eframe::Frame::_new_kittest())
    });
    assert!(matches!(app.screen, Screen::Unlock(_)));
    assert_eq!(read(&path, &k).meta.title, "revision");
    assert!(!backup_path(&path, 2).exists());
}

#[test]
fn failed_write_requires_unlock_to_recover_even_if_disk_has_an_older_copy() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    let ctx = Context::default();
    // A directory in the temporary file's place reliably fails writes on both OSes.
    fs::create_dir(storage::tmp_path(&path)).unwrap();
    app.last_activity -= Duration::from_secs(601);
    app.last_autosave -= Duration::from_secs(31);
    finish_lock(&mut app, &ctx);
    assert!(app.screen.must_recover());
    assert_eq!(read(&path, &k).meta.title, "Example");
    unlock(&mut app, &key());
    assert!(app.screen.must_recover());
    app.actions
        .extend([Action::NewDocument, Action::CancelUnlock, Action::Quit]);
    let commands = frame(&mut app, &ctx, request_close());
    assert!(commands.contains(&ViewportCommand::CancelClose));
    assert!(!commands.contains(&ViewportCommand::Close));
    assert!(app.dialog.is_none());
    unlock(&mut app, &k);
    let open = editor(&mut app);
    assert!(open.dirty);
    assert_eq!(open.doc.meta.title, "revision");
    let recovered = dir.path().join("recovered.partner");
    open.save_as(recovered.clone(), 5).unwrap();
    assert_eq!(read(&recovered, &k).meta.title, "revision");
    assert!(acquire_lock(&path).is_ok());
}

#[test]
fn failed_save_blocks_switch_new_quit_and_window_close() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    let other = dir.path().join("other.partner");
    write(&other, &[&k], false);
    fs::create_dir(storage::tmp_path(&path)).unwrap();
    app.do_open_path(other.clone());
    assert!(app.save_warning.is_some());
    assert_eq!(editor(&mut app).path, path);
    assert!(acquire_lock(&other).is_ok());
    let new_path = dir.path().join("new.partner");
    let mut form = overlays::NewDocForm {
        path: Some(new_path.clone()),
        ..Default::default()
    };
    *form.pass1 = "test".into();
    *form.pass2 = "test".into();
    app.dialog = Some(Dialog::New(form));
    app.do_create_document();
    assert!(!new_path.exists());
    app.dialog = None;
    let ctx = Context::default();
    app.actions.push(Action::Quit);
    let commands = frame(&mut app, &ctx, RawInput::default());
    assert!(!commands.contains(&ViewportCommand::Close));
    let commands = frame(&mut app, &ctx, request_close());
    assert!(commands.contains(&ViewportCommand::CancelClose));
    assert!(editor(&mut app).dirty);
    assert!(matches!(acquire_lock(&path), Err(Error::Locked)));
    fs::remove_dir(storage::tmp_path(&path)).unwrap();
    assert!(!frame(&mut app, &ctx, request_close()).contains(&ViewportCommand::CancelClose));
    assert_eq!(read(&path, &k).meta.title, "revision");
}

#[test]
fn switching_documents_saves_first_and_cancel_drops_the_second_lock() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    let next = dir.path().join("next.partner");
    write(&next, &[&k], false);
    app.do_open_path(next.clone());
    assert_eq!(read(&path, &k).meta.title, "revision");
    assert!(!app.config.recent.contains(&next));
    assert!(acquire_lock(&path).is_ok());
    app.actions.push(Action::CancelUnlock);
    app.execute_actions(&Context::default());
    assert!(matches!(app.screen, Screen::Welcome));
    assert!(acquire_lock(&next).is_ok());
}

#[test]
fn create_and_save_as_leave_a_locked_destination_untouched() {
    let dir = TempDir::new().unwrap();
    let (mut app, src, k) = edited(&dir);
    let dst = dir.path().join("second.partner");
    write(&dst, &[&k], false);
    write(&dst, &[&k], false);
    let lock = acquire_lock(&dst).unwrap();
    let before = fs::read(&dst).unwrap();
    let backup = fs::read(backup_path(&dst, 1)).unwrap();
    let create = OpenDoc::create(dst.clone(), "new".into(), Credential::key(k), false, 5);
    assert!(matches!(create, Err(Error::Locked)));
    let open = editor(&mut app);
    assert!(matches!(open.save_as(dst.clone(), 5), Err(Error::Locked)));
    assert!(open.dirty);
    assert_eq!(open.path, src);
    assert!(matches!(acquire_lock(&src), Err(Error::Locked)));
    assert_eq!(fs::read(&dst).unwrap(), before);
    assert_eq!(fs::read(backup_path(&dst, 1)).unwrap(), backup);
    assert!(!backup_path(&dst, 2).exists());
    assert!(!storage::tmp_path(&dst).exists());
    drop(lock);
    open.save_as(src.clone(), 5).unwrap();
    assert!(!open.dirty);
    assert!(matches!(acquire_lock(&src), Err(Error::Locked)));
}

#[test]
fn save_as_io_error_keeps_source_lock_and_releases_destination() {
    let dir = TempDir::new().unwrap();
    let (mut app, src, _) = edited(&dir);
    let dst = dir.path().join("second.partner");
    fs::create_dir(storage::tmp_path(&dst)).unwrap();
    let open = editor(&mut app);
    assert!(open.save_as(dst.clone(), 5).is_err());
    assert!(open.dirty);
    assert_eq!(open.path, src);
    assert!(matches!(acquire_lock(&src), Err(Error::Locked)));
    assert!(acquire_lock(&dst).is_ok());
}

#[test]
fn multiple_recipients_can_read_but_the_editor_cannot_replace_the_file() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("shared.partner");
    let a = key();
    let b = key();
    for armored in [false, true] {
        write(&path, &[&a, &b], armored);
        let before = fs::read(&path).unwrap();
        let mut app = app();
        app.do_open_path(path.clone());
        unlock(&mut app, &a);
        assert!(editor(&mut app).read_only);
        app.actions
            .extend([Action::NewNote, Action::DeleteSelected, Action::Save]);
        app.tree_actions.push(TreeAction::Delete(1));
        frame(&mut app, &Context::default(), RawInput::default());
        let open = editor(&mut app);
        assert!(!open.dirty);
        assert_eq!(open.doc.nodes.len(), 2);
        assert!(open.save(5).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(read(&path, &b).meta.title, "Example");
    }
}

#[test]
fn save_and_save_as_preserve_the_original_armor_setting() {
    let dir = TempDir::new().unwrap();
    let k = key();
    for armored in [true, false] {
        let path = dir.path().join("source.partner");
        let copy = dir.path().join("copy.partner");
        write(&path, &[&k], armored);
        let mut app = app();
        app.config.settings.armor = !armored;
        app.do_open_path(path.clone());
        unlock(&mut app, &k);
        assert!(app.do_save());
        editor(&mut app).save_as(copy.clone(), 5).unwrap();
        for p in [path, copy] {
            assert_eq!(
                fs::read(&p).unwrap().starts_with(b"-----BEGIN AGE"),
                armored
            );
            assert_eq!(read(&p, &k).meta.title, "Example");
        }
    }
}

#[test]
fn newly_created_passphrase_document_remains_editable_after_reopening() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("created.partner");
    let mut app = app();
    let mut form = overlays::NewDocForm {
        path: Some(path.clone()),
        armor: true,
        ..Default::default()
    };
    *form.pass1 = "synthetic exercise only".into();
    *form.pass2 = form.pass1.to_string();
    app.dialog = Some(Dialog::New(form));
    app.do_create_document();
    assert!(app.screen.can_edit());
    app.do_lock();
    finish_lock(&mut app, &Context::default());
    let Screen::Unlock(form) = &mut app.screen else {
        panic!("expected unlock form")
    };
    *form.pass = "synthetic exercise only".into();
    app.do_unlock();
    assert!(app.screen.can_edit());
    assert!(app.do_save());
    assert!(fs::read(&path).unwrap().starts_with(b"-----BEGIN AGE"));
}

#[test]
fn retrying_a_failed_autosave_clears_the_warning_after_commit() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, k) = edited(&dir);
    fs::create_dir(storage::tmp_path(&path)).unwrap();
    app.last_autosave -= Duration::from_secs(31);
    app.run_timers();
    assert!(app.save_warning.is_some());
    assert!(editor(&mut app).dirty);
    assert_eq!(read(&path, &k).meta.title, "Example");
    fs::remove_dir(storage::tmp_path(&path)).unwrap();
    assert!(app.do_save());
    assert!(app.save_warning.is_none());
    assert!(!editor(&mut app).dirty);
    assert_eq!(read(&path, &k).meta.title, "revision");
}

#[test]
fn hidden_close_request_cannot_discard_unsaved_edits() {
    let dir = TempDir::new().unwrap();
    let (mut app, path, _) = edited(&dir);
    fs::create_dir(storage::tmp_path(&path)).unwrap();
    let mut input = request_close();
    input.viewports.get_mut(&ViewportId::ROOT).unwrap().occluded = Some(true);
    let output = Context::default().run_logic(&input, |ctx| {
        app.logic(ctx, &mut eframe::Frame::_new_kittest())
    });
    assert!(output.viewport_commands[&ViewportId::ROOT].contains(&ViewportCommand::CancelClose));
    assert!(editor(&mut app).dirty);
}
