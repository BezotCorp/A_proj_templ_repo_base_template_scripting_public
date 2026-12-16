#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitFileChange {
    path: String,
    previous_path: Option<String>,
    additions: Option<u64>,
    deletions: Option<u64>,
}

impl GitFileChange {
    pub(crate) fn parse_all(bytes: &[u8]) -> Result<Vec<Self>, String> {
        if bytes.is_empty() {
            return Ok(Vec::new());
        }

        if bytes.last() != Some(&0) {
            return Err("Incomplete Git numstat output.".to_string());
        }

        let mut fields = bytes[..bytes.len() - 1].split(|byte| *byte == 0);
        let mut changes = Vec::new();

        while let Some(record) = fields.next() {
            let mut columns = record.splitn(3, |byte| *byte == b'\t');

            let additions = Self::parse_count(
                columns
                    .next()
                    .ok_or_else(|| "Missing Git addition count.".to_string())?,
            )?;

            let deletions = Self::parse_count(
                columns
                    .next()
                    .ok_or_else(|| "Missing Git deletion count.".to_string())?,
            )?;

            if additions.is_some() != deletions.is_some() {
                return Err("Inconsistent Git binary statistics.".to_string());
            }

            let raw_path = columns
                .next()
                .ok_or_else(|| "Missing Git change path.".to_string())?;

            let (path, previous_path) = if raw_path.is_empty() {
                let previous = fields
                    .next()
                    .ok_or_else(|| "Missing previous Git path.".to_string())?;

                let current = fields
                    .next()
                    .ok_or_else(|| "Missing renamed Git path.".to_string())?;

                (
                    Self::parse_path(current)?,
                    Some(Self::parse_path(previous)?),
                )
            } else {
                (Self::parse_path(raw_path)?, None)
            };

            changes.push(Self {
                path,
                previous_path,
                additions,
                deletions,
            });
        }

        Ok(changes)
    }

    fn parse_count(bytes: &[u8]) -> Result<Option<u64>, String> {
        if bytes == b"-" {
            return Ok(None);
        }

        if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
            return Err("Invalid Git line count.".to_string());
        }

        let value = std::str::from_utf8(bytes)
            .map_err(|error| format!("Invalid Git count encoding: {error}"))?
            .parse::<u64>()
            .map_err(|error| format!("Invalid Git line count: {error}"))?;

        Ok(Some(value))
    }

    fn parse_path(bytes: &[u8]) -> Result<String, String> {
        if bytes.is_empty() {
            return Err("Empty Git change path.".to_string());
        }

        String::from_utf8(bytes.to_vec())
            .map_err(|error| format!("Invalid Git path encoding: {error}"))
    }

    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    pub(crate) fn previous_path(&self) -> Option<&str> {
        self.previous_path.as_deref()
    }

    pub(crate) fn additions(&self) -> Option<u64> {
        self.additions
    }

    pub(crate) fn deletions(&self) -> Option<u64> {
        self.deletions
    }

    pub(crate) fn is_binary(&self) -> bool {
        self.additions.is_none()
    }
}
