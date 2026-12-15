use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::records::IssueParent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub(crate) struct IssueRelationships {
    #[serde(default)]
    schema: u32,
    parent: IssueParent,
    tasks: BTreeSet<u64>,
    #[serde(default)]
    deleted_references: BTreeSet<u64>,
}

impl IssueRelationships {
    const RELATIONSHIP_SCHEMA: u32 = 1;

    pub(crate) fn requires_refresh(&self) -> bool {
        self.schema != Self::RELATIONSHIP_SCHEMA || !self.parent.is_collected()
    }

    pub(crate) fn parse(body: &str) -> Self {
        let mut parent = IssueParent::Unspecified;
        let mut tasks = BTreeSet::new();
        let mut fence: Option<(u8, usize)> = None;
        let mut comment = false;
        let mut hierarchy_section = false;
        let mut awaiting_parent = false;
        let mut declarations = 0usize;

        for raw in body.lines() {
            let line = raw.trim();

            if let Some((character, length)) = fence {
                let count = line.bytes().take_while(|byte| *byte == character).count();

                if count >= length && line[count..].trim().is_empty() {
                    fence = None;
                }

                continue;
            }

            if comment {
                if line.contains("-->") {
                    comment = false;
                }

                continue;
            }

            if line.starts_with("<!--") {
                comment = !line.contains("-->");
                continue;
            }

            if raw.starts_with("    ") || raw.starts_with('\t') {
                continue;
            }

            if let Some(character @ (b'`' | b'~')) = line.bytes().next() {
                let length = line.bytes().take_while(|byte| *byte == character).count();

                if length >= 3 {
                    fence = Some((character, length));
                    continue;
                }
            }

            if line.is_empty() || line.starts_with('>') {
                continue;
            }

            if line.starts_with("## ") || line.starts_with("# ") {
                if awaiting_parent {
                    parent = IssueParent::Invalid;
                    awaiting_parent = false;
                }

                hierarchy_section = line == "## Hierarchy";
                continue;
            }

            if line
                .split_once(':')
                .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("parent"))
            {
                declarations += 1;

                if declarations > 1 {
                    parent = IssueParent::Ambiguous;
                    awaiting_parent = false;
                } else if hierarchy_section && line == "Parent:" {
                    awaiting_parent = true;
                } else {
                    parent = IssueParent::Invalid;
                    awaiting_parent = false;
                }

                continue;
            }

            if awaiting_parent {
                parent = IssueParent::parse(line);
                awaiting_parent = false;

                if parent != IssueParent::Invalid {
                    continue;
                }
            }

            if let Some(number) = Self::task_reference(line) {
                tasks.insert(number);
            }
        }

        if awaiting_parent {
            parent = IssueParent::Invalid;
        }

        Self {
            schema: Self::RELATIONSHIP_SCHEMA,
            parent,
            tasks,
            deleted_references: BTreeSet::new(),
        }
    }

    fn task_reference(line: &str) -> Option<u64> {
        let line = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("+ "))?
            .trim_start();

        let reference = line
            .strip_prefix("[ ]")
            .or_else(|| line.strip_prefix("[x]"))
            .or_else(|| line.strip_prefix("[X]"))?;

        if !reference.starts_with(char::is_whitespace) {
            return None;
        }

        let reference = reference.trim_start().strip_prefix('#')?;

        let length = reference.bytes().take_while(u8::is_ascii_digit).count();

        if length == 0 || reference.starts_with('0') {
            return None;
        }

        if let Some(next) = reference[length..].chars().next()
            && !next.is_whitespace()
            && !matches!(next, '.' | ',' | ':' | ';' | ')' | ']' | '-')
        {
            return None;
        }

        reference[..length].parse::<u64>().ok()
    }

    pub(crate) fn parent(&self) -> IssueParent {
        self.parent
    }

    pub(crate) fn tasks(&self) -> &BTreeSet<u64> {
        &self.tasks
    }

    pub(crate) fn references(&self) -> impl Iterator<Item = u64> + '_ {
        self.parent
            .reference()
            .into_iter()
            .chain(self.tasks.iter().copied())
    }

    pub(crate) fn deleted_references(&self) -> &BTreeSet<u64> {
        &self.deleted_references
    }

    pub(crate) fn refresh_deleted_references(&mut self, confirmed: &BTreeSet<u64>) {
        self.deleted_references = self
            .references()
            .filter(|number| confirmed.contains(number))
            .collect();
    }

    pub(crate) fn active_parent(&self) -> Option<u64> {
        self.parent
            .reference()
            .filter(|number| !self.deleted_references.contains(number))
    }

    pub(crate) fn active_tasks(&self) -> impl Iterator<Item = u64> + '_ {
        self.tasks.difference(&self.deleted_references).copied()
    }

    pub(crate) fn parent_was_deleted(&self) -> bool {
        self.parent
            .reference()
            .is_some_and(|number| self.deleted_references.contains(&number))
    }
}
