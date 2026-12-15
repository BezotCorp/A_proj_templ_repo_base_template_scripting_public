use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{IssueProgress, NativeRelationships};
use crate::records::{IssueParent, IssueRecord};

pub(crate) struct IssueHierarchy<'a> {
    issues: BTreeMap<u64, &'a IssueRecord>,
    parents: BTreeMap<u64, u64>,
    children: BTreeMap<u64, BTreeSet<u64>>,
    dependencies: BTreeMap<u64, BTreeSet<u64>>,
    requirements: BTreeMap<u64, BTreeSet<u64>>,
    dependents: BTreeMap<u64, BTreeSet<u64>>,
    problems: BTreeMap<u64, BTreeSet<String>>,
}

impl<'a> IssueHierarchy<'a> {
    pub(crate) fn build(records: &'a [IssueRecord]) -> Result<Self, String> {
        Self::build_with_native(records, None)
    }

    pub(crate) fn build_with_native(
        records: &'a [IssueRecord],
        native: Option<&NativeRelationships>,
    ) -> Result<Self, String> {
        let mut hierarchy = Self {
            issues: BTreeMap::new(),
            parents: BTreeMap::new(),
            children: BTreeMap::new(),
            dependencies: BTreeMap::new(),
            requirements: BTreeMap::new(),
            dependents: BTreeMap::new(),
            problems: BTreeMap::new(),
        };

        for issue in records {
            let number = issue.metadata().number();

            if number == 0 {
                return Err("Invalid issue number in hierarchy.".to_string());
            }

            if hierarchy.issues.insert(number, issue).is_some() {
                return Err(format!("Duplicate issue #{number} in hierarchy."));
            }

            if issue.relationships().requires_refresh() {
                return Err(
                    "Issue relationships have not been collected. Run automation scan --full."
                        .to_string(),
                );
            }
        }

        for issue in records {
            let number = issue.metadata().number();
            let relationships = issue.relationships();

            match relationships.parent() {
                IssueParent::Invalid | IssueParent::Ambiguous => {
                    hierarchy.problem(
                        number,
                        format!(
                            "Invalid parent declaration: {}.",
                            relationships.parent().description(),
                        ),
                    );
                }
                IssueParent::Unspecified => {
                    hierarchy.problem(number, "Missing required parent declaration.".to_string());
                }
                _ => {}
            }

            if let Some(parent) = relationships.active_parent() {
                hierarchy.link(number, parent);
            }

            for dependency in relationships.active_tasks() {
                hierarchy.require(number, dependency);
            }
        }

        if let Some(native) = native {
            for (number, problems) in native.problems() {
                for problem in problems {
                    hierarchy.problem(*number, problem.clone());
                }
            }

            for (child, parent) in native.pending() {
                hierarchy.problem(
                    *child,
                    format!("Native link to parent #{parent} is pending."),
                );
            }
        }

        hierarchy.detect_cycles();

        Ok(hierarchy)
    }

    fn problem(&mut self, number: u64, reason: String) {
        self.problems.entry(number).or_default().insert(reason);
    }

    fn link(&mut self, child: u64, parent: u64) {
        if child == parent {
            self.problem(child, "An issue cannot be its own parent.".to_string());
            return;
        }

        if !self.issues.contains_key(&parent) {
            self.problem(child, format!("Parent #{parent} is unavailable."));
            return;
        }

        self.parents.insert(child, parent);
        self.children.entry(parent).or_default().insert(child);
        self.add_requirement(parent, child);
    }

    fn require(&mut self, owner: u64, dependency: u64) {
        if owner == dependency {
            self.problem(owner, "An issue cannot depend on itself.".to_string());
            return;
        }

        if !self.issues.contains_key(&dependency) {
            self.problem(owner, format!("Dependency #{dependency} is unavailable."));
        }

        self.dependencies
            .entry(owner)
            .or_default()
            .insert(dependency);

        self.add_requirement(owner, dependency);
    }

    fn add_requirement(&mut self, owner: u64, required: u64) {
        self.requirements.entry(owner).or_default().insert(required);
        self.dependents.entry(required).or_default().insert(owner);
    }

    fn detect_cycles(&mut self) {
        let mut finished = BTreeSet::new();
        let numbers = self.issues.keys().copied().collect::<Vec<_>>();

        for start in numbers {
            if finished.contains(&start) {
                continue;
            }

            let mut active = BTreeMap::<u64, usize>::new();
            let mut path = Vec::<u64>::new();
            let mut pending = vec![(start, false)];

            while let Some((number, leaving)) = pending.pop() {
                if leaving {
                    active.remove(&number);
                    path.pop();
                    finished.insert(number);
                    continue;
                }

                if let Some(position) = active.get(&number).copied() {
                    for member in &path[position..] {
                        self.problem(
                            *member,
                            "Cyclic parent or dependency relationship.".to_string(),
                        );
                    }

                    continue;
                }

                if finished.contains(&number) {
                    continue;
                }

                active.insert(number, path.len());
                path.push(number);
                pending.push((number, true));

                if let Some(required) = self.requirements.get(&number) {
                    for child in required.iter().rev() {
                        if self.issues.contains_key(child) {
                            pending.push((*child, false));
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn issue(&self, number: u64) -> Option<&IssueRecord> {
        self.issues.get(&number).copied()
    }

    pub(crate) fn parent(&self, child: u64) -> Option<u64> {
        self.parents.get(&child).copied()
    }

    pub(crate) fn children(&self, parent: u64) -> Option<&BTreeSet<u64>> {
        self.children.get(&parent)
    }

    pub(crate) fn dependencies(&self, number: u64) -> Option<&BTreeSet<u64>> {
        self.dependencies.get(&number)
    }

    pub(crate) fn requirements(&self, number: u64) -> Option<&BTreeSet<u64>> {
        self.requirements.get(&number)
    }

    pub(crate) fn dependents(&self, number: u64) -> Option<&BTreeSet<u64>> {
        self.dependents.get(&number)
    }

    pub(crate) fn problems(&self) -> &BTreeMap<u64, BTreeSet<String>> {
        &self.problems
    }

    pub(crate) fn progress(&self, number: u64) -> IssueProgress {
        let mut progress = IssueProgress::default();

        if let Some(required) = self.requirements(number) {
            for target in required {
                let open = self
                    .issues
                    .get(target)
                    .map(|issue| issue.metadata().is_open());

                progress.record(*target, open);
            }
        }

        progress
    }

    fn reachable(start: u64, edges: &BTreeMap<u64, BTreeSet<u64>>) -> BTreeSet<u64> {
        let mut seen = BTreeSet::from([start]);
        let mut pending = vec![start];

        while let Some(number) = pending.pop() {
            if let Some(targets) = edges.get(&number) {
                for target in targets {
                    if seen.insert(*target) {
                        pending.push(*target);
                    }
                }
            }
        }

        seen.remove(&start);
        seen
    }

    pub(crate) fn descendants(&self, parent: u64) -> BTreeSet<u64> {
        Self::reachable(parent, &self.children)
    }

    pub(crate) fn required_issues(&self, number: u64) -> BTreeSet<u64> {
        Self::reachable(number, &self.requirements)
    }

    pub(crate) fn affected_issues(&self, number: u64) -> BTreeSet<u64> {
        Self::reachable(number, &self.dependents)
    }

    pub(crate) fn subtree_has_problems(&self, number: u64) -> bool {
        self.problems.contains_key(&number)
            || self
                .required_issues(number)
                .iter()
                .any(|target| self.problems.contains_key(target))
    }

    pub(crate) fn complete(&self, number: u64) -> bool {
        if !self.issues.contains_key(&number) || self.subtree_has_problems(number) {
            return false;
        }

        let required = self.required_issues(number);

        !required.is_empty()
            && required.iter().all(|target| {
                self.issues
                    .get(target)
                    .is_some_and(|issue| !issue.metadata().is_open())
            })
    }

    pub(crate) fn ancestors(&self, child: u64) -> Vec<u64> {
        let mut ancestors = Vec::new();
        let mut visited = BTreeSet::from([child]);
        let mut current = child;

        while let Some(parent) = self.parent(current) {
            if !visited.insert(parent) {
                break;
            }

            ancestors.push(parent);
            current = parent;
        }

        ancestors
    }

    pub(crate) fn propagation_order(&self, changed: u64) -> Result<Vec<u64>, String> {
        let mut order = self.propagation_order_for(&BTreeSet::from([changed]))?;

        order.retain(|number| *number != changed);

        Ok(order)
    }

    pub(crate) fn propagation_order_for(
        &self,
        sources: &BTreeSet<u64>,
    ) -> Result<Vec<u64>, String> {
        let mut affected = BTreeSet::new();
        let mut pending = sources.clone();

        while let Some(number) = pending.pop_first() {
            if !self.issues.contains_key(&number) {
                return Err(format!("Issue #{number} is unavailable."));
            }

            if !affected.insert(number) {
                continue;
            }

            if let Some(dependents) = self.dependents(number) {
                pending.extend(
                    dependents
                        .iter()
                        .filter(|target| !affected.contains(*target))
                        .copied(),
                );
            }
        }

        let mut counts = BTreeMap::new();
        let mut ready = BTreeSet::new();

        for number in &affected {
            let count = self
                .requirements(*number)
                .map(|required| {
                    required
                        .iter()
                        .filter(|target| affected.contains(*target))
                        .count()
                })
                .unwrap_or_default();

            counts.insert(*number, count);

            if count == 0 {
                ready.insert(*number);
            }
        }

        let mut order = Vec::new();

        while let Some(number) = ready.pop_first() {
            order.push(number);

            if let Some(dependents) = self.dependents(number) {
                for dependent in dependents {
                    let Some(count) = counts.get_mut(dependent) else {
                        continue;
                    };

                    *count = count.checked_sub(1).ok_or_else(|| {
                        format!("Invalid dependency count for issue #{dependent}.")
                    })?;

                    if *count == 0 {
                        ready.insert(*dependent);
                    }
                }
            }
        }

        if order.len() != affected.len() {
            return Err(format!(
                "A dependency cycle prevents propagation from issues {sources:?}."
            ));
        }

        Ok(order)
    }
}
