use std::process::Command;

#[test]
fn scalar_program_runs_with_available_backends() {
    let compiler = env!("CARGO_BIN_EXE_niron");
    let source = "examples/scalars.nrn";
    let default = Command::new(compiler)
        .args(["run", source])
        .output()
        .unwrap();
    assert!(default.status.success(), "{default:?}");
    assert_eq!(default.stdout, b"33\ntrue\n");
    let c = Command::new(compiler)
        .args(["run", source, "--backend", "c"])
        .output()
        .unwrap();
    assert!(c.status.success(), "{c:?}");
    assert_eq!(c.stdout, default.stdout);
    let native = Command::new(compiler)
        .args(["run", source, "--backend", "cranelift"])
        .output()
        .unwrap();
    if cfg!(feature = "cranelift") {
        assert!(native.status.success(), "{native:?}");
        assert_eq!(native.stdout, default.stdout);
    } else {
        assert_eq!(native.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&native.stderr).contains("without Cranelift"));
    }
}
