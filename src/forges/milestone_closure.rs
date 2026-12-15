use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::actions::ActionOutcome;
use crate::forges::{ForgeError, RepoPath, Transport};

pub(crate) struct MilestoneClosure;

impl MilestoneClosure {
    fn number(value: &Value, field: &str) -> Result<u64, ForgeError> {
        value
            .get(field)
            .and_then(Value::as_u64)
            .filter(|number| *number > 0)
            .ok_or_else(|| ForgeError::malformed(format!("Invalid milestone {field}")))
    }

    fn count(value: &Value, field: &str) -> Result<u64, ForgeError> {
        value
            .get(field)
            .and_then(Value::as_u64)
            .ok_or_else(|| ForgeError::malformed(format!("Invalid milestone {field}")))
    }

    pub(crate) fn eligible(value: &Value) -> Result<bool, ForgeError> {
        let open = Self::count(value, "open_issues")?;
        let closed = Self::count(value, "closed_issues")?;

        match value.get("state").and_then(Value::as_str) {
            Some("open") => Ok(open == 0 && closed > 0),
            Some("closed") => Ok(false),
            _ => Err(ForgeError::malformed("Invalid milestone state")),
        }
    }

    pub(crate) fn candidates(
        transport: &Transport,
        repo: &str,
        github: bool,
    ) -> Result<Vec<(u64, u64)>, ForgeError> {
        let repo = RepoPath::parse(repo)?;
        let pagination = if github { "per_page=100" } else { "limit=100" };

        let path = format!("repos/{}/milestones?state=open&{pagination}", repo.as_str(),);

        let mut candidates = BTreeMap::new();
        let mut identities = BTreeMap::new();

        for value in transport.all(&path)? {
            let id = Self::number(&value, "id")?;
            let number = if github {
                Self::number(&value, "number")?
            } else {
                id
            };

            if identities.insert(number, id).is_some() {
                return Err(ForgeError::malformed(
                    "Duplicate milestone in paginated inventory",
                ));
            }

            if Self::eligible(&value)? {
                candidates.insert(number, id);
            }
        }

        Ok(candidates.into_iter().collect())
    }

    fn verify(value: &Value, number: u64, id: u64, github: bool) -> Result<(), ForgeError> {
        if number == 0 || id == 0 || Self::number(value, "id")? != id {
            return Err(ForgeError::malformed("Unexpected milestone identity"));
        }

        if github && Self::number(value, "number")? != number {
            return Err(ForgeError::malformed("Unexpected milestone number"));
        }

        if !github && number != id {
            return Err(ForgeError::malformed("Invalid Gitea milestone identity"));
        }

        Ok(())
    }

    pub(crate) fn execute(
        transport: &Transport,
        repo: &str,
        number: u64,
        id: u64,
        github: bool,
    ) -> Result<ActionOutcome, ForgeError> {
        let repo = RepoPath::parse(repo)?;

        if number == 0 || id == 0 {
            return Err(ForgeError::malformed("Invalid milestone closure target"));
        }

        let path = format!("repos/{}/milestones/{number}", repo.as_str());
        let current = transport.get(&path)?;

        Self::verify(&current, number, id, github)?;

        if !Self::eligible(&current)? {
            return Ok(ActionOutcome::MilestonePreserved);
        }

        let response = transport.patch_json(&path, &json!({ "state": "closed" }))?;

        Self::verify(&response, number, id, github)?;

        if response.get("state").and_then(Value::as_str) != Some("closed") {
            return Err(ForgeError::malformed(
                "The forge did not confirm milestone closure",
            ));
        }

        Ok(ActionOutcome::MilestoneClosed)
    }
}
