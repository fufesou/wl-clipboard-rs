use super::DataSourceStorage;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

type Sources = Mutex<HashMap<String, DataSourceStorage>>;

pub(super) struct SharedSources(Arc<Sources>);

impl SharedSources {
    pub(super) fn new(sources: HashMap<String, DataSourceStorage>) -> Self {
        Self(Arc::new(Mutex::new(sources)))
    }

    pub(super) fn get(&self, mime: &str) -> Option<DataSourceStorage> {
        self.0.lock().unwrap().get(mime).cloned()
    }

    pub(super) fn handle(&self) -> CopyHandle {
        CopyHandle(Arc::downgrade(&self.0))
    }
}

/// A handle to the data served by one publication, valid while at least one seat still uses it.
pub struct CopyHandle(Weak<Sources>);

impl CopyHandle {
    /// If the marker matches, releases all other data. Existing offers then serve zero bytes for
    /// those MIME types. Selections from other publishers are never acquired or changed.
    pub fn clear_if_matches(&self, mime: &str, marker: &[u8]) -> bool {
        let Some(shared) = self.0.upgrade() else {
            return false;
        };
        let mut sources = shared.lock().unwrap();
        if !sources
            .get(mime)
            .is_some_and(|data| data.0.as_ref() == marker)
        {
            return false;
        }
        sources.retain(|name, _| name == mime);
        true
    }
}
