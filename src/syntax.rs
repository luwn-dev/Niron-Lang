//! Source syntax: shared AST, tokenization, parsing and formatting.

mod alias;
mod ast;
mod format;
mod generics;
mod lexer;
mod parser;
mod tokens;

pub use alias::AliasStyle;
pub use ast::{
    Arm, Expr, Expression, Field, Function, Import, Mode, Operator, Parameter, Record, Statement,
    Type, TypeRef, Unit,
};
pub use format::format;
pub use parser::parse;
pub use tokens::{nice_records, tokens};
