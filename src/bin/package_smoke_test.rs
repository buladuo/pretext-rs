use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock before unix epoch")
        .as_millis();
    env::temp_dir().join(format!("{prefix}-{stamp}-{}", std::process::id()))
}

fn write_file(path: &Path, contents: &str) {
    fs::write(path, contents).unwrap_or_else(|error| {
        panic!("failed to write {}: {error}", path.display());
    });
}

fn run(command: &mut Command) {
    let status = command.status().expect("failed to launch process");
    assert!(status.success(), "command failed with status {status}");
}

fn main() {
    let repo_root = env::current_dir().expect("cwd");
    let temp_dir = unique_temp_dir("pretext-rs-smoke");
    fs::create_dir_all(&temp_dir).expect("create temp dir");

    let dep_path = repo_root.to_string_lossy().replace('\\', "\\\\");
    write_file(
        &temp_dir.join("Cargo.toml"),
        &format!(
            r#"[package]
name = "pretext-rs-smoke"
version = "0.1.0"
edition = "2024"

[dependencies]
pretext-rs = {{ path = "{dep_path}" }}
"#
        ),
    );

    fs::create_dir_all(temp_dir.join("src")).expect("create src dir");
    write_file(
        &temp_dir.join("src/main.rs"),
        r#"use pretext_rs::{layout, prepare};

fn main() {
    let prepared = prepare("hello world", "16px Test Sans", None);
    let result = layout(&prepared, 80.0, 20.0);
    assert!(result.line_count >= 1);
}
"#,
    );

    let mut cargo_check = Command::new("cargo");
    cargo_check.arg("check").current_dir(&temp_dir);
    run(&mut cargo_check);

    let _ = fs::remove_dir_all(&temp_dir);
    println!("package smoke test passed");
}
