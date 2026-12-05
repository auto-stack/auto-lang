use crate::{validate_tokens, Category, Error, Token, MAX_TOKENS};
use ace_av_core::abc::{decode_abc_limited, encode_abc};
use ace_av_core::abc_verify::{verify_abc, LoadedModule};
use ace_av_core::av::{execute_entry_text, CancelFlag, ExecLimits};
use ace_av_core::contract::{
    ExecOutcome, Value, ABC_PROFILE_CLOSURES, MIR_CLOSURES_SCHEMA,
    TEXT_I32_LIST_ENTRY_CAPABILITY, TEXT_STR_ENTRY_CAPABILITY,
};
use ace_av_core::mir::{MirType, OwnerScope};
use std::time::Duration;

const MODULE: &str = "packages";
const ENTRY: &str = "d_main";
const TEXT_ENTRY: &str = "ac.runtime.text.v1";
const BYTECODE_LIMIT: usize = 256 * 1024;

pub(crate) struct CodeProvider(LoadedModule);

pub fn compile_abc(source: &[u8]) -> Result<Vec<u8>, Error> {
    if source.len() > 32768 {
        return Err(Error::Budget("source bytes"));
    }
    let source = std::str::from_utf8(source).map_err(|err| Error::Code(err.to_string()))?;
    let capabilities = [
        ace_core::source::AUTO_SOURCE_ADMISSION_CAP.to_string(),
        TEXT_ENTRY.to_string(),
    ];
    use ace_core::source::{cst::FrontBudget, packages::PackageModuleInput};
    let inputs = [PackageModuleInput {
        package: "ape-plugin".into(),
        version: "1".into(),
        id: "highlight".into(),
        source: source.into(),
        provider: None,
    }];
    let mut product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "ape-plugin::highlight",
        &capabilities,
        FrontBudget::WORK_OWNED_64MIB,
    )
    .map_err(|errors| Error::Code(format!("{errors:?}")))?;
    product.compiled.checked.require_capability(TEXT_ENTRY);
    product
        .compiled
        .checked
        .require_capability(TEXT_I32_LIST_ENTRY_CAPABILITY);
    let mir = ace_lowering::lower_checked_auto_language(&product.compiled.checked, ENTRY, 0)
        .map_err(|err| Error::Code(format!("{err:?}")))?;
    let bytes = encode_abc(&mir)
        .map_err(|err| Error::Code(err.code()))?
        .to_flat();
    CodeProvider::load(&bytes)?;
    Ok(bytes)
}

impl CodeProvider {
    pub(crate) fn load(bytes: &[u8]) -> Result<Self, Error> {
        let decoded =
            decode_abc_limited(bytes, BYTECODE_LIMIT).map_err(|err| Error::Code(err.code()))?;
        let module = &decoded.module;
        if decoded.profile != ABC_PROFILE_CLOSURES
            || module.is_unit
            || !module.host_imports.is_empty()
            || !module.imports.is_empty()
            || !module.globals.is_empty()
            || !module.init.is_empty()
            || !module
                .capabilities
                .iter()
                .any(|cap| cap == TEXT_I32_LIST_ENTRY_CAPABILITY)
        {
            return Err(Error::Code(
                "unsupported profile, host import or module state".into(),
            ));
        }
        let Some(function) = module.funcs.get(module.entry as usize) else {
            return Err(Error::Code("entry missing".into()));
        };
        let Some(signature) = module.sig_of(function.sig) else {
            return Err(Error::Code("entry signature missing".into()));
        };
        let signature_ok = match signature.params.as_slice() {
            [text] if module.types.get(*text as usize) == Some(&MirType::StrView) => {
                match module.types.get(signature.result as usize) {
                    Some(MirType::List(element)) => {
                        module.types.get(element.elem as usize) == Some(&MirType::I32)
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        if function.name != ENTRY || !module.has_text_entry_capability() || !signature_ok {
            return Err(Error::Code("expected main(input str) []int".into()));
        }
        let owner = OwnerScope {
            schema: MIR_CLOSURES_SCHEMA.into(),
            module: MODULE.into(),
        };
        let loaded = verify_abc(decoded, &owner).map_err(|err| Error::Code(err.to_string()))?;
        if !loaded.executable() {
            return Err(Error::Code("unlinked bytecode".into()));
        }
        Ok(Self(loaded))
    }

    #[cfg(test)]
    pub(crate) fn highlight(&self, text: &str) -> Result<Vec<Token>, Error> {
        self.highlight_with_cancel(text, &CancelFlag::new(false))
    }

    pub(crate) fn highlight_with_cancel(
        &self,
        text: &str,
        cancel: &CancelFlag,
    ) -> Result<Vec<Token>, Error> {
        let limits = ExecLimits {
            max_steps: 250_000,
            max_frames: 32,
            max_slot_bytes: 1024 * 1024,
            max_trace_bytes: 0,
            wall: Duration::from_millis(50),
            ..ExecLimits::default()
        };
        let (outcome, _) = execute_entry_text(&self.0, &limits, cancel, &[text.as_bytes()]);
        match outcome {
            ExecOutcome::Success {
                value: Value::List(list),
                ..
            } => {
                let list = list.rc.borrow();
                let triples = list.elems.chunks_exact(3);
                if !triples.remainder().is_empty() || list.elems.len() / 3 > MAX_TOKENS {
                    return Err(Error::Result);
                }
                let tokens: Vec<_> = triples.map(decode_token).collect::<Result<_, _>>()?;
                validate_tokens(text, &tokens)?;
                Ok(tokens)
            }
            ExecOutcome::Cancelled => Err(Error::Cancelled),
            ExecOutcome::Resource { .. } => Err(Error::Budget("AV execution")),
            other => Err(Error::Code(format!("{other:?}"))),
        }
    }
}

fn decode_token(values: &[Value]) -> Result<Token, Error> {
    let [Value::I32(start), Value::I32(end), Value::I32(category)] = values else {
        return Err(Error::Result);
    };
    let category = match category {
        1 => Category::Keyword,
        2 => Category::Constant,
        3 => Category::Number,
        4 => Category::String,
        5 => Category::Comment,
        _ => return Err(Error::Result),
    };
    Ok(Token {
        start: usize::try_from(*start).map_err(|_| Error::Result)?,
        end: usize::try_from(*end).map_err(|_| Error::Result)?,
        category,
    })
}

/// Compile Auto source with `fn main(input str) str` into closures ABC (`av.text-entry.str/1`).
pub fn compile_text_str_abc(source: &[u8]) -> Result<Vec<u8>, Error> {
    if source.len() > 32768 {
        return Err(Error::Budget("source bytes"));
    }
    let source = std::str::from_utf8(source).map_err(|err| Error::Code(err.to_string()))?;
    let capabilities = [
        ace_core::source::AUTO_SOURCE_ADMISSION_CAP.to_string(),
        TEXT_ENTRY.to_string(),
    ];
    use ace_core::source::{cst::FrontBudget, packages::PackageModuleInput};
    let inputs = [PackageModuleInput {
        package: "ape-plugin".into(),
        version: "1".into(),
        id: "diff".into(),
        source: source.into(),
        provider: None,
    }];
    let mut product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "ape-plugin::diff",
        &capabilities,
        FrontBudget::WORK_OWNED_64MIB,
    )
    .map_err(|errors| Error::Code(format!("{errors:?}")))?;
    product.compiled.checked.require_capability(TEXT_ENTRY);
    product
        .compiled
        .checked
        .require_capability(TEXT_STR_ENTRY_CAPABILITY);
    let mir = ace_lowering::lower_checked_auto_language(&product.compiled.checked, ENTRY, 0)
        .map_err(|err| Error::Code(format!("{err:?}")))?;
    let bytes = encode_abc(&mir)
        .map_err(|err| Error::Code(err.code()))?
        .to_flat();
    TextStrCodeProvider::load(&bytes)?;
    Ok(bytes)
}

pub(crate) struct TextStrCodeProvider(LoadedModule);

impl TextStrCodeProvider {
    pub(crate) fn load(bytes: &[u8]) -> Result<Self, Error> {
        let decoded =
            decode_abc_limited(bytes, BYTECODE_LIMIT).map_err(|err| Error::Code(err.code()))?;
        let module = &decoded.module;
        if decoded.profile != ABC_PROFILE_CLOSURES
            || module.is_unit
            || !module.host_imports.is_empty()
            || !module.imports.is_empty()
            || !module.globals.is_empty()
            || !module.init.is_empty()
            || !module
                .capabilities
                .iter()
                .any(|cap| cap == TEXT_STR_ENTRY_CAPABILITY)
        {
            return Err(Error::Code(
                "unsupported profile, host import or module state".into(),
            ));
        }
        let Some(function) = module.funcs.get(module.entry as usize) else {
            return Err(Error::Code("entry missing".into()));
        };
        let Some(signature) = module.sig_of(function.sig) else {
            return Err(Error::Code("entry signature missing".into()));
        };
        let signature_ok = match signature.params.as_slice() {
            [text] if module.types.get(*text as usize) == Some(&MirType::StrView) => {
                matches!(
                    module.types.get(signature.result as usize),
                    Some(MirType::Str | MirType::StrView)
                )
            }
            _ => false,
        };
        if function.name != ENTRY || !module.has_text_entry_capability() || !signature_ok {
            return Err(Error::Code("expected main(input str) str".into()));
        }
        let owner = OwnerScope {
            schema: MIR_CLOSURES_SCHEMA.into(),
            module: MODULE.into(),
        };
        let loaded = verify_abc(decoded, &owner).map_err(|err| Error::Code(err.to_string()))?;
        if !loaded.executable() {
            return Err(Error::Code("unlinked bytecode".into()));
        }
        Ok(Self(loaded))
    }

    pub(crate) fn call_with_cancel(
        &self,
        input: &str,
        limits: &ExecLimits,
        cancel: &CancelFlag,
    ) -> Result<String, Error> {
        let (outcome, _) = execute_entry_text(&self.0, limits, cancel, &[input.as_bytes()]);
        match outcome {
            ExecOutcome::Success {
                value: Value::Str(handle),
                ..
            } => String::from_utf8(handle.bytes().to_vec()).map_err(|_| Error::Result),
            ExecOutcome::Cancelled => Err(Error::Cancelled),
            ExecOutcome::Resource { .. } => Err(Error::Budget("AV execution")),
            other => Err(Error::Code(format!("{other:?}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_av_core::mir::MirHostImport;

    const SOURCE: &[u8] = br#"fn main(q str) []int {
        if q == "abc" {
            return [0, 3, 2]
        }
        return List<int>.new()
    }"#;

    #[test]
    fn text_list_result_is_opt_in_and_has_no_guest_arena() {
        let abc = compile_abc(SOURCE).unwrap();
        let provider = CodeProvider::load(&abc).unwrap();
        assert_eq!(
            provider.highlight("abc").unwrap(),
            [Token {
                start: 0,
                end: 3,
                category: Category::Constant,
            }]
        );
        assert!(provider.highlight("").unwrap().is_empty());
        let mut decoded = decode_abc_limited(&abc, BYTECODE_LIMIT).unwrap();
        decoded
            .module
            .capabilities
            .retain(|cap| cap != TEXT_I32_LIST_ENTRY_CAPABILITY);
        let owner = OwnerScope {
            schema: MIR_CLOSURES_SCHEMA.into(),
            module: MODULE.into(),
        };
        let err = verify_abc(decoded, &owner).unwrap_err();
        assert!(
            matches!(err, ace_av_core::abc_verify::AbcAdmissionError::Verify(error)
            if error.code() == "mir.entry-sig")
        );
    }

    #[test]
    fn code_entrance_refuses_host_imports_and_malformed_abc() {
        let source = br#"use absent.run
fn main(q str) []int { return [0, 1, 2] }"#;
        assert!(matches!(compile_abc(source), Err(Error::Code(message))
            if message.contains("absent")));
        let abc = compile_abc(SOURCE).unwrap();
        assert!(matches!(
            CodeProvider::load(&abc[..10]),
            Err(Error::Code(_))
        ));
        let mut mir = decode_abc_limited(&abc, BYTECODE_LIMIT).unwrap().module;
        mir.host_imports.push(MirHostImport {
            category: "console".into(),
            symbol: "auto.console.stdout".into(),
            sig: mir.funcs[mir.entry as usize].sig,
            capability: "console.stdout".into(),
            max_call_bytes: 32,
        });
        let forged = encode_abc(&mir).unwrap().to_flat();
        assert!(
            matches!(CodeProvider::load(&forged), Err(Error::Code(message))
            if message.contains("host import"))
        );
    }
}
