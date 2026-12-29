use std::fs;
use std::path::Path;
use std::process::Command;

fn compiler() -> Command {
    Command::new(env!("CARGO_BIN_EXE_niron"))
}

#[test]
fn stream_counts_empty_exact_and_partial_chunks_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("stream.exe");
    let build = compiler()
        .args(["build", "examples/stream.nrn", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(build.status.success(), "{build:?}");
    let path = dir.path().join("байты с пробелами.bin");
    for size in [0, 4096, 8195] {
        let bytes: Vec<u8> = (0..=255).cycle().take(size).collect();
        fs::write(&path, &bytes).unwrap();
        let out = Command::new(&executable).arg(&path).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, format!("{size}\n").as_bytes());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

fn run(root: &Path, program: &str) {
    fs::write(root.join("handles.nrn"), program).unwrap();
    let out = compiler()
        .args(["run", "handles.nrn"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"ok\n");
}

#[test]
fn status_errors_leave_the_handle_and_buffer_usable() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("in.bin"), [0, 13, 10, 255]).unwrap();
    run(
        dir.path(),
        r#"fn main
    var f = file_handle()
    var bytes = buffer()
    push(bytes, 77)
    assert(file_close(f) == FileStatus.io_error)
    assert(file_write_chunk(f, bytes) == FileStatus.io_error)
    assert(file_read_chunk(f, bytes, 2) == FileStatus.io_error)
    assert(file_open_read(f, "missing.bin") == FileStatus.not_found)
    assert(file_open_read(f, "") == FileStatus.invalid_path)
    assert(file_open_read(f, "in.bin") == FileStatus.ok)
    assert(file_open_write(f, "never.bin") == FileStatus.io_error)
    assert(file_open_read(f, "in.bin") == FileStatus.io_error)
    assert(file_write_chunk(f, bytes) == FileStatus.io_error)
    assert(file_read_chunk(f, bytes, -1) == FileStatus.io_error)
    assert(file_read_chunk(f, bytes, 0) == FileStatus.io_error)
    assert(len(bytes) == 1)
    assert(file_read_chunk(f, bytes, 3) == FileStatus.ok)
    assert(len(bytes) == 4)
    assert(file_read_chunk(f, bytes, 3) == FileStatus.ok)
    assert(len(bytes) == 5)
    assert(file_read_chunk(f, bytes, 3) == FileStatus.ok)
    assert(len(bytes) == 5)
    assert(file_close(f) == FileStatus.ok)
    assert(file_close(f) == FileStatus.io_error)
    assert(file_open_write(f, "данные 1.bin") == FileStatus.ok)
    assert(file_read_chunk(f, bytes, 2) == FileStatus.io_error)
    assert(file_write_chunk(f, bytes) == FileStatus.ok)
    assert(file_write_chunk(f, bytes) == FileStatus.ok)
    assert(len(bytes) == 5)
    print(file_close(f))
"#,
    );
    assert!(!dir.path().join("never.bin").exists());
    let saved = fs::read(dir.path().join("данные 1.bin")).unwrap();
    assert_eq!(saved, [77, 0, 13, 10, 255].repeat(2));
}

#[test]
fn nested_owners_move_borrow_and_close_on_return() {
    let dir = tempfile::tempdir().unwrap();
    run(
        dir.path(),
        r#"struct Writer
    file FileHandle

struct State
    writer Writer
    data Buffer

fn append(f borrow FileHandle, bytes borrow Buffer)
    assert(file_write_chunk(f, bytes) == FileStatus.ok)

fn finish(state State)
    append(state.writer.file, state.data)
    return

fn main
    var f = file_handle()
    assert(file_open_write(f, "owned.bin") == FileStatus.ok)
    var state = State(Writer(move f), buffer())
    push(state.data, 42)
    append(state.writer.file, state.data)
    finish(move state)
    var result = buffer()
    assert(file_read("owned.bin", result) == FileStatus.ok)
    assert(len(result) == 2)
    assert(pop(result) == 42)
    assert(pop(result) == 42)
    print("ok")
"#,
    );
}

#[test]
fn handles_cannot_escape_a_borrow_or_be_used_after_move() {
    for (body, code) in [
        ("file_close(f)", "E117"),
        ("file_open_read(f, \"in.bin\")", "E117"),
        ("var g = move f\n    print(file_close(f))", "E116"),
        (
            "var g = move f\n    print(file_read_chunk(f, bytes, 1))",
            "E116",
        ),
        (
            "var other = move bytes\n    print(file_write_chunk(f, bytes))",
            "E116",
        ),
        ("print(file_read_chunk(f, bytes, true))", "E103"),
        ("print(file_open_write(f, 1))", "E103"),
        ("use_pair(f, f)", "E119"),
    ] {
        reject(
            &format!(
                "fn use_pair(a borrow FileHandle, b borrow FileHandle)\n    return\nfn main\n    var f = file_handle()\n    var bytes = buffer()\n    {body}\n"
            ),
            code,
        );
    }
    reject(
        "fn escape(f borrow FileHandle) returns FileHandle\n    return move f\nfn main\n    return\n",
        "E119",
    );
}

fn reject(program: &str, code: &str) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("bad.nrn"), program).unwrap();
    let out = compiler()
        .args(["check", "bad.nrn", "--json"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{program}: {out:?}");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["diagnostics"][0]["code"], code, "{program}: {json}");
}

#[cfg(target_os = "linux")]
#[test]
fn full_device_reports_write_or_close_failure_and_consumes_stream() {
    let dir = tempfile::tempdir().unwrap();
    run(
        dir.path(),
        r#"fn main
    var f = file_handle()
    var bytes = buffer()
    push(bytes, 42)
    assert(file_open_write(f, "/dev/full") == FileStatus.ok)
    let written = file_write_chunk(f, bytes)
    let closed = file_close(f)
    if written == FileStatus.ok
        assert(closed == FileStatus.io_error)
    else
        assert(written == FileStatus.io_error)
    assert(file_close(f) == FileStatus.io_error)
    assert(pop(bytes) == 42)
    assert(file_open_write(f, "again.bin") == FileStatus.ok)
    print(file_close(f))
"#,
    );
}
