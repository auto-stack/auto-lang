//! Local APE package storage and the editor.syntax/v1 contract.
#[cfg(feature = "av")]
pub mod av;
pub mod store;
pub use store::{Catalog, Command, Package, PackageStore, Payload};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;

pub const SYNTAX_POINT: &str = "editor.syntax/v1";
pub const MAX_DOCUMENT_BYTES: usize = 128 * 1024;
pub const MAX_RULES: usize = 64;
pub const MAX_TOKENS: usize = 4096;
pub const MAX_QUERY_BYTES: usize = 64 * 1024;
pub const MAX_QUERY_DEPTH: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ape.io: {0}")]
    Io(#[from] io::Error),
    #[error("ape.manifest: {0}")]
    Manifest(String),
    #[error("ape.compatibility: {0}")]
    Compatibility(String),
    #[error("ape.integrity: payload digest mismatch")]
    Integrity,
    #[error("ape.resource: {0}")]
    Resource(String),
    #[error("ape.budget: {0}")]
    Budget(&'static str),
    #[error("ape.code: {0}")]
    Code(String),
    #[error("ape.result: invalid token sequence")]
    Result,
    #[error("ape.conflict: {0}")]
    Conflict(String),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Keyword,
    Constant,
    Number,
    String,
    Comment,
    Function,
    Type,
    Variable,
    Punctuation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub category: Category,
}

pub fn validate_tokens(text: &str, tokens: &[Token]) -> Result<(), Error> {
    if tokens.len() > MAX_TOKENS {
        return Err(Error::Budget("tokens"));
    }
    let mut previous_end = 0;
    for token in tokens {
        if previous_end > token.start
            || token.start >= token.end
            || !text.is_char_boundary(token.start)
            || !text.is_char_boundary(token.end)
        {
            return Err(Error::Result);
        }
        previous_end = token.end;
    }
    Ok(())
}

/// Validate a Tree-sitter highlight query payload before host compilation.
pub fn validate_query_source(bytes: &[u8]) -> Result<&str, Error> {
    if bytes.is_empty() {
        return Err(Error::Resource("empty query".into()));
    }
    if bytes.len() > MAX_QUERY_BYTES {
        return Err(Error::Budget("query bytes"));
    }
    if bytes.contains(&0) {
        return Err(Error::Resource("nul byte in query".into()));
    }
    let text = std::str::from_utf8(bytes).map_err(|err| Error::Resource(err.to_string()))?;
    let mut stack = Vec::new();
    let mut in_string = false;
    let mut escape = false;
    let mut in_comment = false;
    for &byte in bytes {
        if in_comment {
            if byte == b'\n' {
                in_comment = false;
            }
            continue;
        }
        if in_string {
            if escape {
                escape = false;
            } else if byte == b'\\' {
                escape = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b';' => in_comment = true,
            b'"' => in_string = true,
            b'(' | b'[' => {
                stack.push(byte);
                if stack.len() > MAX_QUERY_DEPTH {
                    return Err(Error::Budget("query depth"));
                }
            }
            b')' => {
                if stack.pop() != Some(b'(') {
                    return Err(Error::Resource("malformed query".into()));
                }
            }
            b']' => {
                if stack.pop() != Some(b'[') {
                    return Err(Error::Resource("malformed query".into()));
                }
            }
            _ => {}
        }
    }
    if in_string || !stack.is_empty() {
        return Err(Error::Resource("malformed query".into()));
    }
    Ok(text)
}

/// Whole-word literal rules. Work is bounded by the number of input bytes
/// and logarithmic lookup in a capped table.
pub struct Rules(BTreeMap<String, Category>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    word: String,
    category: Category,
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

impl Rules {
    pub const MAX_BYTES: usize = 8192;

    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > Self::MAX_BYTES {
            return Err(Error::Budget("rule bytes"));
        }
        let rules: Vec<Rule> =
            serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if rules.len() > MAX_RULES {
            return Err(Error::Budget("rules"));
        }
        let mut result = BTreeMap::new();
        for Rule { word, category } in rules {
            if word.is_empty() || word.len() > 64 || !word.chars().all(word_char) {
                return Err(Error::Resource("invalid literal".into()));
            }
            if result.insert(word, category).is_some() {
                return Err(Error::Resource("duplicate literal".into()));
            }
        }
        Ok(Self(result))
    }

    pub fn highlight(&self, text: &str) -> Result<Vec<Token>, Error> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Budget("document bytes"));
        }
        let mut tokens = Vec::new();
        let mut start = None;
        for (end, ch) in text.char_indices().chain([(text.len(), '\0')]) {
            if word_char(ch) {
                start.get_or_insert(end);
                continue;
            }
            if let Some(start) = start.take() {
                if let Some(&category) = self.0.get(&text[start..end]) {
                    if tokens.len() == MAX_TOKENS {
                        return Err(Error::Budget("tokens"));
                    }
                    tokens.push(Token {
                        start,
                        end,
                        category,
                    });
                }
            }
        }
        validate_tokens(text, &tokens)?;
        Ok(tokens)
    }
}

/// An admitted implementation owned by the syntax worker.
pub struct Provider(ProviderImpl);

enum ProviderImpl {
    Resource(Rules),
    #[cfg(feature = "av")]
    Code(av::CodeProvider),
}

impl Provider {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let provider = match payload {
            Payload::Resource => ProviderImpl::Resource(Rules::parse(bytes)?),
            #[cfg(feature = "av")]
            Payload::Source => {
                ProviderImpl::Code(av::CodeProvider::load(&av::compile_abc(bytes)?)?)
            }
            #[cfg(feature = "av")]
            Payload::Abc => ProviderImpl::Code(av::CodeProvider::load(bytes)?),
            #[cfg(not(feature = "av"))]
            Payload::Source | Payload::Abc => {
                return Err(Error::Compatibility("AV provider not enabled".into()));
            }
            Payload::TreesitterQuery => {
                return Err(Error::Compatibility(
                    "host tree-sitter parser adapter required".into(),
                ));
            }
        };
        Ok(Self(provider))
    }

    pub fn highlight(&self, text: &str) -> Result<Vec<Token>, Error> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Budget("document bytes"));
        }
        match &self.0 {
            ProviderImpl::Resource(rules) => rules.highlight(text),
            #[cfg(feature = "av")]
            ProviderImpl::Code(code) => code.highlight(text),
        }
    }
}

#[cfg(test)]
mod tests;
