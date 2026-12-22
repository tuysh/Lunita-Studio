//! The archive runs on the same serial worker as saving. Closing or switching
//! projects waits for the last committed revision, even after a late edit.
mod panel;
use super::{
    Studio,
    files::{Files, Request},
};
use crate::{Desktop, Launch};
use gpui_kit::{App, Task, WeakEntity, Window, prelude::*};
use lunita_application::{BackupKind, BackupSchedule, Failure, Result};
use panel::Center;
use std::{path::PathBuf, sync::Arc, time::Instant};

pub(super) struct Protection {
    schedule: BackupSchedule,
    running: bool,
    timer: Option<Task<()>>,
    failed_at: Option<u64>,
    manual: Option<WeakEntity<Center>>,
}

impl Protection {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            schedule: BackupSchedule::new(now),
            running: false,
            timer: None,
            failed_at: None,
            manual: None,
        }
    }
}

impl Desktop {
    pub(crate) fn show_backups(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading || self.form.is_some() || self.studio.is_some() {
            return;
        }
        Center::open(
            Origin::Welcome(cx.weak_entity()),
            Arc::clone(&self.library),
            self.prefs.backups,
            w,
            cx,
        );
    }
}

impl Studio {
    pub(super) fn show_backups(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closing || self.files.active {
            return;
        }
        Center::open(
            Origin::Project(cx.weak_entity(), self.path.clone()),
            Arc::clone(&self.library),
            self.prefs.backups,
            w,
            cx,
        );
    }

    fn manual_backup(
        &mut self,
        panel: WeakEntity<Center>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        if self.protection.running
            || self.protection.manual.is_some()
            || self.closing
            || self.files.active
        {
            return Err(Failure::Message(
                "Ya hay una operación en curso. Vuelve a intentarlo en un momento.".into(),
            ));
        }
        self.protection.manual = Some(panel);
        if self.book.read(cx).is_dirty() {
            self.save(w, cx);
        } else {
            self.checkpoint(false, w, cx);
        }
        Ok(())
    }

    pub(super) fn backup_save_failed(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = self.protection.manual.take() {
            let error =
                "No se creó la copia. Comprueba el guardado de la historia y vuelve a intentarlo.";
            _ = panel.update(cx, |p, cx| p.problem(error.into(), cx));
        }
    }

    pub(super) fn set_backups(&mut self, enabled: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.preference(cx, |p| p.backups = enabled);
        if enabled {
            self.schedule_archive(w, cx);
        } else {
            self.protection.timer = None;
        }
    }

    // Arm once per interval with edits. An idle window with no pending
    // changes never wakes to poll the archive.
    fn schedule_archive(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let guard = &mut self.protection;
        if !self.prefs.backups
            || guard.running
            || guard.timer.is_some()
            || !guard.schedule.due(
                cx.background_executor().now(),
                self.book.read(cx).revision(),
                true,
            )
        {
            return;
        }
        let delay = guard.schedule.remaining(cx.background_executor().now());
        guard.timer = Some(cx.spawn_in(w, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            _ = this.update_in(cx, |s, w, cx| {
                s.protection.timer = None;
                // If a save is pending its completion will checkpoint.
                s.checkpoint(false, w, cx);
            });
        }));
    }

    pub(super) fn checkpoint(
        &mut self,
        leaving: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let guard = &mut self.protection;
        if guard.running {
            return true;
        }
        let book = self.book.read(cx);
        if book.is_dirty() {
            return false;
        }
        let revision = book.revision();
        let now = cx.background_executor().now();
        let kind = if guard.manual.is_some() {
            BackupKind::Manual
        } else if self.prefs.backups
            && guard.schedule.due(now, revision, leaving)
            && (!leaving || guard.failed_at != Some(revision))
        {
            BackupKind::Automatic
        } else {
            self.schedule_archive(w, cx);
            return false;
        };
        guard.timer = None;
        let manual = guard.manual.take();
        guard.running = true;
        let io = self.io.clone();
        let original = self.book.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = io.run(move |repo| repo.backup(kind)).await;
            _ = this.update_in(cx, |s, w, cx| {
                if s.book != original {
                    return;
                }
                let guard = &mut s.protection;
                guard.running = false;
                let now = cx.background_executor().now();
                match result {
                    Ok(_) => {
                        guard.failed_at = None;
                        guard.schedule.completed(now, revision);
                        if let Some(panel) = manual {
                            _ = panel.update(cx, |p, cx| p.refresh(cx));
                        }
                    }
                    Err(e) => {
                        guard.schedule.failed(now);
                        let text =
                            format!("La historia está guardada. Falló la copia de seguridad. {e}");
                        if let Some(panel) = manual {
                            _ = panel.update(cx, |p, cx| p.problem(text.clone(), cx));
                        }
                        if s.closing || s.files.ready.is_some() {
                            // Show a failed final backup once. A second explicit
                            // close can still leave with a safely saved original.
                            guard.failed_at = Some(revision);
                            s.closing = false;
                            s.going_home = false;
                            s.files = Files::default();
                            s.notice = Some(format!("{text} Puedes volver a salir."));
                            cx.notify();
                            return;
                        }
                        s.notice = Some(text);
                    }
                }
                s.schedule_archive(w, cx);
                if s.closing {
                    s.finish_close(w, cx);
                } else if s.files.ready.is_some() {
                    s.advance_files(false, w, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
        true
    }
}

#[derive(Clone)]
enum Origin {
    Welcome(WeakEntity<Desktop>),
    Project(WeakEntity<Studio>, PathBuf),
}

impl Origin {
    fn set_enabled(&self, enabled: bool, w: &mut Window, cx: &mut App) {
        match self {
            Self::Welcome(weak) => {
                _ = weak.update(cx, |desktop, cx| {
                    desktop.prefs.backups = enabled;
                    desktop.writer.save(&desktop.prefs, cx);
                });
            }
            Self::Project(weak, _) => {
                _ = weak.update(cx, |s, cx| {
                    s.set_backups(enabled, w, cx);
                });
            }
        }
    }

    fn open_project(&self, path: PathBuf, w: &mut Window, cx: &mut App) -> Result<()> {
        match self {
            Self::Welcome(weak) => weak.update(cx, |d, cx| {
                d.launch(Launch::Recent(path), w, cx);
                Ok(())
            }),
            Self::Project(weak, _) => weak.update(cx, |s, cx| s.submit(Request::open(path), w, cx)),
        }
        .map_err(|_| Failure::Disconnected)?
    }
}
