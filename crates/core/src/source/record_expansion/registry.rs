//! Validate persistent keys before any slot or lookup method is emitted.
use super::{components, error, registry_emit, Diagnostic, Span, TypeItem, MAX_NAME};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Entry {
    pub id: i32,
    pub names: Vec<String>,
}

pub(in crate::source) struct Registry {
    pub imports: Vec<String>,
    entries: Vec<Entry>,
}

fn invalid(message: &str, span: Span) -> Diagnostic {
    error("source.cte.registry", message, span)
}

fn duplicate(span: Span) -> Diagnostic {
    error(
        "source.cte.duplicate",
        "duplicate or reserved entity ID, name or type",
        span,
    )
}

fn limit(span: Span) -> Diagnostic {
    error(
        "source.cte.budget",
        "ct_registry exceeds its type, ledger or name limit",
        span,
    )
}

fn check_name(name: &str, primary: bool, span: Span) -> Result<(), Diagnostic> {
    if name.len() > MAX_NAME - "data_".len() {
        return Err(limit(span));
    }
    if name.is_empty()
        || !name.as_bytes()[0].is_ascii_alphabetic()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || (!primary && c == b'-'))
    {
        return Err(invalid("expected an ASCII entity key or alias", span));
    }
    Ok(())
}

fn ledger(text: &str, span: Span) -> Result<BTreeMap<&str, i32>, Diagnostic> {
    if text.len() > 256 * (MAX_NAME + 1) {
        return Err(limit(span));
    }
    let mut keys = BTreeMap::new();
    let mut used = BTreeSet::new();
    for token in text.split_ascii_whitespace() {
        let Some((number, key)) = token.split_once('=') else {
            return Err(invalid("expected space-separated id=key entries", span));
        };
        let Some(id) = number
            .parse::<u8>()
            .ok()
            .filter(|id| id.to_string() == number)
        else {
            return Err(invalid(
                "expected canonical decimal ID from 0 through 255",
                span,
            ));
        };
        check_name(key, true, span)?;
        if !used.insert(id) || keys.insert(key, i32::from(id)).is_some() {
            return Err(duplicate(span));
        }
    }
    Ok(keys)
}

pub(super) fn parse(
    history: &str,
    declarations: &[[String; 2]],
    span: Span,
) -> Result<Registry, Diagnostic> {
    if !(1..=8).contains(&declarations.len()) {
        return Err(limit(span));
    }
    let keys = ledger(history, span)?;
    let mut active = BTreeSet::new();
    let mut imports = Vec::new();
    let mut entries = Vec::new();
    for [import, tokens] in declarations {
        imports.push(components::identifier(import, span)?);
        if tokens.len() > 8 * (MAX_NAME + 1) {
            return Err(limit(span));
        }
        let mut names = Vec::new();
        for token in tokens.split_ascii_whitespace() {
            if names.len() >= 8 {
                return Err(limit(span));
            }
            let primary = names.is_empty();
            check_name(token, primary, span)?;
            // Inactive keys stay reserved, even against an active alias.
            if (!primary && keys.contains_key(token)) || !active.insert(token) {
                return Err(duplicate(span));
            }
            names.push(token.to_owned());
        }
        let Some(id) = names.first().and_then(|key| keys.get(key.as_str())) else {
            return Err(invalid(
                "active type requires a primary key in the ID ledger",
                span,
            ));
        };
        entries.push(Entry { id: *id, names });
    }
    Ok(Registry { imports, entries })
}

impl Registry {
    pub(in crate::source) fn populate<'a>(
        &self,
        target: &mut TypeItem,
        symbols: &[String],
        lookup: impl Fn(&str) -> Option<&'a TypeItem>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let mut seen = BTreeSet::new();
        let mut live = Vec::new();
        for (entry, symbol) in self.entries.iter().zip(symbols) {
            if !seen.insert(symbol) {
                return Err(duplicate(span));
            }
            let entity =
                lookup(symbol).ok_or_else(|| invalid("expected a ct_entity output", span))?;
            live.push((entry, entity));
        }
        // Import and declaration order do not affect the slot layout.
        live.sort_by_key(|(entry, _)| entry.id);
        registry_emit::generate(target, &live, span)
    }
}
