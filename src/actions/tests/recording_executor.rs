use std::cell::RefCell;

use crate::actions::{Action, ActionExecutor, ActionOutcome};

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
    fn execute(&self, repo: &str, action: &Action) -> Result<ActionOutcome, String> {
        let mut calls = self.calls.borrow_mut();
        let index = calls.len();

        calls.push((repo.to_string(), action.clone()));

        if self.failure_at == Some(index) {
            return Err("Execution failed.".to_string());
        }

        match action {
            Action::MergePullRequest { .. } => Ok(ActionOutcome::PullRequestMerged),
            Action::CreatePullRequest { .. } => {
                let number = u64::try_from(index).map_err(|error| error.to_string())? + 1;

                Ok(ActionOutcome::PullRequestCreated { number })
            }
            _ => Ok(ActionOutcome::Completed),
        }
    }
}
