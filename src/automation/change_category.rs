#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum ChangeCategory {
    Rust,
    JavaScript,
    Documentation,
    Workflows,
    Shell,
    Workspace,
    Configuration,
    Assets,
    Other,
}

impl ChangeCategory {
    pub(crate) fn classify(path: &str) -> Self {
        let name = path.rsplit('/').next().unwrap_or(path);

        if path.starts_with(".github/workflows/")
            || path.starts_with(".gitea/workflows/")
            || path.starts_with(".forgejo/workflows/")
            || path.starts_with(".github/actions/")
        {
            Self::Workflows
        } else if path.starts_with("docs/")
            || path.starts_with("documentation/")
            || path.starts_with(".github/documentation/")
            || path.ends_with(".md")
            || path.ends_with(".mdx")
            || path.ends_with(".rst")
        {
            Self::Documentation
        } else if matches!(
            name,
            "Cargo.toml"
                | "Cargo.lock"
                | "package.json"
                | "package-lock.json"
                | "pnpm-lock.yaml"
                | "pnpm-workspace.yaml"
                | "yarn.lock"
                | "rust-toolchain"
                | "rust-toolchain.toml"
        ) || path.starts_with(".cargo/")
        {
            Self::Workspace
        } else if path.ends_with(".rs") {
            Self::Rust
        } else if matches!(
            name.rsplit_once('.').map(|(_, extension)| extension),
            Some("js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts")
        ) {
            Self::JavaScript
        } else if path.ends_with(".sh")
            || path.ends_with(".bash")
            || path.ends_with(".zsh")
            || path.ends_with(".ps1")
            || path.starts_with(".githooks/")
        {
            Self::Shell
        } else if matches!(
            name.rsplit_once('.').map(|(_, extension)| extension),
            Some("toml" | "yaml" | "yml" | "ron" | "json" | "ini" | "conf")
        ) || matches!(
            name,
            ".gitignore" | ".gitattributes" | ".editorconfig" | "Dockerfile"
        ) {
            Self::Configuration
        } else if matches!(
            name.rsplit_once('.').map(|(_, extension)| extension),
            Some("png" | "jpg" | "jpeg" | "svg" | "webp" | "ico" | "gif" | "woff" | "woff2")
        ) {
            Self::Assets
        } else {
            Self::Other
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::JavaScript => "JavaScript / TypeScript",
            Self::Documentation => "Documentation",
            Self::Workflows => "Workflows",
            Self::Shell => "Shell",
            Self::Workspace => "Workspace",
            Self::Configuration => "Configuration",
            Self::Assets => "Assets",
            Self::Other => "Other",
        }
    }
}
