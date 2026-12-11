//! Capability mode, checked on the real binary: `cap_enter` cannot be
//! undone, so it never runs inside the unit tests.

use std::process::Command;

#[test]
fn capability_mode_refuses_new_files() {
    let out = Command::new(env!("CARGO_BIN_EXE_wizard-quest"))
        .arg("--sandbox-check")
        .output()
        .expect("run the game");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    if cfg!(target_os = "freebsd") {
        assert!(text.contains("capability mode: on"), "{text}");
        assert!(text.contains("refused (ECAPMODE)"), "{text}");
        assert!(text.contains("refused (ENOTCAPABLE)"), "{text}");
    } else {
        assert!(text.contains("FreeBSD only"), "{text}");
    }
}
