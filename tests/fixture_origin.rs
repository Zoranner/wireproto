//! Fixture provenance check.
//!
//! Documentation-derived fixtures carry `.synthetic` in the file name. A captured
//! fixture has no marker and must be named with its source in the protocol's
//! `tests/mod.rs`.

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

#[test]
fn fixtures_record_their_origin() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("protocols");
    let modules = protocol_modules(&root);
    assert!(
        !modules.is_empty(),
        "no protocol module found under {}, the fixture check would pass vacuously",
        root.display()
    );

    let readme_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let readme = fs::read_to_string(&readme_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", readme_path.display()));
    let mut fixtures = 0_usize;
    let mut violations = Vec::new();
    if !readme.contains("synthetic") || !readme.contains("captured") {
        violations.push(format!(
            "{}: must state the synthetic and captured fixture origins",
            readme_path.display()
        ));
    }
    for (name, directory) in &modules {
        let tests_mod = directory.join("tests").join("mod.rs");
        let statement = match fs::read_to_string(&tests_mod) {
            Ok(statement) => statement,
            Err(error) => {
                violations.push(format!(
                    "{}: failed to read the fixture statement: {error}",
                    tests_mod.display()
                ));
                continue;
            }
        };
        if !statement.contains("synthetic") || !statement.contains("captured") {
            violations.push(format!(
                "{}: must state whether fixtures are synthetic or captured",
                tests_mod.display()
            ));
        }

        let fixtures_dir = directory.join("tests").join("fixtures");
        let entries = match fs::read_dir(&fixtures_dir) {
            Ok(entries) => entries,
            Err(error) => {
                violations.push(format!(
                    "{}: failed to read fixtures for `{name}`: {error}",
                    fixtures_dir.display()
                ));
                continue;
            }
        };

        let mut module_fixtures = 0_usize;
        for entry in entries {
            let entry = entry.expect("failed to read fixture entry");
            if !entry
                .file_type()
                .expect("failed to read fixture type")
                .is_file()
            {
                continue;
            }
            module_fixtures += 1;
            fixtures += 1;
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if file_name.contains(".synthetic") {
                continue;
            }
            if !statement.contains(&file_name) {
                violations.push(format!(
                    "{}: fixture `{file_name}` has no `.synthetic` marker and is not named with its source in {}",
                    entry.path().display(),
                    tests_mod.display()
                ));
            }
        }

        if module_fixtures == 0 {
            violations.push(format!(
                "{}: no fixture found for `{name}`",
                fixtures_dir.display()
            ));
        }
    }

    assert!(
        fixtures > 0,
        "no fixture found under {}, the fixture check would pass vacuously",
        root.display()
    );
    assert!(
        violations.is_empty(),
        "fixture origin check failed:\n{}",
        violations.join("\n")
    );
}
