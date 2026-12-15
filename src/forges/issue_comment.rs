use std::ops::ControlFlow;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::forges::{ForgeError, ManagedCommentClient, RepoPath};

#[derive(Deserialize)]
pub(crate) struct IssueComment {
    id: u64,
    body: String,
    user: Option<Value>,
}

impl IssueComment {
    pub(crate) fn update_existing(
        client: &dyn ManagedCommentClient,
        repo: &str,
        number: u64,
        marker: &str,
        body: &str,
    ) -> Result<(), ForgeError> {
        Self::synchronize_with_policy(client, repo, number, marker, body, false)
    }

    pub(crate) fn synchronize(
        client: &dyn ManagedCommentClient,
        repo: &str,
        number: u64,
        marker: &str,
        body: &str,
    ) -> Result<(), ForgeError> {
        Self::synchronize_with_policy(client, repo, number, marker, body, true)
    }

    fn synchronize_with_policy(
        client: &dyn ManagedCommentClient,
        repo: &str,
        number: u64,
        marker: &str,
        body: &str,
        create_if_missing: bool,
    ) -> Result<(), ForgeError> {
        let repo = RepoPath::parse(repo)?;

        if number == 0 {
            return Err(ForgeError::malformed("Invalid issue number"));
        }

        if marker.trim().is_empty()
            || marker.contains(['\n', '\r'])
            || !body.lines().any(|line| line.trim() == marker)
        {
            return Err(ForgeError::malformed(
                "Managed comments require a standalone marker",
            ));
        }

        let repo = repo.as_str();
        let transport = client.comment_transport();
        let listing = client.comment_listing(repo, number);

        let mut existing = None;

        transport.pages(&listing, &mut |page| {
            for value in page {
                let comment = serde_json::from_value::<Self>(value).map_err(|error| {
                    ForgeError::malformed(format!("Invalid issue comment: {error}"))
                })?;

                if !comment.contains_marker(marker) {
                    continue;
                }

                let Some(author) = comment.user.as_ref() else {
                    continue;
                };

                if !client.owns_comment(author)? {
                    continue;
                }

                if comment.id == 0 {
                    return Err(ForgeError::malformed(
                        "Managed comment without a valid identifier",
                    ));
                }

                existing = Some((comment.id, comment.body == body));

                return Ok(ControlFlow::Break(()));
            }

            Ok(ControlFlow::Continue(()))
        })?;

        match existing {
            Some((_, true)) => Ok(()),
            Some((id, false)) => transport.patch(
                &format!("repos/{repo}/issues/comments/{id}"),
                &json!({ "body": body }),
            ),
            None if !create_if_missing => Ok(()),
            None => transport.post(
                &format!("repos/{repo}/issues/{number}/comments"),
                &json!({ "body": body }),
            ),
        }
    }

    fn contains_marker(&self, marker: &str) -> bool {
        self.body.lines().any(|line| line.trim() == marker)
    }
}
