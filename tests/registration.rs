#![cfg(unix)]

use std::{fs, path::Path, process::Command};

#[test]
fn reject_conflicts_after_an_unrelated_repo() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("home-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let bb = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_bb"))
            .current_dir(&home)
            .env("HOME", &home)
            .env("XDG_DATA_HOME", &home)
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!stderr.contains("panicked"), "{stderr}");
        (output.stdout, stderr)
    };

    for name in ["alpha", "neovim", "third"] {
        assert!(Command::new("git")
            .current_dir(&home)
            .args(["init", "--quiet", name])
            .status()
            .unwrap()
            .success());
    }
    let register = |name: &str, path: &str| bb(&["standalone", "register", "--name", name, path]).1;
    for name in ["alpha", "neovim"] {
        let message = register(name, name);
        assert!(
            message.contains(&format!("registered \"{name}\" as standalone")),
            "{message}"
        );
    }
    let before = bb(&["list"]).0;
    assert!(!before.is_empty());
    let duplicate = register("neovim", "neovim");
    assert!(
        duplicate.contains("name \"neovim\" already exists"),
        "{duplicate}"
    );
    let alias = register("alias", "neovim");
    assert!(
        alias.contains("path is already registered as \"neovim\""),
        "{alias}"
    );
    let case = register("NeoVim", "third");
    assert!(case.contains("case-insensitively"), "{case}");
    assert_eq!(bb(&["list"]).0, before);
    fs::remove_dir_all(home).unwrap();
}
