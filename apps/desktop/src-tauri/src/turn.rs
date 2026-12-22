//! Stopping a reply also closes its provider stream instead of letting it run unseen.
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Default)]
pub struct Turns(Arc<AtomicU64>);
pub struct Turn {
    current: Arc<AtomicU64>,
    id: u64,
}
impl Turns {
    pub fn begin(&self) -> Turn {
        Turn {
            current: self.0.clone(),
            id: self.0.load(Ordering::Acquire),
        }
    }
    pub fn halt(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}
impl Turn {
    /// Checked on every streamed line. An error drops the response and its connection.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.current.load(Ordering::Acquire) == self.id {
            Ok(())
        } else {
            Err("cancelled")
        }
    }
}

#[tauri::command]
pub fn stop_replies(turns: tauri::State<'_, Turns>) {
    turns.halt()
}

#[test]
fn stopping_ends_running_replies_only() {
    let turns = Turns::default();
    let first = turns.begin();
    let second = turns.begin();
    assert!(first.check().is_ok() && second.check().is_ok());
    turns.halt();
    assert_eq!(first.check(), Err("cancelled"));
    assert_eq!(second.check(), Err("cancelled"));
    assert!(turns.begin().check().is_ok());
}
