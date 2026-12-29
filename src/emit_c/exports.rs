//! Explicit library mode exports only checked, root-module scalar functions.
use super::c_type;
use crate::hir::Program;
use crate::syntax::Type;
use std::fmt::Write;

pub fn exports(program: &Program, header: bool) -> Result<String, String> {
    if program.exports.is_empty() {
        return Err("expected at least one public function in the root module".into());
    }
    let mut output = String::new();
    if header {
        output.push_str(
            "#pragma once\n#include <stdint.h>\n#ifdef __cplusplus\nextern \"C\" {\n#endif\n",
        );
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
        output.push_str("#ifdef __cplusplus\n}\n#endif\n");
    }
    Ok(output)
}
