//! Share the queue between Home and every project. Slow older writes can
//! never overwrite a later preference, even during a project change.
use gpui_kit::{App, Task};
use lunita_application::{Preferences, SharedLibrary};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone)]
pub(crate) struct SettingsWriter {
    pending: Rc<Cell<Option<Task<()>>>>,
    generation: Arc<AtomicU64>,
    library: SharedLibrary,
}

impl SettingsWriter {
    pub fn new(library: SharedLibrary, cx: &App) -> Self {
        let pending = Rc::new(Cell::new(None::<Task<()>>));
        let queue = Rc::clone(&pending);
        cx.on_app_quit(move |_| {
            let task = queue.take();
            async move {
                if let Some(task) = task {
                    task.await;
                }
            }
        })
        .detach();
        Self {
            pending,
            generation: Arc::default(),
            library,
        }
    }

    pub fn save(&self, value: &Preferences, cx: &App) {
        let version = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let counter = Arc::clone(&self.generation);
        let previous = self.pending.take();
        let prefs = value.clone();
        let lib = Arc::clone(&self.library);
        self.pending
            .set(Some(cx.background_executor().spawn(async move {
                if let Some(previous) = previous {
                    previous.await;
                }
                if version == counter.load(Ordering::Relaxed)
                    && let Err(err) = lib.save_preferences(&prefs)
                {
                    eprintln!("Error al guardar preferencias. {err}");
                }
            })));
    }
}
