/// Validation of supported Git branch names.
pub(crate) struct BranchName;

impl BranchName {
    pub(crate) fn validate(name: &str) -> Result<(), String> {
        let valid = !name.is_empty()
            && name != "@"
            && !name.starts_with(['-', '/'])
            && !name.ends_with(['/', '.'])
            && !name.contains("..")
            && !name.contains("//")
            && !name.contains("@{")
            && !name.starts_with("refs/")
            && name.split('/').all(|segment| {
                !segment.is_empty() && !segment.starts_with('.') && !segment.ends_with(".lock")
            })
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '/')
            });

        if valid {
            Ok(())
        } else {
            Err(format!("Invalid branch name '{name}'."))
        }
    }
}
