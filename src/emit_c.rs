//! Experimental C11 output for the checked scalar and collection subset.
//! Generate the whole unit before writing anything to stdout.
mod exports;
mod records;

pub use exports::{exports, imports};

use crate::hir::{
    Block, Expr, Expression, FileOperation, Function, FunctionBody, LengthKind, ListOperation,
    Program, Statement,
};
use crate::layout::RecordLayout;
use crate::syntax::{Operator, Type};
use std::fmt::Write;

const PRELUDE: &str = r#"/* Compile together with runtime/console.c from the same Niron version. */
#include <stdint.h>
typedef struct NironText NironText;
typedef struct NironBuffer NironBuffer;
typedef struct NironIntList NironIntList;
typedef struct NironFile NironFile;
NironFile *niron_file_new(void);
void niron_file_drop(NironFile *);
int64_t niron_file_open_read(NironFile *, const NironText *);
int64_t niron_file_open_write(NironFile *, const NironText *);
int64_t niron_file_close(NironFile *);
int64_t niron_file_read_chunk(NironFile *, NironBuffer *, int64_t);
int64_t niron_file_write_chunk(NironFile *, NironBuffer *);
NironText *niron_literal(const unsigned char *, uint64_t);
NironText *niron_arg(int64_t);
void niron_text_retain(NironText *);
void niron_text_drop(NironText *);
void niron_print_text(const NironText *);
NironText *niron_text_concat(const NironText *, const NironText *);
int64_t niron_text_equals(const NironText *, const NironText *);
int64_t niron_text_length(const NironText *);
int64_t niron_text_bytes(const NironText *);
int64_t niron_text_byte(const NironText *, int64_t);
NironText *niron_text_slice(const NironText *, int64_t, int64_t);
void niron_print_file_status(int64_t);
int64_t niron_file_read(const NironText *, NironBuffer *);
int64_t niron_file_write(const NironText *, NironBuffer *);
int64_t niron_utf8_error(const NironBuffer *);
NironText *niron_utf8_decode(const NironBuffer *);
NironBuffer *niron_utf8_encode(const NironText *);
NironBuffer *niron_buffer_new(void);
void niron_buffer_drop(NironBuffer *);
int64_t niron_buffer_length(const NironBuffer *);
void niron_buffer_push(NironBuffer *, int64_t);
int64_t niron_buffer_pop(NironBuffer *);
int64_t niron_buffer_empty(const NironBuffer *);
int64_t niron_buffer_get(NironBuffer *, int64_t);
void niron_buffer_set(NironBuffer *, int64_t, int64_t);
NironBuffer *niron_buffer_slice(NironBuffer *, int64_t, int64_t);
NironIntList *niron_list_new(void);
void niron_list_drop(NironIntList *);
int64_t niron_list_length(const NironIntList *);
void niron_list_push(NironIntList *, int64_t);
int64_t niron_list_pop(NironIntList *);
int64_t niron_list_get(const NironIntList *, int64_t);
void niron_list_set(NironIntList *, int64_t, int64_t);
NironIntList *niron_list_slice(const NironIntList *, int64_t, int64_t);
void niron_print_float(double);
int64_t niron_float_to_integer(double);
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

fn c_type(ty: Type) -> String {
    match ty {
        Type::Integer | Type::Boolean | Type::FileStatus => "int64_t".into(),
        Type::Text => "NironText *".into(),
        Type::Buffer => "NironBuffer *".into(),
        Type::FileHandle => "NironFile *".into(),
        Type::IntList => "NironIntList *".into(),
        Type::Float64 => "double".into(),
        Type::Record(id) => format!("R{id}"),
        Type::Void => "void".into(),
    }
}

fn signature(id: usize, function: &Function) -> String {
    let result = c_type(function.result);
    let mut params = Vec::new();
    for (i, &ty) in function.parameters.iter().enumerate() {
        params.push(format!("{} v{i}", c_type(ty)));
    }
    if params.is_empty() {
        params.push("void".into());
    }
    let params = params.join(", ");
    match &function.body {
        FunctionBody::External(name) => {
            format!("extern {result} niron_fn{id}({params}) __asm__(\"{name}\")")
        }
        FunctionBody::Defined(_) => format!("static {result} niron_fn{id}({params})"),
    }
}

pub fn emit(program: &Program, entry: usize) -> Result<String, String> {
    unit(program, Some(entry))
}

pub fn unit(program: &Program, entry: Option<usize>) -> Result<String, String> {
    let mut out = Writer {
        code: PRELUDE.into(),
        records: &program.records,
        locals: &[],
        next: 0,
        indent: 0,
        owners: Vec::new(),
        loop_scope: 0,
    };
    out.declarations();
    for (id, function) in program.functions.iter().enumerate() {
        writeln!(out.code, "{};", signature(id, function)).unwrap();
    }
    for (id, function) in program.functions.iter().enumerate() {
        let FunctionBody::Defined(body) = &function.body else {
            continue;
        };
        writeln!(out.code, "\n{} {{", signature(id, function)).unwrap();
        out.locals = &function.locals;
        out.indent = 1;
        out.owners.clear();
        for (i, &ty) in function.locals.iter().enumerate() {
            if i < function.parameters.len() {
                if ty.needs_drop() && !function.borrowed_parameters.contains(&i) {
                    out.owners.push((i, ty));
                }
            } else {
                out.line(&format!("{} v{i};", c_type(ty)));
            }
        }
        out.block(body)?;
        if !body.returns {
            out.cleanup(0);
        }
        out.code.push_str("}\n");
    }
    if let Some(entry) = entry {
        writeln!(
            out.code,
            "\nvoid niron_entry(void) {{ niron_fn{entry}(); }}"
        )
        .unwrap();
    } else {
        out.code.push_str(&exports(program, false)?);
    }
    Ok(out.code)
}

struct Writer<'a> {
    records: &'a [RecordLayout],
    locals: &'a [Type],
    code: String,
    next: usize,
    indent: usize,
    owners: Vec<(usize, Type)>,
    loop_scope: usize,
}

impl Writer<'_> {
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

    fn release(&mut self, ty: Type, name: &str) {
        let routine = match ty {
            Type::Record(id) => return self.release_record(id, name),
            Type::Text => "niron_text_drop",
            Type::Buffer => "niron_buffer_drop",
            Type::FileHandle => "niron_file_drop",
            Type::IntList => "niron_list_drop",
            _ => return,
        };
        self.line(&format!("{routine}({name});"));
    }

    fn cleanup(&mut self, depth: usize) {
        for index in (depth..self.owners.len()).rev() {
            let (id, ty) = self.owners[index];
            self.release(ty, &format!("v{id}"));
        }
    }

    fn loop_body(&mut self, body: &Block) -> Result<(), String> {
        let outer = self.loop_scope;
        self.loop_scope = self.owners.len();
        self.nested(body)?;
        self.loop_scope = outer;
        Ok(())
    }

    fn block(&mut self, block: &Block) -> Result<(), String> {
        let depth = self.owners.len();
        for statement in &block.statements {
            match statement {
                Statement::Store(id, value) => {
                    let value = self.expr(value)?;
                    self.line(&format!("v{id} = {value};"));
                }
                Statement::Own(id, value) | Statement::Replace(id, value) => {
                    let saved = self.expr(value)?;
                    if matches!(statement, Statement::Replace(..)) {
                        self.release(value.ty, &format!("v{id}"));
                    } else {
                        self.owners.push((*id, value.ty));
                    }
                    self.line(&format!("v{id} = {saved};"));
                }
                Statement::Call(call) => {
                    let result = self.expr(call)?;
                    self.release(call.ty, &result);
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
                    self.loop_body(body)?;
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
                    self.loop_body(body)?;
                }
                Statement::Break | Statement::Continue => {
                    self.cleanup(self.loop_scope);
                    if matches!(statement, Statement::Break) {
                        self.line("break;");
                    } else {
                        self.line("continue;");
                    }
                }
                Statement::Return(None) => {
                    self.cleanup(0);
                    self.line("return;");
                }
                Statement::Return(Some(value)) => {
                    let value = self.expr(value)?;
                    self.cleanup(0);
                    self.line(&format!("return {value};"));
                }
                Statement::Match { local, value, arms } => self.dispatch(*local, value, arms)?,
                Statement::StoreField(local, offset, value) => {
                    let saved = self.expr(value)?;
                    let field = self.field(*local, *offset, value.ty);
                    self.release(value.ty, &field);
                    self.line(&format!("{field} = {saved};"));
                }
            }
        }
        if !block.returns {
            self.cleanup(depth);
        }
        self.owners.truncate(depth);
        Ok(())
    }

    // C does not specify the evaluation order of call arguments. Materialize
    // each operand in source order, including calls that can print or fail.
    fn expr(&mut self, expr: &Expression) -> Result<String, String> {
        let ty = c_type(expr.ty);
        let mut texts = Vec::new();
        let rhs = match &expr.kind {
            Expr::Integer(i64::MIN) => "INT64_MIN".into(),
            Expr::Integer(n) => format!("INT64_C({n})"),
            Expr::Boolean(b) => i64::from(*b).to_string(),
            Expr::Float(value) => format!("{value:e}"),
            Expr::Local(id) => {
                let name = format!("v{id}");
                self.retain(expr.ty, &name);
                name
            }
            Expr::RecordField(local, offset) => {
                let name = self.field(*local, *offset, expr.ty);
                self.retain(expr.ty, &name);
                name
            }
            Expr::RecordNew(id, fields) => {
                let mut init = Vec::new();
                for field in fields {
                    init.push(self.expr(field)?);
                }
                format!("(R{id}){{ {} }}", init.join(", "))
            }
            Expr::Variant(id, tag, payload) => {
                let mut init = format!(".tag = {tag}");
                if let Some(payload) = payload {
                    write!(init, ", .m{tag} = {}", self.expr(payload)?).unwrap();
                }
                format!("(R{id}){{ {init} }}")
            }
            Expr::Move(id) => format!("v{id}"),
            Expr::Borrow(place) => self.place(place),
            Expr::FileStatus(status) => (*status as u8).to_string(),
            Expr::Text(s) => {
                // Three-digit octal escapes keep embedded NULs and UTF-8 bytes intact.
                let mut bytes = String::new();
                for b in s.bytes() {
                    write!(bytes, "\\{b:03o}").unwrap();
                }
                let size = s.len();
                format!("niron_literal((const unsigned char *)\"{bytes}\", {size})")
            }
            Expr::Arg(i) => format!("niron_arg({})", self.expr(i)?),
            Expr::NewBuffer => "niron_buffer_new()".into(),
            Expr::NewList => "niron_list_new()".into(),
            Expr::BufferEmpty(p) => format!("niron_buffer_empty({})", self.place(p)),
            Expr::BufferPop(p) => format!("niron_buffer_pop({})", self.place(p)),
            Expr::BufferPush(p, byte) => {
                format!("niron_buffer_push({}, {})", self.place(p), self.expr(byte)?)
            }
            Expr::BufferGet(p, i) => {
                format!("niron_buffer_get({}, {})", self.place(p), self.expr(i)?)
            }
            Expr::BufferSet(p, i, byte) => {
                let index = self.expr(i)?;
                let byte = self.expr(byte)?;
                format!("niron_buffer_set({}, {index}, {byte})", self.place(p))
            }
            Expr::CollectionSlice(p, start, end) => {
                let func = if p.ty == Type::Buffer {
                    "niron_buffer_slice"
                } else {
                    "niron_list_slice"
                };
                let start = self.expr(start)?;
                let end = self.expr(end)?;
                format!("{func}({}, {start}, {end})", self.place(p))
            }
            Expr::List(op, p, args) => {
                let op = match op {
                    ListOperation::Push => "push",
                    ListOperation::Pop => "pop",
                    ListOperation::Get => "get",
                    ListOperation::Set => "set",
                };
                let mut values = vec![self.place(p)];
                for arg in args {
                    values.push(self.expr(arg)?);
                }
                format!("niron_list_{op}({})", values.join(", "))
            }
            Expr::Utf8Error(p) => format!("niron_utf8_error({})", self.place(p)),
            Expr::Utf8Decode(p) => format!("niron_utf8_decode({})", self.place(p)),
            Expr::Utf8Encode(text) => {
                let value = self.expr(text)?;
                let call = format!("niron_utf8_encode({value})");
                texts.push(value);
                call
            }
            Expr::TextByte(text, index) => {
                let value = self.expr(text)?;
                let index = self.expr(index)?;
                let call = format!("niron_text_byte({value}, {index})");
                texts.push(value);
                call
            }
            Expr::TextSlice(text, start, end) => {
                let value = self.expr(text)?;
                let start = self.expr(start)?;
                let end = self.expr(end)?;
                let call = format!("niron_text_slice({value}, {start}, {end})");
                texts.push(value);
                call
            }
            Expr::Handle(op, args) => {
                let mut values = Vec::new();
                for arg in args {
                    let value = self.expr(arg)?;
                    if arg.ty == Type::Text {
                        texts.push(value.clone());
                    }
                    values.push(value);
                }
                let name = match op {
                    crate::hir::HandleOp::New => "file_new",
                    _ => op.name(),
                };
                format!("niron_{name}({})", values.join(", "))
            }
            Expr::File(op, path, p) => {
                let func = match op {
                    FileOperation::Read => "niron_file_read",
                    FileOperation::Write => "niron_file_write",
                };
                let path = self.expr(path)?;
                let call = format!("{func}({path}, {})", self.place(p));
                texts.push(path);
                call
            }
            Expr::Length(kind, value) => {
                let func = match kind {
                    LengthKind::Text => "niron_text_length",
                    LengthKind::TextBytes => "niron_text_bytes",
                    LengthKind::Buffer => "niron_buffer_length",
                    LengthKind::IntList => "niron_list_length",
                };
                let arg = self.expr(value)?;
                let call = format!("{func}({arg})");
                if value.ty == Type::Text {
                    texts.push(arg);
                }
                call
            }
            Expr::ArgCount => "niron_argc()".into(),
            Expr::Call(id, args) => {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.expr(arg)?);
                }
                format!("niron_fn{id}({})", values.join(", "))
            }
            Expr::Print(value) => {
                let func = match value.ty {
                    Type::Integer => "niron_print_integer",
                    Type::Float64 => "niron_print_float",
                    Type::Boolean => "niron_print_boolean",
                    Type::Text => "niron_print_text",
                    Type::FileStatus => "niron_print_file_status",
                    _ => return Err("C preview cannot print this type".into()),
                };
                let arg = self.expr(value)?;
                let call = format!("{func}({arg})");
                if value.ty == Type::Text {
                    texts.push(arg);
                }
                call
            }
            Expr::Assert(value) => format!("niron_assert({})", self.expr(value)?),
            Expr::Convert(value) if expr.ty == Type::Float64 => {
                format!("(double){}", self.expr(value)?)
            }
            Expr::Convert(value) => format!("niron_float_to_integer({})", self.expr(value)?),
            Expr::Negate(value) if expr.ty == Type::Float64 => format!("-{}", self.expr(value)?),
            Expr::Negate(value) => format!("niron_neg({})", self.expr(value)?),
            Expr::Binary(op, left, right) if left.ty == Type::Text => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                let call = match op {
                    Operator::Add => format!("niron_text_concat({a}, {b})"),
                    Operator::Eq => format!("niron_text_equals({a}, {b})"),
                    Operator::Ne => format!("!niron_text_equals({a}, {b})"),
                    _ => unreachable!("checked text operator"),
                };
                texts.extend([a, b]);
                call
            }
            Expr::Binary(op, left, right) => {
                let a = self.expr(left)?;
                let b = self.expr(right)?;
                match op {
                    Operator::Add if left.ty == Type::Float64 => format!("{a} + {b}"),
                    Operator::Sub if left.ty == Type::Float64 => format!("{a} - {b}"),
                    Operator::Mul if left.ty == Type::Float64 => format!("{a} * {b}"),
                    Operator::Div if left.ty == Type::Float64 => format!("{a} / {b}"),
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
        };
        if expr.ty == Type::Void {
            self.line(&format!("{rhs};"));
            for text in texts {
                self.release(Type::Text, &text);
            }
            return Ok(String::new());
        }
        let name = format!("t{}", self.next);
        self.next += 1;
        self.line(&format!("{ty} {name} = {rhs};"));
        if let Expr::Move(id) = &expr.kind {
            self.line(&format!("v{id} = ({ty}){{0}};"));
        }
        for text in texts {
            self.release(Type::Text, &text);
        }
        Ok(name)
    }
}
