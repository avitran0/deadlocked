use std::{collections::HashSet, sync::LazyLock};

use utils::Mutex;

#[derive(Clone)]
pub struct AppError {
    pub id: String,
    pub title: String,
    pub message: String,
    pub details: Option<String>,
    pub fixes: Vec<String>,
}

impl AppError {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            message: message.into(),
            details: None,
            fixes: Vec::new(),
        }
    }

    pub fn details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn fix(mut self, fix: impl Into<String>) -> Self {
        self.fixes.push(fix.into());
        self
    }
}

pub enum ErrorEvent {
    Show(AppError),
    Resolve(String),
}

#[derive(Default)]
struct Sink {
    active: HashSet<String>,
    events: Vec<ErrorEvent>,
}

static SINK: LazyLock<Mutex<Sink>> = LazyLock::new(Mutex::default);

// the shared sink lets worker threads report errors without depending on the ui channel
pub fn report(error: AppError) {
    let mut sink = SINK.lock();
    // keep persistent failures from adding the same popup on every retry
    if !sink.active.insert(error.id.clone()) {
        return;
    }
    utils::error!("{}: {}", error.title, error.message);
    sink.events.push(ErrorEvent::Show(error));
}

pub fn resolve(id: &str) {
    let mut sink = SINK.lock();
    if sink.active.remove(id) {
        sink.events.push(ErrorEvent::Resolve(id.to_owned()));
    }
}

pub fn drain() -> Vec<ErrorEvent> {
    std::mem::take(&mut SINK.lock().events)
}
