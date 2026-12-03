use super::{DataSourceStorage, State, TEXT_PLAIN_MIME};
use crate::data_control::Manager;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};
use wayland_client::{
    backend::{WaylandError, WeakBackend},
    protocol::wl_callback,
    Connection, Dispatch, Proxy, QueueHandle,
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

    pub(super) fn handle(&self, manager: &Manager, queue: QueueHandle<State>) -> CopyHandle {
        let backend = match manager {
            Manager::Zwlr(proxy) => proxy.backend(),
            Manager::Ext(proxy) => proxy.backend(),
        };
        CopyHandle {
            data: Arc::downgrade(&self.0),
            backend: backend.clone(),
            queue,
        }
    }
}

/// A handle to the data served by one publication, valid while at least one seat still uses it.
pub struct CopyHandle {
    data: Weak<Sources>,
    backend: WeakBackend,
    queue: QueueHandle<State>,
}

impl CopyHandle {
    /// Releases the matching payload and requests a fresh empty text offer on its active seats.
    pub fn clear_if_matches(&self, mime: &str, marker: &[u8]) -> Result<bool, WaylandError> {
        let Some(shared) = self.data.upgrade() else {
            return Ok(false);
        };
        let mut sources = shared.lock().unwrap();
        if !sources
            .get(mime)
            .is_some_and(|data| data.0.as_ref() == marker)
        {
            return Ok(false);
        }
        sources.retain(|name, _| name == mime);
        drop(sources);
        let Some(backend) = self.backend.upgrade() else {
            return Ok(false);
        };
        let conn = Connection::from_backend(backend);
        // Process cancellations already sent by the compositor before replacing any selection.
        conn.display().sync(&self.queue, mime.to_owned());
        conn.flush()?;
        Ok(true)
    }
}

impl Dispatch<wl_callback::WlCallback, String> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        marker_mime: &String,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        for selection in state.selections.iter_mut().filter(|s| s.source.is_alive()) {
            let empty = state.common.clipboard_manager.create_data_source(queue);
            empty.offer(TEXT_PLAIN_MIME.to_owned());
            empty.offer(marker_mime.clone());
            if selection.primary {
                selection.device.set_primary_selection(Some(&empty));
            } else {
                selection.device.set_selection(Some(&empty));
            }
            selection.source = empty;
        }
    }
}
