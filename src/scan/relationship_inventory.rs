use std::collections::BTreeSet;

use crate::forges::IssueAvailability;
use crate::records::IssueRecord;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RelationshipInventory {
    confirmed: BTreeSet<u64>,
    unavailable: BTreeSet<u64>,
    recovered: BTreeSet<u64>,
    checks: usize,
}

impl RelationshipInventory {
    pub(crate) fn collect(
        issues: &[IssueRecord],
        previous: &BTreeSet<u64>,
        mut verify: impl FnMut(u64) -> Result<IssueAvailability, String>,
    ) -> Result<Self, String> {
        let present = issues
            .iter()
            .map(|issue| issue.metadata().number())
            .collect::<BTreeSet<_>>();

        let references = issues
            .iter()
            .flat_map(|issue| issue.relationships().references())
            .filter(|number| *number > 0)
            .collect::<BTreeSet<_>>();

        let mut inventory = Self::default();
        let mut supported = true;

        for number in references {
            if present.contains(&number) {
                continue;
            }

            if previous.contains(&number) {
                inventory.confirmed.insert(number);
                continue;
            }

            if !supported {
                inventory.unavailable.insert(number);
                continue;
            }

            match verify(number)? {
                IssueAvailability::Deleted => {
                    inventory.checks += 1;
                    inventory.confirmed.insert(number);
                }
                IssueAvailability::Unavailable => {
                    inventory.checks += 1;
                    inventory.unavailable.insert(number);
                }
                IssueAvailability::Present => {
                    inventory.checks += 1;
                    inventory.recovered.insert(number);
                }
                IssueAvailability::Unsupported => {
                    supported = false;
                    inventory.unavailable.insert(number);
                }
            }
        }

        Ok(inventory)
    }

    pub(crate) fn confirmed(&self) -> &BTreeSet<u64> {
        &self.confirmed
    }

    pub(crate) fn unavailable(&self) -> &BTreeSet<u64> {
        &self.unavailable
    }

    pub(crate) fn recovered(&self) -> &BTreeSet<u64> {
        &self.recovered
    }

    pub(crate) fn checks(&self) -> usize {
        self.checks
    }
}
