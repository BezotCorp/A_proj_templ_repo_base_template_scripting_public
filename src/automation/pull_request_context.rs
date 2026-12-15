use crate::forges::ForgeConfig;

pub(crate) struct PullRequestContext {
    forge: ForgeConfig,
    repository: String,
    head: String,
    base: String,
    title: String,
    expected_head: Option<String>,
}

impl PullRequestContext {
    pub(crate) fn new(
        forge: ForgeConfig,
        repository: String,
        head: String,
        base: String,
        title: String,
        expected_head: Option<String>,
    ) -> Self {
        Self {
            forge,
            repository,
            head,
            base,
            title,
            expected_head,
        }
    }

    pub(crate) fn forge(&self) -> &ForgeConfig {
        &self.forge
    }

    pub(crate) fn repository(&self) -> &str {
        &self.repository
    }

    pub(crate) fn head(&self) -> &str {
        &self.head
    }

    pub(crate) fn base(&self) -> &str {
        &self.base
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn expected_head(&self) -> Option<&str> {
        self.expected_head.as_deref()
    }
}
