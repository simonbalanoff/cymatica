use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn reference_experiment_exports_artifacts_and_refuses_overwrite() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("cymatica-{}-{unique}", std::process::id()));
    let directory = root.join("demo");
    let binary = env!("CARGO_BIN_EXE_cymatica");
    let result = Command::new(binary)
        .arg("demo")
        .arg(&directory)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for name in [
        "run.json",
        "comparison.svg",
        "excitation.wav",
        "target.pgm",
        "equilibrium.pgm",
        "particles.pgm",
        "candidates.csv",
    ] {
        assert!(directory.join(name).metadata().unwrap().len() > 0);
    }
    let manifest = std::fs::read(directory.join("run.json")).unwrap();
    let repeat = Command::new(binary)
        .arg("demo")
        .arg(&directory)
        .output()
        .unwrap();
    assert!(!repeat.status.success());
    assert_eq!(std::fs::read(directory.join("run.json")).unwrap(), manifest);
    let invalid = root.join("invalid");
    assert!(
        !Command::new(binary)
            .args(["forward", "24000"])
            .arg(&invalid)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!invalid.exists());
    assert!(
        !Command::new(binary)
            .arg("unknown")
            .output()
            .unwrap()
            .status
            .success()
    );
    std::fs::remove_dir_all(root).unwrap();
}
