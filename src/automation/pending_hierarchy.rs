use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::automation::IssueEvent;
use crate::scan::ScanData;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PendingHierarchy {
    #[serde(default)]
    entries: BTreeMap<u64, (String, BTreeSet<u64>, bool, bool)>,
}

impl PendingHierarchy {
    pub(crate) const PATH: &'static str = "pending-hierarchy.ron";

    pub(crate) fn load(value: Option<&str>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self::default());
        };

        let result: Self = ron::from_str(value)
            .map_err(|error| format!("Invalid pending hierarchy inventory: {error}"))?;

        for (number, (generation, owners, _, _)) in &result.entries {
            if *number == 0 || generation.is_empty() || owners.contains(&0) {
                return Err("Invalid pending hierarchy entry.".to_string());
            }
        }

        Ok(result)
    }

    pub(crate) fn render(&self) -> Result<String, String> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|error| format!("Cannot serialize pending hierarchy: {error}"))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn numbers(&self) -> BTreeSet<u64> {
        self.entries.keys().copied().collect()
    }

    pub(crate) fn owners(&self, number: u64) -> BTreeSet<u64> {
        self.entries
            .get(&number)
            .map(|entry| entry.1.clone())
            .unwrap_or_default()
    }

    pub(crate) fn preserves_open(&self, number: u64) -> bool {
        self.entries.get(&number).is_some_and(|entry| entry.2)
    }

    pub(crate) fn synchronizes_parent(&self, number: u64) -> bool {
        self.entries.get(&number).is_some_and(|entry| entry.3)
    }

    pub(crate) fn register(
        &mut self,
        number: u64,
        owners: BTreeSet<u64>,
        event: IssueEvent,
        generation: &str,
    ) -> Result<(), String> {
        if number == 0 || generation.is_empty() || owners.contains(&0) {
            return Err("Invalid hierarchy recovery request.".to_string());
        }

        let entry = self.entries.entry(number).or_default();

        entry.0 = generation.to_string();
        entry.1.extend(owners);

        match event {
            IssueEvent::Opened | IssueEvent::Reopened => entry.2 = true,
            IssueEvent::Closed | IssueEvent::Deleted | IssueEvent::Transferred => {
                entry.2 = false;
            }
            _ => {}
        }

        entry.3 |= event.synchronizes_parent();

        Ok(())
    }

    pub(crate) fn acknowledge(&mut self, completed: &Self) -> usize {
        let before = self.entries.len();

        self.entries
            .retain(|number, entry| completed.entries.get(number) != Some(entry));

        before - self.entries.len()
    }

    pub(crate) fn previous_owners(data: &ScanData, number: u64) -> BTreeSet<u64> {
        let mut owners = BTreeSet::new();

        for issue in data.issues() {
            let owner = issue.metadata().number();
            let relationships = issue.relationships();

            if owner == number {
                if let Some(parent) = relationships.active_parent() {
                    owners.insert(parent);
                }

                if relationships.active_tasks().next().is_some() {
                    owners.insert(owner);
                }
            }

            if relationships.active_parent() == Some(number) {
                owners.insert(number);
            }

            if relationships.active_tasks().any(|target| target == number) {
                owners.insert(owner);
            }
        }

        owners
    }
}
