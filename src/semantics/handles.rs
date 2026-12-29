//! Reserve handle and buffer borrows while evaluating later arguments.
use super::Checker;
use crate::diagnostic::{Diagnostic, Span};
use crate::hir::{Expr, Expression, HandleOp};
use crate::syntax::{self, Mode, Type};

impl Checker<'_> {
    pub(super) fn handle_call(
        &mut self,
        op: HandleOp,
        values: &[syntax::Expression],
        span: Span,
    ) -> Result<Expression, Diagnostic> {
        use HandleOp::*;
        let types: &[Type] = match op {
            New => &[],
            OpenRead | OpenWrite => &[Type::FileHandle, Type::Text],
            Close => &[Type::FileHandle],
            Read => &[Type::FileHandle, Type::Buffer, Type::Integer],
            Write => &[Type::FileHandle, Type::Buffer],
        };
        Self::arity(op.name(), values, types.len(), span)?;
        let scope = self.active_borrows.len();
        let mut args = Vec::new();
        for (value, &ty) in values.iter().zip(types) {
            if ty.unique() {
                let mode = if ty == Type::Buffer && matches!(op, Write) {
                    Mode::View
                } else {
                    Mode::Borrow
                };
                let (local, place) = self.collection_place(value, ty)?;
                self.require_access(local, place, op.name(), value.span, mode)?;
                self.active_borrows.push((place, value.span, mode));
                args.push(Expression {
                    ty,
                    kind: Expr::Borrow(place),
                });
            } else {
                args.push(self.expect(value, ty)?);
            }
        }
        self.active_borrows.truncate(scope);
        let ty = if matches!(op, New) {
            Type::FileHandle
        } else {
            Type::FileStatus
        };
        Ok(Expression {
            ty,
            kind: Expr::Handle(op, args),
        })
    }
}
