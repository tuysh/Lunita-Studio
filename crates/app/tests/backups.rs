//! Exercise real archives and the asynchronous save/close gate with a simulated clock.
mod support;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use lunita_application::{BackupKind, Library};
use std::time::Duration;
use support::Manuscript;

#[gpui_kit::test]
fn manual_copy_flushes_pending_edits_and_recovers_to_a_distinct_file(cx: &mut TestAppContext) {
    let text = "El cuaderno de Vera 🌙.";
    let story = Manuscript::open(cx, text, 1.);
    story.act(cx, |w, cx| w.press("ctrl-alt-b", cx));
    story.act(cx, |w, cx| w.click("create-backup", cx));
    story.act(cx, |w, cx| {
        assert!(w.find(("backup-info", 0usize)).visible());
        w.click(("recover", 0usize), cx);
    });
    let catalog = story.library.backups(None).unwrap();
    assert_eq!(catalog.entries.len(), 1);
    assert_eq!(catalog.entries[0].kind, BackupKind::Manual);
    story.act(cx, |w, cx| w.click("restore-confirm", cx));
    story.act(cx, |w, cx| {
        assert!(w.try_find("restore-confirm").is_none());
        w.press("ctrl-end", cx);
        w.press("a", cx);
    });
    story.check_saved(cx, text);
    let path = story
        .library
        .default_dir()
        .join("La última marea - recuperada.lun");
    let recovered = story.library.open(&path).unwrap();
    assert_eq!(recovered.body.text(), format!("{text}a"));
}

#[gpui_kit::test]
fn last_save_is_protected_and_delete_requires_explicit_confirmation(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Una última línea.", 1.);
    story.check_saved(cx, "Una última línea.");
    let catalog = story.library.backups(None).unwrap();
    assert_eq!(catalog.entries.len(), 1);
    assert_eq!(catalog.entries[0].kind, BackupKind::Automatic);
    story.act(cx, |w, cx| w.click("home-backups", cx));
    story.act(cx, |w, cx| w.click(("remove-backup", 0usize), cx));
    story.act(cx, |w, cx| w.click("backup-back", cx));
    assert_eq!(story.library.backups(None).unwrap().entries.len(), 1);
    story.act(cx, |w, cx| w.click(("remove-backup", 0usize), cx));
    story.act(cx, |w, cx| w.click("delete-confirm", cx));
    story.act(cx, |w, _| assert!(w.find("backups-empty").visible()));
    assert!(story.library.backups(None).unwrap().entries.is_empty());
    assert_eq!(
        story.library.example().unwrap().body.text(),
        "Una última línea."
    );
}

#[gpui_kit::test]
fn one_idle_interval_archives_once_and_close_does_not_duplicate_it(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Un rato de descanso.", 1.);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    assert!(story.library.backups(None).unwrap().entries.is_empty());
    cx.executor().advance_clock(Duration::from_secs(15 * 60));
    cx.run_until_parked();
    assert_eq!(story.library.backups(None).unwrap().entries.len(), 1);
    cx.executor().advance_clock(Duration::from_secs(15 * 60));
    story.check_saved(cx, "Un rato de descanso.");
    assert_eq!(story.library.backups(None).unwrap().entries.len(), 1);
}

#[gpui_kit::test]
fn automatic_protection_switch_is_persistent_and_independent_of_saving(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Una decisión.", 1.);
    story.act(cx, |w, cx| w.press("ctrl-alt-b", cx));
    story.act(cx, |w, cx| w.click("automatic-backups", cx));
    story.act(cx, |w, cx| w.press("escape", cx));
    story.check_saved(cx, "Una decisión.");
    assert!(story.library.backups(None).unwrap().entries.is_empty());
    assert!(!story.library.preferences().unwrap().backups);
}

#[gpui_kit::test]
fn backup_failure_retains_the_original_and_allows_a_second_close(cx: &mut TestAppContext) {
    let story = Manuscript::open(cx, "Historia a salvo.", 1.);
    std::fs::write(story.library.backup_dir(), "ocupado").unwrap();
    story.act(cx, |w, cx| w.press("ctrl-shift-w", cx));
    story.act(cx, |w, _| assert!(w.try_find("home-backups").is_none()));
    story.check_saved(cx, "Historia a salvo.");
    story.act(cx, |w, _| assert!(w.find("home-backups").visible()));
}
