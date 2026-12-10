//! API Code Generation Facade (PLAN-1319)
//!
//! Data types, contract classifiers, target generators, and the standalone
//! `api.at` extractor live in `auto-api-contract`. This module re-exports them
//! with identical Rust type identities and keeps a transitional AST-based
//! `ApiExtractor::extract` adapter for `auto-ui` until PLAN-1320.

pub use auto_api_contract::{
    contract, diagnostic, is_meta_alias, is_upload_param, targets, types, ApiAnnotationParser,
    ApiAttrs, ApiContract, ApiDiagnostic, ApiEndpoint, ApiField, ApiModule, ApiParam, ApiType,
    DiagnosticStage, EndpointContract, ParamKind, ParamPlan, ParamSource, ResponseKind, Target,
    TargetGenerator, TauriGenerator, META_PARAM_NAMES,
};

use crate::ast::{Fn, Stmt, Type};

/// Transitional AST + source API extractor for `auto-ui` compatibility.
pub struct ApiExtractor {}

impl ApiExtractor {
    pub fn new() -> Self {
        Self {}
    }

    /// Source-based extraction backed by `auto_api_contract::ApiExtractor`.
    pub fn extract_from_source(
        &self,
        module_name: &str,
        source: &str,
    ) -> Result<ApiModule, String> {
        auto_api_contract::ApiExtractor::new().extract_from_source(module_name, source)
    }

    /// Transitional AST extraction for `auto-ui` callers (PLAN-1320 deletes this).
    pub fn extract(&self, module_name: &str, stmts: &[Stmt]) -> ApiModule {
        let mut api_module = ApiModule::new(module_name.to_string());

        for stmt in stmts {
            match stmt {
                Stmt::TypeDecl(type_decl) => {
                    if let Some(api_type) = self.extract_type(type_decl) {
                        api_module.types.push(api_type);
                    }
                }
                Stmt::EnumDecl(enum_decl) => {
                    api_module.types.push(ApiType {
                        name: enum_decl.name.to_string(),
                        fields: Vec::new(),
                        doc: None,
                        alias_of: None,
                    });
                }
                Stmt::TypeAlias(alias) => {
                    api_module.types.push(ApiType {
                        name: alias.name.to_string(),
                        fields: Vec::new(),
                        doc: None,
                        alias_of: Some(type_to_string(&alias.target)),
                    });
                }
                _ => {}
            }
        }
        for stmt in stmts {
            if let Stmt::Fn(fn_decl) = stmt {
                if let Some(mut endpoint) = self.extract_endpoint(fn_decl) {
                    endpoint.response = ResponseKind::from_return_identity(
                        &endpoint.return_type,
                        &api_module.types,
                    );
                    api_module.add_endpoint(endpoint);
                }
            }
        }

        api_module
    }

    fn extract_endpoint(&self, fn_decl: &Fn) -> Option<ApiEndpoint> {
        let ast_attrs = fn_decl.api_attrs.as_ref()?;
        let api_attrs = ApiAttrs {
            method: Some(ast_attrs.method.clone()),
            path: Some(ast_attrs.path.clone()),
            ..Default::default()
        };
        let mut endpoint = ApiEndpoint::new(fn_decl.name.to_string(), api_attrs);

        for param in &fn_decl.params {
            endpoint.params.push(ApiParam {
                name: param.name.to_string(),
                ty: type_to_string(&param.ty),
                default: param.default.as_ref().map(|_| "...".to_string()),
                optional: is_optional_type(&param.ty),
            });
        }

        endpoint.return_type = type_to_string(&fn_decl.ret);
        endpoint.body_source = None;
        Some(endpoint)
    }

    fn extract_type(&self, type_decl: &crate::ast::TypeDecl) -> Option<ApiType> {
        let fields: Vec<ApiField> = type_decl
            .members
            .iter()
            .map(|m| ApiField {
                name: m.name.to_string(),
                ty: type_to_string(&m.ty),
                optional: matches!(&m.ty, Type::Option(_)),
                default: m.value.as_ref().map(|_| "...".to_string()),
            })
            .collect();

        Some(ApiType {
            name: type_decl.name.to_string(),
            fields,
            doc: None,
            alias_of: None,
        })
    }
}

impl Default for ApiExtractor {
    fn default() -> Self {
        Self::new()
    }
}

fn type_to_string(ty: &Type) -> String {
    match ty {
        Type::Int => "int".to_string(),
        Type::Byte => "byte".to_string(),
        Type::I64 => "i64".to_string(),
        Type::Uint => "uint".to_string(),
        Type::U64 => "u64".to_string(),
        Type::USize => "usize".to_string(),
        Type::Float => "float".to_string(),
        Type::Double => "double".to_string(),
        Type::Bool => "bool".to_string(),
        Type::StrFixed(len) => format!("str[{}]", len),
        Type::CStrLit => "cstr".to_string(),
        Type::StrSlice => "str".to_string(),
        Type::StrOwned => "String".to_string(),
        Type::Char => "char".to_string(),
        Type::Void => "void".to_string(),
        Type::Unknown => "unknown".to_string(),
        Type::Array(array_type) => {
            let elem_str = type_to_string(&array_type.elem);
            format!("[{}]{}", array_type.len, elem_str)
        }
        Type::RuntimeArray(rta) => {
            let elem_str = type_to_string(&rta.elem);
            format!("[runtime:{}]", elem_str)
        }
        Type::List(elem) => format!("List<{}>", type_to_string(elem)),
        Type::Map(k, v) => format!("Map<{}, {}>", type_to_string(k), type_to_string(v)),
        Type::Slice(slice_type) => format!("[]{}", type_to_string(&slice_type.elem)),
        Type::Ptr(ptr_type) => format!("*{}", type_to_string(&ptr_type.of.borrow())),
        Type::Reference(inner) => format!("&{}", type_to_string(inner)),
        Type::User(type_decl) => type_decl.name.to_string(),
        Type::Enum(enum_decl) => enum_decl.borrow().name.to_string(),
        Type::Tag(tag) => tag.borrow().name.to_string(),
        Type::Spec(spec_decl) => spec_decl.borrow().name.to_string(),
        Type::GenericInstance(inst) => {
            if inst.args.is_empty() {
                inst.base_name.to_string()
            } else {
                let args: Vec<String> = inst.args.iter().map(type_to_string).collect();
                format!("{}<{}>", inst.base_name, args.join(", "))
            }
        }
        Type::CStruct(type_decl) => format!("struct {}", type_decl.name),
        Type::Linear(inner) => format!("linear<{}>", type_to_string(inner)),
        Type::Variadic => "...".to_string(),
        Type::Fn(params, ret) => {
            let param_str: Vec<String> = params.iter().map(type_to_string).collect();
            format!("fn({}) {}", param_str.join(", "), type_to_string(ret))
        }
        Type::Storage(storage) => storage.to_string(),
        Type::Union(union) => format!("union({})", union.name),
        Type::Option(inner) => format!("?{}", type_to_string(inner)),
        Type::Result(inner) => format!("!{}", type_to_string(inner)),
        Type::Handle { task_type } => format!("Handle<{}>", type_to_string(task_type)),
        Type::Rust(source) => source.full_path.clone(),
        Type::Tuple(ts) => {
            let elems: Vec<String> = ts.iter().map(type_to_string).collect();
            format!("({})", elems.join(", "))
        }
    }
}

fn is_optional_type(ty: &Type) -> bool {
    match ty {
        Type::GenericInstance(inst) => inst.base_name.as_ref() == "May",
        _ => false,
    }
}

#[cfg(test)]
mod type_extraction_tests {
    use super::*;
    use crate::Parser;

    #[test]
    fn test_extract_type_definition() {
        let code = r#"
type User {
    id int
    name str
    email str
}
"#;
        let mut parser = Parser::from(code);
        let ast = parser.parse().unwrap();

        let extractor = ApiExtractor::new();
        let module = extractor.extract("test", &ast.stmts);

        assert_eq!(module.types.len(), 1);
        assert_eq!(module.types[0].name, "User");
        assert_eq!(module.types[0].fields.len(), 3);
    }
}
