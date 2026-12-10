//! Host configuration primitives (`BackendType`, `BackendConfig`, and local
//! `back/api.at` probing).
//!
//! ACE config document evaluation lives in `auto-lang-ace-host::config`; neutral
//! host runtime carries only the data types and pure filesystem probes with zero
//! legacy parser/AST dependency (PLAN-1319).

use auto_val::Value;
use std::path::Path;

/// 后端类型
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BackendType {
    Vue,
    Jet,
    Tauri,
    Gpui,
    Iced,
    Arkts,
    Cangjie,
    Godot,
    Rust,
    Vm,
    Vscode,
}

impl BackendType {
    /// 从字符串解析后端类型
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "vue" => Some(Self::Vue),
            "jet" => Some(Self::Jet),
            "tauri" => Some(Self::Tauri),
            "gpui" => Some(Self::Gpui),
            "iced" => Some(Self::Iced),
            "arkts" | "ark" => Some(Self::Arkts),
            "cangjie" => Some(Self::Cangjie),
            "godot" => Some(Self::Godot),
            "rust" => Some(Self::Rust),
            "vm" => Some(Self::Vm),
            // PLAN-690 T-04：remote = vm 前端 + remote 帧载荷
            "remote" => Some(Self::Vm),
            "vscode" => Some(Self::Vscode),
            _ => None,
        }
    }

    /// 获取输出目录名
    pub fn output_dir(&self) -> &'static str {
        match self {
            Self::Vue => "vue",
            Self::Jet => "jet",
            Self::Tauri => "tauri",
            Self::Gpui => "gpui",
            Self::Iced => "iced",
            Self::Arkts => "arkts",
            Self::Cangjie => "cangjie",
            Self::Godot => "godot",
            Self::Rust => "back",
            Self::Vm => "vm",
            Self::Vscode => "vscode",
        }
    }

    /// 获取后端类型名称字符串
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vue => "vue",
            Self::Jet => "jet",
            Self::Tauri => "tauri",
            Self::Gpui => "gpui",
            Self::Iced => "iced",
            Self::Arkts => "arkts",
            Self::Cangjie => "cangjie",
            Self::Godot => "godot",
            Self::Rust => "rust",
            Self::Vm => "vm",
            Self::Vscode => "vscode",
        }
    }

    /// 返回所有可用的后端类型
    pub fn all_variants() -> Vec<BackendType> {
        vec![
            Self::Vue,
            Self::Jet,
            Self::Tauri,
            Self::Gpui,
            Self::Iced,
            Self::Arkts,
            Self::Cangjie,
            Self::Godot,
            Self::Rust,
            Self::Vm,
            Self::Vscode,
        ]
    }
}

/// 后端配置（单后端或多后端）
#[derive(Debug, Clone, PartialEq)]
pub enum BackendConfig {
    /// 单后端：整个项目都是同一种类型
    Single(BackendType),
    /// 多前端：多个前端框架（如 vue + tauri）
    Multi(Vec<BackendType>),
    /// 前后端分离
    Split {
        front: Vec<BackendType>,
        back: BackendType,
    },
}

impl BackendConfig {
    /// 从字符串解析
    pub fn parse(s: &str) -> Option<Self> {
        BackendType::from_str(s).map(Self::Single)
    }

    /// 从 Value 解析（支持对象形式和数组形式）
    pub fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Str(s) => Self::parse(s),
            Value::Array(arr) => {
                let frontends: Vec<BackendType> = arr
                    .iter()
                    .filter_map(|v| match v {
                        Value::Str(s) => BackendType::from_str(s),
                        _ => None,
                    })
                    .collect();
                if frontends.len() == 1 {
                    Some(Self::Single(frontends[0].clone()))
                } else if !frontends.is_empty() {
                    Some(Self::Multi(frontends))
                } else {
                    None
                }
            }
            Value::Obj(obj) => {
                let front = obj.get("front").and_then(|v| match v {
                    Value::Str(s) => BackendType::from_str(&s).map(|t| vec![t]),
                    Value::Array(arr) => Some(
                        arr.iter()
                            .filter_map(|v| match v {
                                Value::Str(s) => BackendType::from_str(&s),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                });
                let back = obj.get("back").and_then(|v| match v {
                    Value::Str(s) => BackendType::from_str(&s),
                    _ => None,
                });
                match (front, back) {
                    (Some(f), Some(b)) => Some(Self::Split { front: f, back: b }),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// 获取所有前端后端类型
    pub fn frontends(&self) -> Vec<&BackendType> {
        match self {
            Self::Single(t) => vec![t],
            Self::Multi(types) => types.iter().collect(),
            Self::Split { front, .. } => front.iter().collect(),
        }
    }

    /// 获取后端类型
    pub fn backend(&self) -> Option<&BackendType> {
        match self {
            Self::Single(_) => None,
            Self::Multi(_) => None,
            Self::Split { back, .. } => Some(back),
        }
    }
}

/// Probe local project back contract paths (`src/back/api.at` then `back/api.at`).
pub fn resolve_local_back_api(project_dir: &Path) -> Option<std::path::PathBuf> {
    let local = [
        project_dir.join("src").join("back").join("api.at"),
        project_dir.join("back").join("api.at"),
    ];
    local.into_iter().find(|p| p.is_file())
}
