//! Built-in type constructors lower to enums and structs. The internal names contain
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

#[derive(Clone, Copy)]
pub(super) enum Constructor {
    Option,
    Result,
    Array2,
    Pair,
}

impl Constructor {
    pub(super) fn named(name: &str) -> Option<Self> {
        match name {
            "Option" => Some(Self::Option),
            "Result" => Some(Self::Result),
            "Array2" => Some(Self::Array2),
            "Pair" => Some(Self::Pair),
            _ => None,
        }
    }

    pub(super) fn is_enum(self) -> bool {
        matches!(self, Self::Option | Self::Result)
    }
}

impl Instances {
    pub(super) fn intern(
        &self,
        constructor: Constructor,
        first: TypeRef,
        second: TypeRef,
        span: Span,
    ) -> String {
        let a = spelling(&first);
        let b = spelling(&second);
        let (name, left, right) = match constructor {
            Constructor::Option => (format!("Option({a})"), "Some", "None"),
            Constructor::Result => (format!("Result({a}, {b})"), "Ok", "Err"),
            Constructor::Array2 => (format!("Array2({a})"), "first", "second"),
            Constructor::Pair => (format!("Pair({a}, {b})"), "first", "second"),
        };
        let field = |variant: &str, ty| Field {
            name: variant.to_owned(),
            span,
            ty,
        };
        let mut records = self.0.borrow_mut();
        records.entry(name.clone()).or_insert_with(|| Record {
            is_enum: constructor.is_enum(),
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
