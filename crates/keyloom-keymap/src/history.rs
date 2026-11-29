//! Snapshots of keymap bytes.
//!
//! Undo and redo put an earlier or later copy of the file text back. The
//! text is the file, so comments and `#include` lines come back with it.

use crate::error::ParseError;
use crate::keymap::KeymapFile;

const MAX_SNAPSHOTS: usize = 100;

/// What an undo or redo did to the keymap bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryStep {
    /// The keymap bytes are now that snapshot.
    Restored,
    /// There was no snapshot to apply.
    End,
}

/// Earlier and later keymap texts. The current text lives on the file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EditHistory {
    past: Vec<String>,
    future: Vec<String>,
}

impl EditHistory {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Remember `before` when an edit produced different bytes.
    ///
    /// A real change drops the redo branch. Remembering the same bytes does
    /// not. Only the newest 100 edits stay.
    pub fn record(&mut self, before: &str, after: &str) {
        if before == after {
            return;
        }
        self.past.push(before.to_owned());
        if self.past.len() > MAX_SNAPSHOTS {
            let overflow = self.past.len() - MAX_SNAPSHOTS;
            self.past.drain(0..overflow);
        }
        self.future.clear();
    }

    #[must_use]
    pub fn undo_available(&self) -> usize {
        self.past.len()
    }

    #[must_use]
    pub fn redo_available(&self) -> usize {
        self.future.len()
    }

    pub fn undo(&mut self, file: &mut KeymapFile) -> Result<HistoryStep, ParseError> {
        step(file, &mut self.past, &mut self.future)
    }

    pub fn redo(&mut self, file: &mut KeymapFile) -> Result<HistoryStep, ParseError> {
        step(file, &mut self.future, &mut self.past)
    }
}

fn step(
    file: &mut KeymapFile,
    from: &mut Vec<String>,
    onto: &mut Vec<String>,
) -> Result<HistoryStep, ParseError> {
    let Some(snapshot) = from.pop() else {
        return Ok(HistoryStep::End);
    };
    let current = file.source().to_owned();
    // Drop a snapshot that does not parse. The bytes on `file` stay put.
    file.restore(&snapshot)?;
    onto.push(current);
    Ok(HistoryStep::Restored)
}
