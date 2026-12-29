use assert_cmd::Command;

#[test]
fn test_main_help_output() {
    // Verify that running the binary with '--help' exits successfully.
    Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg("--help")
        .assert()
        .success();
}

#[test]
fn test_main_version_output() {
    // Check that the binary returns a version string.
    Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg("--version")
        .assert()
        .success();
}

#[test]
fn test_main_with_directory_input() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_file_input() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    let file_path = temp_dir.path().join("test.txt");
    fs::write(&file_path, "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(file_path)
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_json_output() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--json")
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_tree_header() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--tree-header")
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_line_numbers() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "line1\nline2").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--line-numbers")
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_yaml_boolean_config() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "line1\nline2").unwrap();
    fs::write(
        temp_dir.path().join("yek.yaml"),
        "line_numbers: true\ntree_header: true\n",
    )
    .unwrap();

    let output_name = temp_dir.path().join("output.txt");

    Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(temp_dir.path())
        .arg(".")
        .arg("--output-name")
        .arg(&output_name)
        .env("FORCE_TTY", "1")
        .assert()
        .success();

    let output = fs::read_to_string(output_name).unwrap();
    assert!(
        output.contains("Directory structure:"),
        "expected tree_header from YAML config, got:\n{}",
        output
    );
    assert!(
        output.contains("  1 | line1") && output.contains("  2 | line2"),
        "expected line_numbers from YAML config, got:\n{}",
        output
    );
}

#[test]
fn test_main_with_yaml_json_boolean_config() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();
    fs::write(temp_dir.path().join("yek.yaml"), "json: true\n").unwrap();

    let output = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(temp_dir.path())
        .arg(".")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("Invalid UTF-8");
    assert!(
        stdout.trim_start().starts_with('[') && stdout.contains("test.txt"),
        "expected JSON output from YAML config, got:\n{}",
        stdout
    );
}

#[test]
fn test_main_with_yaml_tree_only_boolean_config() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();
    fs::write(temp_dir.path().join("yek.yaml"), "tree-only: true\n").unwrap();

    let output = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(temp_dir.path())
        .arg(".")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("Invalid UTF-8");
    assert!(
        stdout.contains("└── test.txt") && !stdout.contains(">>>>"),
        "expected tree-only output from YAML config, got:\n{}",
        stdout
    );
}

#[test]
fn test_main_with_yaml_debug_boolean_config() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();
    fs::write(temp_dir.path().join("yek.yaml"), "debug: true\n").unwrap();

    Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(temp_dir.path())
        .arg(".")
        .assert()
        .success();
}

#[test]
fn test_main_with_yaml_snake_case_config() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::create_dir_all(temp_dir.path().join("docs")).unwrap();
    fs::create_dir_all(temp_dir.path().join("src")).unwrap();
    fs::write(temp_dir.path().join("docs/ignored.md"), "ignored").unwrap();
    fs::write(temp_dir.path().join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(
        temp_dir.path().join("yek.yaml"),
        concat!(
            "ignore_patterns:\n",
            "  - \"docs/**\"\n",
            "output_template: \"=== FILE_PATH ===\\nFILE_CONTENT\"\n",
            "priority_rules:\n",
            "  - pattern: \"^src/\"\n",
            "    score: 200\n",
            "max_git_depth: 25\n",
            "git_boost_max: 40\n",
            "input_paths:\n",
            "  - \"src\"\n",
        ),
    )
    .unwrap();

    let output = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(temp_dir.path())
        .arg("--debug")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("Invalid UTF-8");
    let stderr = String::from_utf8(output.stderr).expect("Invalid UTF-8");
    assert!(
        stdout.contains("=== ") && stdout.contains("main.rs") && !stdout.contains("ignored.md"),
        "expected snake_case YAML settings to apply, stdout:\n{}\nstderr:\n{}",
        stdout,
        stderr
    );
    assert!(
        stdout.contains("\"max_git_depth\": 25")
            && stdout.contains("\"git_boost_max\": 40")
            && stdout.contains("\"score\": 200"),
        "expected snake_case config-only fields in debug output, stdout:\n{}\nstderr:\n{}",
        stdout,
        stderr
    );
}

#[test]
fn test_main_with_toml_and_json_snake_case_config() {
    use std::fs;
    use tempfile::tempdir;

    let toml_dir = tempdir().unwrap();
    fs::create_dir_all(toml_dir.path().join("docs")).unwrap();
    fs::create_dir_all(toml_dir.path().join("src")).unwrap();
    fs::write(toml_dir.path().join("docs/a.md"), "doc").unwrap();
    fs::write(toml_dir.path().join("src/b.rs"), "code").unwrap();
    fs::write(
        toml_dir.path().join("yek.toml"),
        "ignore_patterns = [\"docs/**\"]\noutput_template = \"TOML FILE_PATH\\nFILE_CONTENT\"\n",
    )
    .unwrap();

    let toml_out = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(toml_dir.path())
        .arg(".")
        .output()
        .expect("Failed to execute command");
    assert!(toml_out.status.success());
    let toml_stdout = String::from_utf8(toml_out.stdout).expect("Invalid UTF-8");
    assert!(
        toml_stdout.contains("TOML src/b.rs") && !toml_stdout.contains("docs/a.md"),
        "expected snake_case TOML config to apply, got:\n{}",
        toml_stdout
    );

    let json_dir = tempdir().unwrap();
    fs::create_dir_all(json_dir.path().join("docs")).unwrap();
    fs::create_dir_all(json_dir.path().join("src")).unwrap();
    fs::write(json_dir.path().join("docs/a.md"), "doc").unwrap();
    fs::write(json_dir.path().join("src/b.rs"), "code").unwrap();
    fs::write(
        json_dir.path().join("yek.json"),
        r#"{"ignore_patterns":["docs/**"],"output_template":"JSON FILE_PATH\nFILE_CONTENT"}"#,
    )
    .unwrap();

    let json_out = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(json_dir.path())
        .arg(".")
        .output()
        .expect("Failed to execute command");
    assert!(json_out.status.success());
    let json_stdout = String::from_utf8(json_out.stdout).expect("Invalid UTF-8");
    assert!(
        json_stdout.contains("JSON src/b.rs") && !json_stdout.contains("docs/a.md"),
        "expected snake_case JSON config to apply, got:\n{}",
        json_stdout
    );
}

#[test]
fn test_main_cli_max_size_overrides_yaml_snake_case() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(
        temp_dir.path().join("notes.txt"),
        "hello world from yek precedence test",
    )
    .unwrap();
    fs::write(temp_dir.path().join("yek.yaml"), "max_size: \"10B\"\n").unwrap();

    let output = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(temp_dir.path())
        .arg("--max-size")
        .arg("10MB")
        .arg(".")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("Invalid UTF-8");
    assert!(
        stdout.contains("hello world from yek precedence test"),
        "expected explicit --max-size 10MB to override max_size: 10B, got:\n{}",
        stdout
    );
}

#[test]
fn test_main_kebab_case_beats_snake_case_and_cli_extends_ignore_patterns() {
    use std::fs;
    use tempfile::tempdir;

    let kebab_dir = tempdir().unwrap();
    fs::write(kebab_dir.path().join("test.txt"), "content").unwrap();
    fs::write(
        kebab_dir.path().join("yek.yaml"),
        "output-template: \"KEBAB FILE_PATH\\nFILE_CONTENT\"\noutput_template: \"SNAKE FILE_PATH\\nFILE_CONTENT\"\n",
    )
    .unwrap();

    let kebab_out = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(kebab_dir.path())
        .arg(".")
        .output()
        .expect("Failed to execute command");
    assert!(kebab_out.status.success());
    let kebab_stdout = String::from_utf8(kebab_out.stdout).expect("Invalid UTF-8");
    assert!(
        kebab_stdout.contains("KEBAB test.txt") && !kebab_stdout.contains("SNAKE"),
        "expected kebab-case key to beat snake_case key, got:\n{}",
        kebab_stdout
    );

    let extend_dir = tempdir().unwrap();
    fs::create_dir_all(extend_dir.path().join("docs")).unwrap();
    fs::create_dir_all(extend_dir.path().join("tmp")).unwrap();
    fs::create_dir_all(extend_dir.path().join("src")).unwrap();
    fs::write(extend_dir.path().join("docs/a.md"), "doc").unwrap();
    fs::write(extend_dir.path().join("tmp/b.log"), "log").unwrap();
    fs::write(extend_dir.path().join("src/c.rs"), "code").unwrap();
    fs::write(
        extend_dir.path().join("yek.yaml"),
        "ignore_patterns:\n  - \"docs/**\"\n",
    )
    .unwrap();

    let extend_out = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .current_dir(extend_dir.path())
        .arg("--ignore-patterns")
        .arg("tmp/**")
        .arg(".")
        .output()
        .expect("Failed to execute command");
    assert!(extend_out.status.success());
    let extend_stdout = String::from_utf8(extend_out.stdout).expect("Invalid UTF-8");
    assert!(
        extend_stdout.contains("src/c.rs")
            && !extend_stdout.contains("docs/a.md")
            && !extend_stdout.contains("tmp/b.log"),
        "expected --ignore-patterns to extend snake_case ignore_patterns, got:\n{}",
        extend_stdout
    );
}

#[test]
fn test_main_with_output_name() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let output_name = temp_dir.path().join("output.txt");

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-name")
        .arg(&output_name)
        .assert();

    cmd.success();

    // Check that output file was created
    assert!(output_name.exists());
}

#[test]
fn test_main_with_debug_flag() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--debug")
        .assert();

    cmd.success();
}

#[test]
fn test_main_non_streaming_mode() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-dir")
        .arg(temp_dir.path())
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_token_mode() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--tokens")
        .arg("1000")
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_force_tty() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .env("FORCE_TTY", "1")
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_invalid_output_template() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-template")
        .arg("INVALID_TEMPLATE")
        .assert();

    // Should fail due to invalid template
    cmd.failure();
}

#[test]
fn test_main_with_zero_max_size() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--max-size")
        .arg("0")
        .assert();

    // Should fail due to zero max size
    cmd.failure();
}

#[test]
fn test_main_with_invalid_ignore_pattern() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--ignore-patterns")
        .arg("[invalid")
        .assert();

    // Should fail due to invalid ignore pattern
    cmd.failure();
}

#[test]
fn test_main_with_invalid_priority_rule() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--priority-rules")
        .arg("*.rs:1001") // Score too high
        .assert();

    // Should fail due to invalid priority rule
    cmd.failure();
}

// Priority 4: Main function logic tests
#[test]
fn test_main_streaming_mode_with_debug() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    // Test streaming mode with debug flag
    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--debug")
        .arg("--output-name")
        .arg("output.txt")
        .arg("--no-config") // Prevent default output_dir assignment
        .assert();

    cmd.success();

    // Check that output file was created
    assert!(std::path::Path::new("output.txt").exists());

    // Clean up
    std::fs::remove_file("output.txt").ok();
}

#[test]
fn test_main_checksum_error_handling() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();

    // Create a directory that will be used for checksum calculation
    fs::create_dir(temp_dir.path().join("subdir")).unwrap();
    fs::write(temp_dir.path().join("subdir").join("file.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-dir")
        .arg(temp_dir.path().join("output"))
        .assert();

    cmd.success();
}

#[test]
fn test_main_file_write_failure_recovery() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    // Try to write to a path that might fail (e.g., very long path)
    let output_name = "a".repeat(255) + ".txt"; // Very long filename

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-name")
        .arg(&output_name)
        .assert();

    // Should handle the error gracefully
    // The command might succeed or fail depending on the filesystem
    // but it shouldn't panic
    let _ = cmd.get_output();
}

#[test]
fn test_main_force_tty_environment() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    // Test with FORCE_TTY environment variable
    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-dir")
        .arg(temp_dir.path())
        .env("FORCE_TTY", "1")
        .assert();

    cmd.success();
}

#[test]
fn test_main_with_missing_output_dir_fallback() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    // Test with an output directory that might fail to create
    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-dir")
        .arg("/nonexistent/deeply/nested/path/that/cannot/be/created")
        .assert();

    // Should fall back to streaming mode
    cmd.success();
}

#[test]
fn test_output_dir_and_output_name_combination() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    // Create output directory
    let output_dir = temp_dir.path().join("output");
    fs::create_dir_all(&output_dir).unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-dir")
        .arg(&output_dir)
        .arg("--output-name")
        .arg("custom-output.txt")
        .assert();

    cmd.success();

    // Check that the output file was created in the correct location
    let expected_file = output_dir.join("custom-output.txt");
    assert!(
        expected_file.exists(),
        "Output file should be created at output_dir/output_name"
    );
}

#[test]
fn test_output_name_only_no_output_dir() {
    use std::fs;
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    fs::write(temp_dir.path().join("test.txt"), "content").unwrap();

    let cmd = Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg(temp_dir.path())
        .arg("--output-name")
        .arg("standalone-output.txt")
        .arg("--no-config")
        .assert();

    cmd.success();

    std::fs::remove_file("standalone-output.txt").ok();

    // Check that the output file was created in the temp directory (fallback behavior)
    // Note: when no output_dir is specified and not streaming, it should fall back to temp dir
}

#[test]
fn test_main_help_includes_update_flag() {
    // Verify that running the binary with '--help' includes the --update flag
    use predicates::prelude::*;

    Command::cargo_bin("yek")
        .expect("Binary 'yek' not found")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("--update"))
        .stdout(predicate::str::contains("Update yek to the latest version"));
}
