use crate::automation::{CommandContext, IssueHierarchy, MilestoneProgress, NativeRelationships};
use crate::commands::Command;
use crate::defaults::{FLAG_NATIVE_HIERARCHY, HIERARCHY_HELP};
use crate::forges::ForgeConfig;
use crate::scan::ScanLoader;

pub(crate) struct HierarchyReport<'a> {
    context: &'a CommandContext,
}

impl<'a> HierarchyReport<'a> {
    pub(crate) fn new(context: &'a CommandContext) -> Self {
        Self { context }
    }
}

impl Command for HierarchyReport<'_> {
    fn run(&self) -> Result<(), String> {
        let args = self.context.args();
        let data = ScanLoader::load(args)?;
        let native = if args.has_flag(FLAG_NATIVE_HIERARCHY) {
            let repo = args.resolve_repo()?;
            let config = ForgeConfig::from_args(args)?;
            let forge = config.connect().map_err(|error| error.to_string())?;

            match forge
                .native_hierarchy(&repo)
                .map_err(|error| error.to_string())?
            {
                Some(inventory) => {
                    println!("Native issue inventory: {}", inventory.len());

                    Some(NativeRelationships::compare(data.issues(), &inventory))
                }
                None => {
                    println!(
                        "Native hierarchy unavailable for this forge. Using declared relationships."
                    );

                    None
                }
            }
        } else {
            None
        };

        let hierarchy = match native.as_ref() {
            Some(relationships) => {
                println!(
                    "Matching native relationships: {}",
                    relationships.matched().len()
                );
                println!(
                    "Pending native relationships: {}",
                    relationships.pending().len()
                );

                for (child, parent) in relationships.pending() {
                    println!("  #{child} -> #{parent}: native link pending");
                }

                IssueHierarchy::build_with_native(data.issues(), Some(relationships))?
            }
            None => IssueHierarchy::build(data.issues())?,
        };
        let milestones = MilestoneProgress::collect(data.issues());

        println!("Issue hierarchy");
        println!("Collected issues: {}", data.issues().len());

        let mut parents = 0usize;
        let mut retired_relationships = 0usize;
        let mut inconsistencies = 0usize;

        for issue in data.issues() {
            let number = issue.metadata().number();
            let declaration = issue.relationships().parent();
            let relationships = issue.relationships();

            if !relationships.deleted_references().is_empty() {
                retired_relationships += relationships.deleted_references().len();

                println!(
                    "  #{number}: excluded deleted references {:?}",
                    relationships.deleted_references(),
                );
            }

            if relationships.parent_was_deleted() {
                println!(
                    "  #{number}: detached from deleted parent {}",
                    declaration.description(),
                );
            }

            if hierarchy.requirements(number).is_none() && !declaration.is_root() {
                continue;
            }

            parents += 1;

            let progress = hierarchy.progress(number);
            let complete = hierarchy.complete(number);

            println!(
                "\n#{number} [{}] {}",
                declaration.description(),
                progress.summary(),
            );

            if let Some(parent) = hierarchy.parent(number) {
                println!("  Parent: #{parent}");
            }

            println!(
                "  Direct children: {}",
                hierarchy
                    .children(number)
                    .map_or(0, |children| children.len()),
            );
            println!(
                "  Direct dependencies: {}",
                hierarchy
                    .dependencies(number)
                    .map_or(0, |dependencies| dependencies.len()),
            );
            println!("  Descendants: {}", hierarchy.descendants(number).len());
            println!(
                "  Required issues: {}",
                hierarchy.required_issues(number).len()
            );
            println!(
                "  Affected issues: {}",
                hierarchy.affected_issues(number).len()
            );

            match hierarchy.propagation_order(number) {
                Ok(order) if !order.is_empty() => {
                    println!("  Propagation order: {order:?}");
                }
                Err(error) => {
                    println!("  Propagation blocked: {error}");
                }
                _ => {}
            }
            println!("  Ancestors: {:?}", hierarchy.ancestors(number));

            if !progress.open().is_empty() {
                println!("  Open requirements: {:?}", progress.open());
            }

            if !progress.unavailable().is_empty() {
                println!("  Unavailable requirements: {:?}", progress.unavailable());
            }

            if hierarchy.subtree_has_problems(number) {
                println!("  Structural validation: blocked");
            } else if complete && issue.metadata().is_open() {
                println!("  All collected requirements are closed.");
            } else if !issue.metadata().is_open() && progress.total() > 0 && !complete {
                inconsistencies += 1;
                println!("  Closed issue with incomplete requirements.");
            } else {
                println!("  Structural validation: consistent");
            }
        }

        println!("\nIssues with requirements or root declarations: {parents}");
        println!("Retired relationships: {retired_relationships}");
        println!("Structural problems: {}", hierarchy.problems().len());

        for (number, problems) in hierarchy.problems() {
            for problem in problems {
                println!("  #{number}: {problem}");
            }
        }

        println!(
            "\nMilestones represented by collected issues: {}",
            milestones.len()
        );

        for milestone in milestones.values() {
            let state = if milestone.is_closed() {
                "closed"
            } else {
                "open"
            };

            println!(
                "  #{} {:?} [{}]: {}",
                milestone.id(),
                milestone.title(),
                state,
                milestone.progress().summary(),
            );

            if milestone.inconsistent() {
                inconsistencies += 1;
                println!("    Inconsistent milestone metadata.");
            }

            if milestone.is_closed() && !milestone.progress().complete() {
                inconsistencies += 1;
                println!("    Closed milestone with open issues.");
            }
        }

        println!("\nState inconsistencies: {inconsistencies}");

        if args.has_flag(crate::defaults::FLAG_STRICT_HIERARCHY)
            && (!hierarchy.problems().is_empty() || inconsistencies > 0)
        {
            return Err("Issue hierarchy validation failed.".to_string());
        }

        Ok(())
    }

    fn help(&self) -> &'static str {
        HIERARCHY_HELP
    }
}
