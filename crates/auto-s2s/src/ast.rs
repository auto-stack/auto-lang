//! Self-contained script-subset AST for `auto-s2s` (PLAN-1320 Wave 5A).
//!
//! Replaces the legacy `auto-ast` dependency so `auto-s2s` has zero legacy
//! crate dependencies.

#![allow(dead_code)]

use std::fmt;

pub use auto_val::{AutoStr, Op};

pub type Name = AutoStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub line: usize,
    pub at: usize,
    pub pos: usize,
    pub len: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Code {
    pub stmts: Vec<Stmt>,
    pub source_lines: Vec<usize>,
    pub file_attrs: Vec<Name>,
}

impl Code {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Body {
    pub stmts: Vec<Stmt>,
    pub has_new_line: bool,
    pub source_lines: Vec<usize>,
}

impl Body {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn single_expr(expr: Expr) -> Self {
        Self {
            stmts: vec![Stmt::Expr(expr)],
            has_new_line: false,
            source_lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Expr(Expr),
    If(If),
    For(For),
    Try(Try),
    Store(Store),
    Block(Body),
    Fn(Fn),
    Use(Use),
    Alias(Alias),
    Comment(AutoStr),
    EmptyLine(usize),
    Break,
    Continue,
    Return(Box<Expr>),
}

#[derive(Debug, Clone)]
pub struct Alias {
    pub alias: Name,
    pub target: Name,
}

#[derive(Debug, Clone)]
pub enum UseKind {
    Auto,
    C,
    Rust,
    Py,
}

#[derive(Debug, Clone)]
pub struct ModulePath {
    pub segments: Vec<AutoStr>,
}

impl fmt::Display for ModulePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.segments.join("."))
    }
}

#[derive(Debug, Clone)]
pub struct Use {
    pub kind: UseKind,
    pub module_path: Option<ModulePath>,
    pub paths: Vec<AutoStr>,
    pub items: Vec<AutoStr>,
    pub is_pub: bool,
    pub is_wildcard: bool,
}

#[derive(Debug, Clone)]
pub enum StoreKind {
    Let,
    Var,
    Const,
    Shared,
    CVar,
    Field,
}

#[derive(Debug, Clone)]
pub struct Store {
    pub kind: StoreKind,
    pub name: Name,
    pub ty: Type,
    pub expr: Expr,
    pub attrs: Vec<Name>,
    pub is_pub: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FnKind {
    Function,
    Lambda,
    Method,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParamMode {
    #[default]
    View,
    Mut,
    Move,
    Copy,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: Name,
    pub ty: Type,
    pub default: Option<Expr>,
    pub mode: ParamMode,
    pub destructure: Option<()>,
}

#[derive(Debug, Clone, Default)]
pub struct Fn {
    pub kind: FnKind,
    pub name: Name,
    pub parent: Option<Name>,
    pub params: Vec<Param>,
    pub body: Body,
    pub ret: Type,
    pub ret_name: Option<Name>,
    pub is_static: bool,
    pub is_pub: bool,
    pub is_mut: bool,
    pub is_test: bool,
    pub type_params: Vec<()>,
    pub const_params: Vec<()>,
    pub doc: Option<AutoStr>,
    pub span: Option<(usize, usize)>,
    pub api_attrs: Option<()>,
    pub attrs: Vec<AutoStr>,
    pub export_abi: Option<AutoStr>,
}

impl Default for FnKind {
    fn default() -> Self {
        Self::Function
    }
}

#[derive(Debug, Clone)]
pub struct Branch {
    pub cond: Expr,
    pub body: Body,
}

#[derive(Debug, Clone)]
pub struct If {
    pub branches: Vec<Branch>,
    pub else_: Option<Body>,
}

#[derive(Debug, Clone)]
pub enum Iter {
    Indexed(Name, Name),
    Named(Name),
    Destructured(Name, Name),
    Call(Call),
    Ever,
    Cond,
}

#[derive(Debug, Clone)]
pub struct For {
    pub iter: Iter,
    pub range: Expr,
    pub body: Body,
    pub new_line: bool,
    pub init: Option<Box<Stmt>>,
}

#[derive(Debug, Clone)]
pub struct Try {
    pub body: Body,
    pub catch_param: Option<String>,
    pub catch_body: Body,
    pub finally_body: Option<Body>,
    pub new_line: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Args {
    pub args: Vec<Arg>,
}

impl Args {
    pub fn new() -> Self {
        Self { args: Vec::new() }
    }
}

#[derive(Debug, Clone)]
pub enum Arg {
    Pos(Expr),
    Name(Name),
    Pair(Name, Expr),
}

#[derive(Debug, Clone)]
pub struct Call {
    pub name: Box<Expr>,
    pub args: Args,
    pub ret: Type,
    pub type_args: Vec<(Name, Type)>,
    pub generic_args: Vec<Type>,
    pub pos: Option<Pos>,
}

#[derive(Debug, Clone)]
pub struct ClosureParam {
    pub name: Name,
    pub ty: Option<Type>,
}

impl ClosureParam {
    pub fn new(name: Name, ty: Option<Type>) -> Self {
        Self { name, ty }
    }
}

#[derive(Debug, Clone)]
pub struct Closure {
    pub params: Vec<ClosureParam>,
    pub ret: Option<Type>,
    pub body: Box<Expr>,
    pub is_move: bool,
}

#[derive(Debug, Clone)]
pub struct Range {
    pub start: Box<Expr>,
    pub end: Box<Expr>,
    pub eq: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    NamedKey(Name),
    IntKey(i32),
    BoolKey(bool),
    StrKey(AutoStr),
}

#[derive(Debug, Clone)]
pub struct Pair {
    pub key: Key,
    pub value: Box<Expr>,
}

#[derive(Debug, Clone)]
pub struct GenericInstance {
    pub base_name: Name,
    pub args: Vec<Type>,
    pub source: Option<()>,
}

#[derive(Debug, Clone)]
pub struct ArrayType {
    pub elem: Box<Type>,
    pub len: usize,
}

#[derive(Debug, Clone)]
pub struct SliceType {
    pub elem: Box<Type>,
}

#[derive(Debug, Clone)]
pub struct TypeDecl {
    pub name: Name,
}

impl TypeDecl {
    pub fn builtin(name: &str) -> Self {
        Self { name: name.into() }
    }
}

#[derive(Debug, Clone, Default)]
pub enum Type {
    Byte,
    Int,
    Uint,
    USize,
    I64,
    U64,
    Float,
    Double,
    Bool,
    Char,
    StrFixed(usize),
    CStrLit,
    StrSlice,
    StrOwned,
    Array(ArrayType),
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Slice(SliceType),
    User(TypeDecl),
    GenericInstance(GenericInstance),
    Void,
    #[default]
    Unknown,
    Variadic,
    Option(Box<Type>),
    Result(Box<Type>),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Int(i32),
    Uint(u32),
    I8(i8),
    I64(i64),
    U64(u64),
    Byte(u8),
    Float(f64, AutoStr),
    Double(f64, AutoStr),
    Bool(bool),
    Char(char),
    Str(AutoStr),
    Ident(Name),
    GenName(Name),
    Ref(Name),
    Move(Box<Expr>),
    Unary(Op, Box<Expr>),
    Bina(Box<Expr>, Op, Box<Expr>),
    Dot(Box<Expr>, Name),
    Range(Range),
    Array(Vec<Expr>),
    Block(Body),
    Object(Vec<Pair>),
    Call(Call),
    Index(Box<Expr>, Box<Expr>),
    Closure(Closure),
    If(If),
    Nil,
    Null,
    NullCoalesce(Box<Expr>, Box<Expr>),
    ErrorPropagate(Box<Expr>),
    Cast {
        expr: Box<Expr>,
        target_type: Type,
    },
    To {
        expr: Box<Expr>,
        target_type: Type,
    },
    Some(Box<Expr>),
    None,
    Ok(Box<Expr>),
    Err(Box<Expr>),
    Await {
        expr: Box<Expr>,
        property: bool,
    },
}
