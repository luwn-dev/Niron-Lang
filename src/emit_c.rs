//! Experimental C11 output for the checked integer and Boolean subset.
//! Generate the whole unit before writing anything to stdout.
use crate::hir::{Block, Expr, Expression, Function, FunctionBody, Program, Statement};
use crate::syntax::{Operator, Type};
use std::fmt::Write;

const PRELUDE: &str = r#"/* Compile together with runtime/console.c from the same Niron version. */
#include <stdint.h>
void niron_print_integer(int64_t);
void niron_print_boolean(int64_t);
void niron_assert(int64_t);
int64_t niron_argc(void);
int64_t niron_neg(int64_t);
int64_t niron_add(int64_t, int64_t);
int64_t niron_sub(int64_t, int64_t);
int64_t niron_mul(int64_t, int64_t);
int64_t niron_div(int64_t, int64_t);
int64_t niron_rem(int64_t, int64_t);

"#;

fn scalar(ty: Type) -> Result<&'static str, String> {
    match ty {
        Type::Integer | Type::Boolean => Ok("int64_t"),
        Type::Void => Ok("void"),
        _ => Err(format!("C preview does not support {}", ty.name())),
    }
}

fn signature(id: usize, function: &Function) -> Result<String, String> {
    let result = scalar(function.result)?;
    let mut params = Vec::new();
    for (i, &ty) in function.parameters.iter().enumerate() {
        params.push(format!("{} v{i}", scalar(ty)?));
    }
    if params.is_empty() {
        params.push("void".into());
    }
    Ok(format!("static {result} f{id}({})", params.join(", ")))
}

pub fn emit(program: &Program, entry: usize) -> Result<String, String> {
    let mut out = Writer {
        code: PRELUDE.into(),
        next: 0,
        indent: 0,
    };
    for (id, function) in program.functions.iter().enumerate() {
        writeln!(out.code, "{};", signature(id, function)?).unwrap();
    }
    for (id, function) in program.functions.iter().enumerate() {
        let FunctionBody::Defined(body) = &function.body else {
            return Err("C preview does not support external functions".into());
        };
        writeln!(out.code, "\n{} {{", signature(id, function)?).unwrap();
        out.indent = 1;
        for (i, &ty) in function.locals.iter().enumerate() {
            if i >= function.parameters.len() {
                out.line(&format!("{} v{i};", scalar(ty)?));
            }
        }
        out.block(body)?;
        out.code.push_str("}\n");
    }
    writeln!(out.code, "\nvoid niron_entry(void) {{ f{entry}(); }}").unwrap();
    Ok(out.code)
}

struct Writer {
    code: String,
    next: usize,
    indent: usize,
}

impl Writer {
    fn line(&mut self, line: &str) {
        self.code.push_str(&"    ".repeat(self.indent));
        self.code.push_str(line);
        self.code.push('\n');
    }

    fn nested(&mut self, block: &Block) -> Result<(), String> {
        self.indent += 1;
        self.block(block)?;
        self.indent -= 1;
        self.line("}");
        Ok(())
    }

    fn block(&mut self, block: &Block) -> Result<(), String> {
        for statement in &block.statements {
            match statement {
                Statement::Store(id, value) => {
                    let value = self.expr(value)?;
                    self.line(&format!("v{id} = {value};"));
                }
                Statement::Call(call) => {
                    self.expr(call)?;
                }
                Statement::If { condition, yes, no } => {
                    let test = self.expr(condition)?;
                    self.line(&format!("if ({test}) {{"));
                    self.nested(yes)?;
                    if let Some(no) = no {
                        self.line("else {");
                        self.nested(no)?;
                    }
                }
                Statement::While { condition, body } => {
                    self.line("for (;;) {");
                    self.indent += 1;
                    let test = self.expr(condition)?;
                    self.line(&format!("if (!{test}) break;"));
                    self.indent -= 1;
                    self.nested(body)?;
                }
                Statement::For {
                    local,
                    start,
                    end,
                    body,
                } => {
                    // Evaluate both bounds once. The last increment is at most INT64_MAX.
                    let start = self.expr(start)?;
                    let end = self.expr(end)?;
                    let var = format!("v{local}");
                    let header = format!("for ({var} = {start}; {var} < {end}; ++{var}) {{");
                    self.line(&header);
                    self.nested(body)?;
                }
                Statement::Break => self.line("break;"),
                Statement::Continue => self.line("continue;"),
                Statement::Return(None) => self.line("return;"),
                Statement::Return(Some(value)) => {
                    let value = self.expr(value)?;
                    self.line(&format!("return {value};"));
                }
                _ => return Err("C preview does not support ownership, fields or match".into()),
            }
        }
        Ok(())
    }

    // C does not specify the evaluation order of call arguments. Materialize
    // each operand in source order, including calls that can print or fail.
    fn expr(&mut self, expr: &Expression) -> Result<String, String> {
        let ty = scalar(expr.ty)?;
        let rhs = match &expr.kind {
            Expr::Integer(i64::MIN) => "INT64_MIN".into(),
            Expr::Integer(n) => format!("INT64_C({n})"),
            Expr::Boolean(b) => i64::from(*b).to_string(),
            Expr::Local(id) => format!("v{id}"),
            Expr::ArgCount => "niron_argc()".into(),
            Expr::Call(id, args) => {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.expr(arg)?);
                }
                format!("f{id}({})", values.join(", "))
            }
            Expr::Print(value) => {
                let func = match value.ty {
                    Type::Integer => "niron_print_integer",
                    Type::Boolean => "niron_print_boolean",
                    _ => return Err("C preview prints only Int and Bool".into()),
                };
                format!("{func}({})", self.expr(value)?)
            }
            Expr::Assert(value) => format!("niron_assert({})", self.expr(value)?),
            Expr::Negate(value) => format!("niron_neg({})", self.expr(value)?),
            Expr::Binary(op, left, right) => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                match op {
                    Operator::Add => format!("niron_add({a}, {b})"),
                    Operator::Sub => format!("niron_sub({a}, {b})"),
                    Operator::Mul => format!("niron_mul({a}, {b})"),
                    Operator::Div => format!("niron_div({a}, {b})"),
                    Operator::Rem => format!("niron_rem({a}, {b})"),
                    Operator::Eq => format!("{a} == {b}"),
                    Operator::Ne => format!("{a} != {b}"),
                    Operator::Lt => format!("{a} < {b}"),
                    Operator::Le => format!("{a} <= {b}"),
                    Operator::Gt => format!("{a} > {b}"),
                    Operator::Ge => format!("{a} >= {b}"),
                    Operator::Neg => unreachable!("negation has one operand"),
                }
            }
            _ => return Err("C preview requires integer and Boolean expressions".into()),
        };
        if expr.ty == Type::Void {
            self.line(&format!("{rhs};"));
            return Ok(String::new());
        }
        let name = format!("t{}", self.next);
        self.next += 1;
        self.line(&format!("const {ty} {name} = {rhs};"));
        Ok(name)
    }
}
