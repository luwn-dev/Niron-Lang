use std::process::{Command, Output};

fn invoke(source: &str, action: &str, flags: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("views.nrn");
    std::fs::write(&path, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_niron"))
        .arg(action)
        .arg(path)
        .args(flags)
        .current_dir(dir.path())
        .output()
        .unwrap()
}

fn reject(source: &str, code: &str) {
    let out = invoke(source, "check", &["--json"]);
    assert_eq!(out.status.code(), Some(1), "{source}: {out:?}");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["diagnostics"][0]["code"], code, "{source}: {json}");
}

#[test]
fn shared_arguments_forward_and_end_at_call_boundary() {
    let source = r#"fn combine(a view Buffer, b view Buffer, n Int) returns Int
    return buffer_get(a, 0) + buffer_get(b, 0) + n

fn inspect(data view Buffer) returns Int
    var copy = buffer_slice(data, 0, len(data))
    push(copy, 0)
    return combine(data, data, len(data))

fn twice(a view IntList, b view IntList) returns Int
    return list_get(a, 0) + list_get(b, 0)

fn append(data borrow Buffer)
    let n = inspect(data)
    push(data, n)

fn main
    var data = buffer()
    push(data, 20)
    append(data)
    print(pop(data))
    var items = int_list()
    push(items, 21)
    print(twice(items, items))
    print(pop(items))
"#;
    let out = invoke(source, "run", &[]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"41\n42\n21\n");
}

#[test]
fn views_cannot_mutate_escape_or_upgrade() {
    for body in [
        "push(b, 1)",
        "buffer_push(b, 1)",
        "pop(b)",
        "buffer_set(b, 0, 1)",
        "print(file_read(\"input\", b))",
        "var owner = move b",
        "edit(b)",
        "edit(borrow b)",
        "list_set(items, 0, 1)",
        "list_pop(items)",
        "push(items, 0)",
    ] {
        let source = format!(
            "fn edit(x borrow Buffer)\n    return\nfn bad(b view Buffer, items view IntList)\n    {body}\nfn main\n    return\n"
        );
        reject(&source, "E119");
    }
    let invalid = "fn bad(x view Int)\n    return\nfn main\n    return\n";
    reject(invalid, "E119");
    let external = "extern fn bad(x view Buffer)\nfn main\n    return\n";
    reject(external, "E110");
}

#[test]
fn views_conflict_with_moves_and_writes_only_on_overlapping_storage() {
    let prefix = r#"struct Pair
    a Buffer
    b Buffer

fn read_write(a view Buffer, b borrow Buffer)
    push(b, len(a))

fn write_read(a borrow Buffer, b view Buffer)
    push(a, len(b))

fn observe(a view Buffer, n Int)
    print(n)

fn consume(a view Buffer, pair Pair)
    return

fn main
    var p = Pair(buffer(), buffer())
"#;
    let valid = format!("{prefix}    read_write(p.a, p.b)\n    observe(p.a, pop(p.b))\n");
    let out = invoke(&valid, "check", &[]);
    assert!(out.status.success(), "{out:?}");
    for body in [
        "read_write(p.a, p.a)",
        "write_read(p.a, p.a)",
        "observe(p.a, pop(p.a))",
        "consume(p.a, move p)",
        "observe(buffer(), 0)",
    ] {
        reject(&format!("{prefix}    {body}\n"), "E119");
    }
}

#[test]
fn view_remains_a_valid_type_name() {
    let source = "struct view\n    n Int\nfn f(x view)\n    print(x.n)\nfn main\n    f(view(42))\n";
    let out = invoke(source, "check", &[]);
    assert!(out.status.success(), "{out:?}");
}
