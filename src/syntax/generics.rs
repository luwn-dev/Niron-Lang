//! Built-in type constructors lower to ordinary enums. The internal names contain
//! parentheses, so they cannot collide with user-defined records or functions.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::{Field, Record, Type, TypeRef};
use crate::diagnostic::Span;

#[derive(Default)]
pub(super) struct Instances(RefCell<BTreeMap<String, Record>>);

fn spelling(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Builtin(kind) => kind.name().to_owned(),
        TypeRef::Named(name, _) => name.clone(),
        TypeRef::Qualified(alias, name, _) => format!("{alias}.{name}"),
    }
}

impl Instances {
    pub(super) fn intern(&self, first: TypeRef, error: Option<TypeRef>, span: Span) -> String {
        let (name, left, right, second) = match error {
            Some(ty) => (
                format!("Result({}, {})", spelling(&first), spelling(&ty)),
                "Ok",
                "Err",
                ty,
            ),
            None => (
                format!("Option({})", spelling(&first)),
                "Some",
                "None",
                TypeRef::Builtin(Type::Void),
            ),
        };
        let field = |variant: &str, ty| Field {
            name: variant.to_owned(),
            span,
            ty,
        };
        let mut records = self.0.borrow_mut();
        records.entry(name.clone()).or_insert_with(|| Record {
            is_enum: true,
            public: false,
            name: name.clone(),
            span,
            fields: vec![field(left, first), field(right, second)],
        });
        name
    }

    pub(super) fn records(self) -> impl Iterator<Item = Record> {
        self.0.into_inner().into_values()
    }
}
