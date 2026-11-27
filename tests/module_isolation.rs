//! Reference isolation check across protocol modules.
//!
//! `docs/design/architecture.md` requires protocol modules to stay independent. The
//! check runs as part of `cargo test`, so a new protocol joins it automatically.

use std::fs;
use std::path::{Path, PathBuf};

fn protocol_modules(root: &Path) -> Vec<(String, PathBuf)> {
    let mut modules = Vec::new();
    let entries = fs::read_dir(root)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", root.display()));
    for entry in entries {
        let entry = entry.expect("failed to read directory entry");
        let path = entry.path();
        if path.is_dir() {
            modules.push((entry.file_name().to_string_lossy().into_owned(), path));
        }
    }
    modules.sort();
    modules
}

fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("failed to read {}: {error}", directory.display()));
        for entry in entries {
            let entry = entry.expect("failed to read directory entry");
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

#[test]
fn protocols_do_not_reference_each_other() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("protocols");
    let modules = protocol_modules(&root);
    assert!(
        !modules.is_empty(),
        "no protocol module found under {}, the isolation check would pass vacuously",
        root.display()
    );

    let mut scanned = 0_usize;
    let mut violations = Vec::new();
    for (name, directory) in &modules {
        let mut forbidden = Vec::new();
        for (other, _) in &modules {
            if other == name {
                continue;
            }
            forbidden.push(format!("protocols::{other}"));
        }

        for file in rust_files(directory) {
            scanned += 1;
            let source = fs::read_to_string(&file)
                .unwrap_or_else(|error| panic!("failed to read {}: {error}", file.display()));
            for (index, line) in source.lines().enumerate() {
                for needle in &forbidden {
                    if line.contains(needle.as_str()) {
                        violations.push(format!(
                            "{}:{}: `{name}` references `{needle}`",
                            file.display(),
                            index + 1
                        ));
                    }
                }
            }
        }
    }

    assert!(
        scanned > 0,
        "no Rust file found under {}, the isolation check would pass vacuously",
        root.display()
    );
    assert!(
        violations.is_empty(),
        "protocol modules must not reference each other:\n{}",
        violations.join("\n")
    );
}
