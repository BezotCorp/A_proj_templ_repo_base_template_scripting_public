use std::cell::RefCell;

use crate::actions::{Action, ActionExecutor};

#[derive(Default)]
pub(in crate::actions::tests) struct RecordingExecutor {
    calls: RefCell<Vec<(String, Action)>>,
    failure_at: Option<usize>,
}

impl RecordingExecutor {
    pub(in crate::actions::tests) fn failing_at(index: usize) -> Self {
        Self {
            failure_at: Some(index),
            ..Self::default()
        }
    }

    pub(in crate::actions::tests) fn calls(&self) -> Vec<(String, Action)> {
        self.calls.borrow().clone()
    }
}

impl ActionExecutor for RecordingExecutor {
    fn execute(&self, repo: &str, action: &Action) -> Result<(), String> {
        let mut calls = self.calls.borrow_mut();
        let index = calls.len();

        calls.push((repo.to_string(), action.clone()));

        if self.failure_at == Some(index) {
            return Err("Execution failed.".to_string());
        }

        Ok(())
    }
}
