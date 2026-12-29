//! Represent checked aggregates by value. Map HIR offsets to member paths
//! instead of assuming that a C compiler uses the same packing as Cranelift.
use super::{Writer, c_type};
use crate::hir::{Block, Expression, Place};
use crate::syntax::Type;
use std::fmt::Write;

impl Writer<'_> {
    pub(super) fn declarations(&mut self) {
        let mut done = vec![false; self.records.len()];
        for root in 0..done.len() {
            let mut work = vec![(root, false)];
            while let Some((id, ready)) = work.pop() {
                if done[id] {
                    continue;
                }
                let layout = &self.records[id];
                if !ready {
                    work.push((id, true));
                    for field in &layout.fields {
                        if let Type::Record(nested) = field.kind {
                            work.push((nested, false));
                        }
                    }
                    continue;
                }
                self.code.push_str("typedef struct {\n");
                if layout.is_enum {
                    self.code.push_str("    int64_t tag;\n");
                }
                for (i, field) in layout.fields.iter().enumerate() {
                    if field.kind != Type::Void {
                        writeln!(self.code, "    {} m{i};", c_type(field.kind)).unwrap();
                    }
                }
                writeln!(self.code, "}} R{id};").unwrap();
                done[id] = true;
            }
        }
    }

    fn member(&self, mut ty: Type, mut offset: u64, wanted: Type) -> String {
        let mut path = String::new();
        while let Type::Record(id) = ty {
            let record = &self.records[id];
            let (index, field) = record
                .fields
                .iter()
                .enumerate()
                .rev()
                .find(|(_, field)| field.kind != Type::Void && field.offset <= offset)
                .expect("checked field offset");
            write!(path, ".m{index}").unwrap();
            offset -= field.offset;
            ty = field.kind;
            if offset == 0 && ty == wanted {
                return path;
            }
        }
        unreachable!("checked member path")
    }

    pub(super) fn place(&self, place: &Place) -> String {
        match place.offset {
            Some(offset) => self.field(place.local, offset, place.ty),
            None => format!("v{}", place.local),
        }
    }

    pub(super) fn field(&self, local: usize, offset: u64, ty: Type) -> String {
        let suffix = self.member(self.locals[local], offset, ty);
        format!("v{local}{suffix}")
    }

    pub(super) fn retain(&mut self, ty: Type, name: &str) {
        if ty == Type::Text {
            self.line(&format!("niron_text_retain({name});"));
        } else if let Type::Record(id) = ty {
            let layout = &self.records[id];
            for &(kind, offset) in &layout.leaves {
                if kind == Type::Text {
                    let path = self.member(ty, offset, kind);
                    self.line(&format!("niron_text_retain({name}{path});"));
                }
            }
        }
    }

    pub(super) fn release_record(&mut self, id: usize, name: &str) {
        let layout = &self.records[id];
        for &(kind, offset) in layout.leaves.iter().rev() {
            if kind.needs_drop() {
                let path = self.member(Type::Record(id), offset, kind);
                self.release(kind, &format!("{name}{path}"));
            }
        }
    }

    pub(super) fn dispatch(
        &mut self,
        local: usize,
        value: &Expression,
        arms: &[(usize, Block)],
    ) -> Result<(), String> {
        let depth = self.owners.len();
        let saved = self.expr(value)?;
        self.line(&format!("v{local} = {saved};"));
        let tag = if value.ty == Type::FileStatus {
            format!("v{local}")
        } else {
            self.owners.push((local, value.ty));
            format!("v{local}.tag")
        };
        // Use if/else so break and continue still target the surrounding loop.
        for (i, (index, body)) in arms.iter().enumerate() {
            let prefix = if i == 0 { "" } else { "else " };
            if i + 1 == arms.len() {
                self.line(&format!("{prefix}{{"));
            } else {
                self.line(&format!("{prefix}if ({tag} == {index}) {{"));
            }
            self.nested(body)?;
        }
        if arms.iter().any(|(_, body)| !body.returns) {
            self.cleanup(depth);
        }
        self.owners.truncate(depth);
        Ok(())
    }
}
