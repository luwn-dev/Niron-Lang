use std::fs;
use std::path::Path;
use std::process::Command;

fn run(path: &Path) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_niron"))
        .arg("run")
        .arg(path)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    output.stdout
}

#[test]
fn nested_results_run_native() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/results.nrn");
    assert_eq!(run(&path), b"invalid index\nmissing\n2\n");
}

#[test]
fn public_instances_share_resolved_payload_types_across_modules() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("api.nrn"),
        r#"pub struct Item
    label Text

pub fn make returns Result(Option(Item), Integer)
    let item = Item("a" + "b")
    return Result(Option(Item), Int).Ok(Option(Item).Some(item))
"#,
    )
    .unwrap();
    let path = dir.path().join("main.nrn");
    fs::write(
        &path,
        r#"import "api.nrn" as api

fn show(result Result(Option(api.Item), Int))
    match result
        Ok(option)
            match option
                Some(item)
                    print(item.label)
                None
                    print("none")
        Err(n)
            print(n)

fn main
    show(api.make())
    show(Result(Option(api.Item), Integer).Err(42))
"#,
    )
    .unwrap();
    assert_eq!(run(&path), b"ab\n42\n");
}

#[test]
fn user_functions_and_nominal_types_keep_their_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("main.nrn");
    fs::write(
        &path,
        r#"enum Result
    Done

fn Option(n Int) returns Int
    return n

fn main
    match Result.Done
        Done
            match Option(Int).Some(Option(42))
                Some(n)
                    print(n)
                None
                    return
"#,
    )
    .unwrap();
    assert_eq!(run(&path), b"42\n");
}

#[test]
fn invalid_instances_fail_before_codegen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("main.nrn");
    for source in [
        "fn main\n    let x = Array2(Int)(1, true)",
        "fn main\n    let x = Array2(Int)(1)",
        "fn main\n    let x = Pair(Int, Text)(1, 2)",
        "fn main\n    let x = Pair(Int, Buffer)(1, buffer())",
        "struct A\n    b Buffer\nfn main\n    let x = Array2(A)(A(buffer()), A(buffer()))",
        "fn f returns Pair(Int, Int)\n    return Array2(Int)(1, 2)\nfn main\n    print(1)",
        "fn f returns Result(Int, Int)\n    return Pair(Int, Int)(1, 2)\nfn main\n    print(1)",
        "fn main\n    let x = Option(Buffer).None",
        "fn main\n    let x = Result(Int, Text).Ok(true)",
        "fn main\n    let x = Option(Int).None(1)",
        "fn main\n    let x = Option(Int).Some",
        "fn main\n    let x = Result(Int).Err(1)",
        "fn main\n    match Option(Int).None\n        None\n            return",
        "fn f returns Option(Int)\n    return Option(Bool).None\nfn main\n    print(1)",
        "struct A\n    x Int\npub fn f returns Option(A)\n    return Option(A).None\nfn main\n    print(1)",
    ] {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_niron"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
    }
}

#[test]
fn arrays_and_pairs_use_copyable_fields_across_modules() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("api.nrn"),
        r#"pub struct Label
    name Text

pub fn make returns Pair(Label, Array2(Int))
    let label = Label("na" + "me")
    return Pair(Label, Array2(Int))(label, Array2(Int)(20, 22))
"#,
    )
    .unwrap();
    let path = dir.path().join("main.nrn");
    fs::write(
        &path,
        r#"import "api.nrn" as api

fn show(item Pair(api.Label, Array2(Integer)))
    print(item.first.name)
    print(item.second.first + item.second.second)

fn Pair(n Int) returns Int
    return n

fn main
    let item = api.make()
    show(item)
    let labels = Array2(Text)(item.first.name, "x" + "y")
    let result = Option(Array2(Text)).Some(labels)
    match result
        Some(names)
            print(names.first + names.second)
        None
            return
    print(Pair(7))
"#,
    )
    .unwrap();
    let format = Command::new(env!("CARGO_BIN_EXE_niron"))
        .args(["format", "--check"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(format.status.success(), "{format:?}");
    assert_eq!(run(&path), b"name\n42\nnamexy\n7\n");
}
