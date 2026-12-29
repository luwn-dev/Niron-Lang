//! Typed high-level IR. Local and function identifiers are resolved before code generation.

use crate::diagnostic::Span;
use crate::syntax::{Operator, Type};

pub type LocalId = usize;
pub type FunctionId = usize;

pub struct Program {
    pub exports: Vec<(String, FunctionId)>,
    pub functions: Vec<Function>,
    pub records: Vec<crate::layout::RecordLayout>,
    pub entry: Option<FunctionId>,
    pub tests: Vec<TestCase>,
}

pub struct TestCase {
    pub entry: FunctionId,
    pub name: String,
    pub span: Span,
    pub end_line: usize,
}

pub struct Function {
    pub parameters: Vec<Type>,
    pub borrowed_parameters: Vec<LocalId>,
    pub result: Type,
    pub locals: Vec<Type>,
    pub body: FunctionBody,
}

pub enum FunctionBody {
    Defined(Block),
    External(String),
}

pub struct Block {
    pub statements: Vec<Statement>,
    // True when control cannot fall through (return or loop transfer).
    pub returns: bool,
}

pub enum Statement {
    Match {
        local: LocalId,
        value: Expression,
        // Source order. The final block handles every remaining tag.
        arms: Vec<(usize, Block)>,
    },
    Store(LocalId, Expression),
    StoreField(LocalId, u64, Expression),
    Own(LocalId, Expression),
    Replace(LocalId, Expression),
    Call(Expression),
    If {
        condition: Expression,
        yes: Block,
        no: Option<Block>,
    },
    While {
        condition: Expression,
        body: Block,
    },
    For {
        local: LocalId,
        start: Expression,
        end: Expression,
        body: Block,
    },
    Break,
    Continue,
    Return(Option<Expression>),
}

pub struct Expression {
    pub ty: Type,
    pub kind: Expr,
}

#[derive(Clone, Copy)]
pub struct Place {
    pub local: LocalId,
    pub offset: Option<u64>,
    pub ty: Type,
}

pub enum Expr {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    FileStatus(FileStatus),
    Text(String),
    Local(LocalId),
    Variant(usize, usize, Option<Box<Expression>>),
    RecordNew(usize, Vec<Expression>),
    RecordField(LocalId, u64),
    NewBuffer,
    Move(LocalId),
    NewList,
    List(ListOperation, Place, Vec<Expression>),
    Length(LengthKind, Box<Expression>),
    Borrow(Place),
    Assert(Box<Expression>),
    Call(FunctionId, Vec<Expression>),
    Print(Box<Expression>),
    BufferPush(Place, Box<Expression>),
    CollectionSlice(Place, Box<Expression>, Box<Expression>),
    BufferGet(Place, Box<Expression>),
    BufferSet(Place, Box<Expression>, Box<Expression>),
    Utf8Encode(Box<Expression>),
    Utf8Decode(Place),
    Utf8Error(Place),
    ArgCount,
    Arg(Box<Expression>),
    TextSlice(Box<Expression>, Box<Expression>, Box<Expression>),
    TextByte(Box<Expression>, Box<Expression>),
    BufferPop(Place),
    BufferEmpty(Place),
    Handle(HandleOp, Vec<Expression>),
    File(FileOperation, Box<Expression>, Place),
    Convert(Box<Expression>),
    Negate(Box<Expression>),
    Binary(Operator, Box<Expression>, Box<Expression>),
}

#[derive(Clone, Copy)]
#[repr(u8)]
// Numeric values match NironFileStatus in the runtime.
pub enum FileStatus {
    Ok = 0,
    NotFound = 1,
    PermissionDenied = 2,
    InvalidPath = 3,
    IoError = 4,
}

#[derive(Clone, Copy)]
pub enum FileOperation {
    Read,
    Write,
}

#[derive(Clone, Copy)]
pub enum ListOperation {
    Push,
    Pop,
    Get,
    Set,
}

#[derive(Clone, Copy)]
pub enum LengthKind {
    Text,
    TextBytes,
    Buffer,
    IntList,
}

impl FileStatus {
    pub const VARIANTS: [(&'static str, Self); 5] = [
        ("ok", Self::Ok),
        ("not_found", Self::NotFound),
        ("permission_denied", Self::PermissionDenied),
        ("invalid_path", Self::InvalidPath),
        ("io_error", Self::IoError),
    ];
}

#[derive(Clone, Copy)]
pub enum HandleOp {
    New,
    OpenRead,
    OpenWrite,
    Read,
    Write,
    Close,
}

impl HandleOp {
    pub fn name(self) -> &'static str {
        match self {
            Self::New => "file_handle",
            Self::OpenRead => "file_open_read",
            Self::OpenWrite => "file_open_write",
            Self::Read => "file_read_chunk",
            Self::Write => "file_write_chunk",
            Self::Close => "file_close",
        }
    }

    pub fn resolve(name: &str) -> Option<Self> {
        use HandleOp::*;
        [New, OpenRead, OpenWrite, Read, Write, Close]
            .into_iter()
            .find(|op| op.name() == name)
    }
}
