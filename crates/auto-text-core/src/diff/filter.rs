//! Declarative diff filter rules executed natively in `auto-text-core`
//! (PLAN-1239 / Wave VI-A1 supply pack 供①).

use std::fmt;

use regex::{Regex, RegexBuilder};

pub const MAX_FILTER_RULES: usize = 64;
pub const MAX_FILTER_REGEX_BYTES: usize = 256;
pub const MAX_FILTER_FILE_BYTES: usize = 50 * 1024 * 1024;
pub const FILTER_REGEX_SIZE_LIMIT: usize = 256 * 1024;
pub const FILTER_REGEX_DFA_SIZE_LIMIT: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterRuleError {
    TooManyRules(usize),
    PatternTooLong { id: String, len: usize },
    EmptyCommentPrefix { id: String },
    InvalidRegex { id: String, message: String },
}

impl fmt::Display for FilterRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyRules(n) => {
                write!(f, "too many filter rules: {n} > {MAX_FILTER_RULES}")
            }
            Self::PatternTooLong { id, len } => write!(
                f,
                "filter rule `{id}` pattern too long: {len} > {MAX_FILTER_REGEX_BYTES}"
            ),
            Self::EmptyCommentPrefix { id } => {
                write!(f, "filter rule `{id}` has empty comment prefix")
            }
            Self::InvalidRegex { id, message } => {
                write!(f, "filter rule `{id}` invalid regex: {message}")
            }
        }
    }
}

impl std::error::Error for FilterRuleError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterRuleSpec {
    IgnoreLeadingTrailingWs { id: String },
    IgnoreAllWs { id: String },
    LineCommentPrefixes { id: String, prefixes: Vec<String> },
    UnimportantRegex { id: String, pattern: String },
}

/// Compiled declarative diff filter rule set.
#[derive(Debug, Default, Clone)]
pub struct FilterRuleSet {
    ignore_leading_trailing_ws: bool,
    ignore_all_ws: bool,
    comment_prefixes: Vec<String>,
    unimportant_regexes: Vec<Regex>,
}

impl FilterRuleSet {
    /// Compile and validate filter rules with bounded regex size/DFA limits.
    pub fn compile(specs: &[FilterRuleSpec]) -> Result<Self, FilterRuleError> {
        if specs.len() > MAX_FILTER_RULES {
            return Err(FilterRuleError::TooManyRules(specs.len()));
        }
        let mut set = Self::default();
        for spec in specs {
            match spec {
                FilterRuleSpec::IgnoreLeadingTrailingWs { .. } => {
                    set.ignore_leading_trailing_ws = true;
                }
                FilterRuleSpec::IgnoreAllWs { .. } => {
                    set.ignore_all_ws = true;
                }
                FilterRuleSpec::LineCommentPrefixes { id, prefixes } => {
                    if prefixes.is_empty() || prefixes.iter().any(|p| p.is_empty()) {
                        return Err(FilterRuleError::EmptyCommentPrefix { id: id.clone() });
                    }
                    set.comment_prefixes.extend(prefixes.iter().cloned());
                }
                FilterRuleSpec::UnimportantRegex { id, pattern } => {
                    if pattern.is_empty() {
                        return Err(FilterRuleError::InvalidRegex {
                            id: id.clone(),
                            message: "empty regex pattern".into(),
                        });
                    }
                    if pattern.len() > MAX_FILTER_REGEX_BYTES {
                        return Err(FilterRuleError::PatternTooLong {
                            id: id.clone(),
                            len: pattern.len(),
                        });
                    }
                    let re = RegexBuilder::new(pattern)
                        .size_limit(FILTER_REGEX_SIZE_LIMIT)
                        .dfa_size_limit(FILTER_REGEX_DFA_SIZE_LIMIT)
                        .build()
                        .map_err(|err| FilterRuleError::InvalidRegex {
                            id: id.clone(),
                            message: err.to_string(),
                        })?;
                    set.unimportant_regexes.push(re);
                }
            }
        }
        Ok(set)
    }

    pub fn is_empty(&self) -> bool {
        !self.ignore_leading_trailing_ws
            && !self.ignore_all_ws
            && self.comment_prefixes.is_empty()
            && self.unimportant_regexes.is_empty()
    }

    /// Returns `true` when a single line is wholly unimportant under the rule set.
    pub fn is_line_unimportant(&self, line: &str) -> bool {
        if self.is_empty() {
            return false;
        }
        if (self.ignore_leading_trailing_ws || self.ignore_all_ws) && line.trim().is_empty() {
            return true;
        }
        if !self.comment_prefixes.is_empty() {
            let trimmed = line.trim_start();
            if self
                .comment_prefixes
                .iter()
                .any(|prefix| trimmed.starts_with(prefix))
            {
                return true;
            }
        }
        if !self.unimportant_regexes.is_empty() {
            for re in &self.unimportant_regexes {
                if let Some(m) = re.find(line) {
                    if m.start() == 0 && m.end() == line.len() {
                        return true;
                    }
                }
            }
            let stripped = self.strip_regexes(line);
            let remaining = if self.ignore_all_ws || self.ignore_leading_trailing_ws {
                stripped.trim().is_empty()
            } else {
                stripped.is_empty()
            };
            if remaining {
                return true;
            }
        }
        false
    }

    fn strip_regexes(&self, line: &str) -> String {
        let mut s = line.to_string();
        for re in &self.unimportant_regexes {
            if re.is_match(&s) {
                s = re.replace_all(&s, "").into_owned();
            }
        }
        s
    }

    fn normalize_for_compare(&self, line: &str) -> String {
        let mut s = if self.unimportant_regexes.is_empty() {
            line.to_string()
        } else {
            self.strip_regexes(line)
        };
        if self.ignore_all_ws {
            s.retain(|c| !c.is_whitespace());
        } else if self.ignore_leading_trailing_ws {
            s = s.trim().to_string();
        }
        s
    }

    /// Returns `true` when a paired `(a_line, b_line)` difference is only due to unimportant rules.
    pub fn is_pair_unimportant(&self, a_line: &str, b_line: &str) -> bool {
        if self.is_empty() {
            return false;
        }
        if self.is_line_unimportant(a_line) && self.is_line_unimportant(b_line) {
            return true;
        }
        self.normalize_for_compare(a_line) == self.normalize_for_compare(b_line)
    }
}
