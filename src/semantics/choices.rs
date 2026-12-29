//! Constructor checking, exhaustive dispatch and ownership joins for tagged values.

use super::Checker;
use crate::diagnostic::{Diagnostic, Span};
use crate::hir::{Expr, Expression, FileStatus, Statement};
use crate::syntax::{self, Type};
use std::collections::HashMap;

impl<'a> Checker<'a> {
    pub(super) fn variant(
        &mut self,
        id: usize,
        name: &str,
        values: &[syntax::Expression],
        span: Span,
    ) -> Result<Expression, Diagnostic> {
        let record = &self.symbols.records[id];
        if !record.is_enum {
            return Err(Diagnostic::new("E122", span, "expected an enum type"));
        }
        let (tag, field) = record
            .fields
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == name)
            .ok_or_else(|| {
                Diagnostic::new(
                    "E122",
                    span,
                    format!("unknown variant '{}.{name}'", record.name),
                )
            })?;
        Self::arity(name, values, usize::from(field.kind != Type::Void), span)?;
        let payload = values
            .first()
            .map(|arg| self.expect(arg, field.kind).map(Box::new))
            .transpose()?;
        Ok(Expression {
            ty: Type::Record(id),
            kind: Expr::Variant(id, tag, payload),
        })
    }

    pub(super) fn match_statement(
        &mut self,
        source: &syntax::Expression,
        arms: &'a [syntax::Arm],
    ) -> Result<(Statement, bool), Diagnostic> {
        let value = self.value(source)?;
        let variants: Vec<_> = match value.ty {
            Type::Record(id) if self.symbols.records[id].is_enum => self.symbols.records[id]
                .fields
                .iter()
                .map(|f| (f.name.as_str(), f.kind, f.offset))
                .collect(),
            Type::FileStatus => FileStatus::VARIANTS
                .iter()
                .map(|(name, _)| (*name, Type::Void, 0))
                .collect(),
            _ => {
                return Err(Diagnostic::new(
                    "E122",
                    source.span,
                    "match requires an enum or FileStatus",
                ));
            }
        };
        let mut seen = vec![None; variants.len()];
        let mut patterns = Vec::with_capacity(arms.len());
        let tags: HashMap<_, _> = variants
            .iter()
            .enumerate()
            .map(|(tag, (name, _, _))| (*name, tag))
            .collect();
        for (index, arm) in arms.iter().enumerate() {
            // Preserve explicit variants named "_" in existing programs.
            if arm.name == "_" && !tags.contains_key("_") {
                if index + 1 != arms.len() || arm.binding.is_some() {
                    return Err(Diagnostic::new(
                        "E122",
                        arm.span,
                        "the wildcard must be last and cannot bind a payload",
                    ));
                }
                let Some(tag) = seen.iter().position(Option::is_none) else {
                    return Err(Diagnostic::new("E122", arm.span, "unreachable wildcard"));
                };
                // One representative tag for the default block, regardless of
                // how many variants it covers. No payload is read.
                patterns.push((tag, Type::Void, 0, arm));
                seen.fill(Some(arm.span));
                break;
            }
            let Some(&tag) = tags.get(arm.name.as_str()) else {
                return Err(Diagnostic::new(
                    "E122",
                    arm.span,
                    format!("unknown variant '{}'", arm.name),
                ));
            };
            if let Some(previous) = seen[tag].replace(arm.span) {
                return Err(Diagnostic::new(
                    "E122",
                    arm.span,
                    format!("duplicate arm '{}'", arm.name),
                )
                .related(previous));
            }
            let (_, ty, offset) = variants[tag];
            patterns.push((tag, ty, offset, arm));
        }
        if let Some(tag) = seen.iter().position(Option::is_none) {
            let name = variants[tag].0;
            return Err(Diagnostic::new(
                "E122",
                source.span,
                format!("missing match arm '{name}'"),
            ));
        }
        // Keep the scrutinee alive until the selected arm exits, even when
        // evaluating it moved an owner or the arm reassigns the original.
        let local = self.locals.len();
        self.locals.push(value.ty);
        self.moved.push(None);
        let incoming = self.moved.clone();
        let mut joined = vec![None; incoming.len()];
        let mut returns = true;
        let mut blocks = Vec::new();
        for (tag, ty, offset, arm) in patterns {
            let name = &arm.name;
            self.moved[..incoming.len()].copy_from_slice(&incoming);
            self.scopes.push(HashMap::new());
            let init = match (&arm.binding, ty) {
                (None, Type::Void) => None,
                (None, _) => {
                    return Err(Diagnostic::new(
                        "E122",
                        arm.span,
                        format!("use {name}(value) to bind the payload"),
                    ));
                }
                (Some((_, span)), Type::Void) => {
                    return Err(Diagnostic::new(
                        "E122",
                        *span,
                        "this variant has no payload",
                    ));
                }
                (Some((binding, span)), _) => {
                    let slot = self.declare(binding, *span, ty, false)?;
                    let payload = Expression {
                        ty,
                        kind: Expr::RecordField(local, offset),
                    };
                    Some(if ty.needs_drop() {
                        Statement::Own(slot, payload)
                    } else {
                        Statement::Store(slot, payload)
                    })
                }
            };
            let mut block = self.block(&arm.body)?;
            self.scopes.pop();
            if let Some(init) = init {
                block.statements.insert(0, init);
            }
            if !block.returns {
                returns = false;
                for (state, arm_state) in joined.iter_mut().zip(&self.moved) {
                    *state = (*state).or(*arm_state);
                }
            }
            blocks.push((tag, block));
        }
        self.moved[..incoming.len()].copy_from_slice(if returns { &incoming } else { &joined });
        Ok((
            Statement::Match {
                local,
                value,
                arms: blocks,
            },
            returns,
        ))
    }
}
