//! A check asked before each new connection: how a program with nobody at it
//! (the Standalone MCP Server, ADR-0051) stops one its user no longer allows,
//! the ones a source makes by itself to reconnect included. The app sets none.

use std::sync::Arc;

type Check = dyn Fn() -> Result<(), String> + Send + Sync;

/// The check; `Gate::default()` lets every connection through.
#[derive(Clone, Default)]
pub struct Gate(Option<Arc<Check>>);

impl Gate {
    pub fn new(check: impl Fn() -> Result<(), String> + Send + Sync + 'static) -> Self {
        Gate(Some(Arc::new(check)))
    }

    /// `Err`: why no connection may be made now.
    pub fn check(&self) -> Result<(), String> {
        self.0.as_ref().map_or(Ok(()), |check| check())
    }
}

impl std::fmt::Debug for Gate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Gate(set)" } else { "Gate(none)" })
    }
}

impl PartialEq for Gate {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for Gate {}
