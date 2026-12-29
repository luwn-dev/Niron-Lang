//! Checked C declarations for external symbols and public scalar functions.
use super::c_type;
use crate::hir::{FunctionBody, Program};
use crate::syntax::Type;
use std::fmt::Write;

const HEADER: &str =
    "#pragma once\n#include <stdint.h>\n#ifdef __cplusplus\nextern \"C\" {\n#endif\n";
const FOOTER: &str = "#ifdef __cplusplus\n}\n#endif\n";

// The lexer already enforces ASCII identifiers. Keep the actual linker name:
// silently renaming a foreign symbol would check a different host function.
fn portable_name(name: &str) -> bool {
    const RESERVED: &str = "
        main alignas alignof and and_eq asm auto bitand bitor bool break case catch char
        char8_t char16_t char32_t class compl concept const consteval constexpr constinit
        const_cast continue co_await co_return co_yield decltype default delete do double
        dynamic_cast else enum explicit export extern false float for friend goto if inline
        int long mutable namespace new noexcept not not_eq nullptr operator or or_eq private
        protected public register reinterpret_cast requires restrict return short signed
        sizeof static static_assert static_cast struct switch template this thread_local
        throw true try typedef typeid typename typeof typeof_unqual union unsigned using
        virtual void volatile wchar_t while xor xor_eq
    ";
    !name.starts_with('_')
        && !name.contains("__")
        && !name.ends_with("_t")
        && !RESERVED.split_ascii_whitespace().any(|word| word == name)
}

pub fn imports(program: &Program) -> Result<String, String> {
    let mut symbols = Vec::new();
    for function in &program.functions {
        if let FunctionBody::External(name) = &function.body {
            symbols.push((name, function));
        }
    }
    symbols.sort_unstable_by_key(|(name, _)| *name);
    let mut output = String::from(HEADER);
    for (name, function) in symbols {
        if !portable_name(name) {
            return Err(format!("cannot declare '{name}' in a portable C header"));
        }
        let params = if function.parameters.is_empty() {
            "void".into()
        } else {
            function
                .parameters
                .iter()
                .copied()
                .map(c_type)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let result = c_type(function.result);
        writeln!(output, "#ifdef {name}").unwrap();
        writeln!(output, "#error \"macro conflicts with {name}\"").unwrap();
        writeln!(output, "#endif").unwrap();
        writeln!(output, "{result} {name}({params});").unwrap();
    }
    output.push_str(FOOTER);
    Ok(output)
}

pub fn exports(program: &Program, header: bool) -> Result<String, String> {
    if program.exports.is_empty() {
        return Err("expected at least one public function in the root module".into());
    }
    let mut output = String::new();
    if header {
        output.push_str(HEADER);
    }
    for (name, id) in &program.exports {
        let function = &program.functions[*id];
        let supported = |ty: &Type| matches!(ty, Type::Integer | Type::Float64);
        if !function.parameters.iter().all(supported)
            || (function.result != Type::Void && !supported(&function.result))
        {
            return Err(format!(
                "cannot export '{name}': expected Int or Float64 ABI"
            ));
        }
        let result = c_type(function.result);
        let mut params = Vec::new();
        let mut args = Vec::new();
        for (i, &ty) in function.parameters.iter().enumerate() {
            params.push(format!("{} a{i}", c_type(ty)));
            args.push(format!("a{i}"));
        }
        if params.is_empty() {
            params.push("void".into());
        }
        let parameters = params.join(", ");
        write!(output, "{result} niron_api_{name}({parameters})").unwrap();
        if header {
            output.push_str(";\n");
        } else {
            let ret = if function.result == Type::Void {
                ""
            } else {
                "return "
            };
            let args = args.join(", ");
            writeln!(output, " {{ {ret}niron_fn{id}({args}); }}").unwrap();
        }
    }
    if header {
        output.push_str(FOOTER);
    }
    Ok(output)
}
