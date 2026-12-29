use std::process::Command;

#[test]
fn standard_library_scenarios() {
    let compiler = env!("CARGO_BIN_EXE_niron");
    for module in ["std/int_map.nrn", "std/byte_arena.nrn", "std/tests.nrn"] {
        let formatted = Command::new(compiler)
            .args(["format", "--check", module])
            .output()
            .unwrap();
        assert!(formatted.status.success(), "{module}: {formatted:?}");
    }
    let tests = Command::new(compiler)
        .args(["test", "std/tests.nrn"])
        .output()
        .unwrap();
    assert!(tests.status.success(), "{tests:?}");
    assert!(tests.stdout.ends_with(b"4 passed, 0 failed\n"));
}
