use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub(crate) enum IssueParent {
    #[default]
    Uncollected,
    Unspecified,
    Independent,
    Base,
    Epic,
    Issue(u64),
    Invalid,
    Ambiguous,
}

impl IssueParent {
    pub(crate) fn parse(value: &str) -> Self {
        let value = value.trim();

        if value == "none" {
            return Self::Independent;
        }

        if value == "base" {
            return Self::Base;
        }

        if value == "epic" {
            return Self::Epic;
        }

        let Some(number) = value.strip_prefix('#') else {
            return Self::Invalid;
        };

        if number.is_empty()
            || number.starts_with('0')
            || !number.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Self::Invalid;
        }

        match number.parse::<u64>() {
            Ok(number) if number > 0 => Self::Issue(number),
            _ => Self::Invalid,
        }
    }

    pub(crate) fn reference(self) -> Option<u64> {
        match self {
            Self::Issue(number) => Some(number),
            _ => None,
        }
    }

    pub(crate) fn is_root(self) -> bool {
        matches!(self, Self::Base | Self::Epic)
    }

    pub(crate) fn is_invalid(self) -> bool {
        matches!(self, Self::Invalid | Self::Ambiguous)
    }

    pub(crate) fn is_collected(self) -> bool {
        self != Self::Uncollected
    }

    pub(crate) fn description(self) -> String {
        match self {
            Self::Uncollected => "uncollected".to_string(),
            Self::Unspecified => "unspecified".to_string(),
            Self::Independent => "none".to_string(),
            Self::Base => "base".to_string(),
            Self::Epic => "epic".to_string(),
            Self::Issue(number) => format!("#{number}"),
            Self::Invalid => "invalid".to_string(),
            Self::Ambiguous => "ambiguous".to_string(),
        }
    }
}
