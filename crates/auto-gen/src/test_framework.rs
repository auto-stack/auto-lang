/// Test framework for auto-gen markdown-based tests
///
/// Test format:
/// ## Test Name
///
/// [data section - Auto code]
///
/// ---
///
/// [template section - Auto template]
///
/// ---
///
/// [expected output]
use std::path::PathBuf;

/// Represents a single test case parsed from markdown
pub struct GenTestCase {
    pub name: String,
    pub data: String,
    pub template: String,
    pub expected: String,
}

/// Parse a markdown test file into test cases
pub fn parse_gen_test_file(content: &str) -> Result<Vec<GenTestCase>, String> {
    let mut cases = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        // Look for test header (## Test Name)
        let line = lines[i].trim();

        if line.starts_with("## ") {
            let name = line[3..].trim().to_string();
            i += 1;

            // Skip empty lines after header
            while i < lines.len() && lines[i].trim().is_empty() {
                i += 1;
            }

            // Collect data section (until ---)
            let mut data = String::new();
            while i < lines.len() && !lines[i].trim().starts_with("---") {
                data.push_str(lines[i]);
                data.push('\n');
                i += 1;
            }

            // Skip --- separator
            if i < lines.len() && lines[i].trim().starts_with("---") {
                i += 1;
            }

            // Skip empty lines after separator
            while i < lines.len() && lines[i].trim().is_empty() {
                i += 1;
            }

            // Collect template section (until ---)
            let mut template = String::new();
            while i < lines.len() && !lines[i].trim().starts_with("---") {
                template.push_str(lines[i]);
                template.push('\n');
                i += 1;
            }

            // Skip --- separator
            if i < lines.len() && lines[i].trim().starts_with("---") {
                i += 1;
            }

            // Skip empty lines after separator
            while i < lines.len() && lines[i].trim().is_empty() {
                i += 1;
            }

            // Collect expected output (until next ## or ---)
            let mut expected = String::new();
            while i < lines.len()
                && !lines[i].trim().starts_with("## ")
                && !lines[i].trim().starts_with("---")
            {
                expected.push_str(lines[i]);
                expected.push('\n');
                i += 1;
            }

            cases.push(GenTestCase {
                name,
                data,
                template,
                expected,
            });
        } else {
            i += 1;
        }
    }

    Ok(cases)
}

/// Run a single generation test case
pub fn run_gen_test(test: &GenTestCase) -> Result<(), String> {
    let bindings = match auto_lang_core::atom::AtomReader::new().parse(&test.data) {
        Ok(atom) => crate::ace_template::atom_to_bindings(&atom).map_err(|e| e.to_string())?,
        Err(_) => Vec::new(),
    };
    let output = crate::ace_template::render_ace_template(&test.name, &test.template, '$', &bindings)
        .map_err(|e| format!("Failed to render template: {e}"))?;

    // Compare with expected (normalize whitespace)
    let normalized_output = normalize_output(&output);
    let normalized_expected = normalize_output(&test.expected);

    if normalized_output != normalized_expected {
        return Err(format!(
            "Output mismatch for test '{}'\n\nExpected:\n{}\n\nGot:\n{}\n",
            test.name, normalized_expected, normalized_output
        ));
    }

    Ok(())
}

/// Normalize output for comparison (trim whitespace aggressively)
fn normalize_output(s: &str) -> String {
    s.trim()
        .lines()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Run all tests from a markdown file
pub fn run_gen_tests_from_file(path: &PathBuf) -> Result<(), String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read test file: {}", e))?;

    let cases = parse_gen_test_file(&content)?;

    if cases.is_empty() {
        return Err("No test cases found in file".to_string());
    }

    println!("Running {} tests from {}", cases.len(), path.display());

    let mut passed = 0;
    let mut failed = Vec::new();

    for test in &cases {
        match run_gen_test(test) {
            Ok(()) => {
                println!("  ✓ {}", test.name);
                passed += 1;
            }
            Err(e) => {
                println!("  ✗ {}: {}", test.name, e);
                failed.push((test.name.clone(), e));
            }
        }
    }

    println!("\nResults: {}/{} passed", passed, cases.len());

    if !failed.is_empty() {
        let mut msg = format!("{} tests failed:\n", failed.len());
        for (name, error) in &failed {
            msg.push_str(&format!("  - {}: {}\n", name, error));
        }
        Err(msg)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_case() {
        let content = r#"
## Test 1

let x = 42

---

$x

---

42
"#;
        let cases = parse_gen_test_file(content).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].name, "Test 1");
        assert_eq!(cases[0].data.trim(), "let x = 42");
        assert_eq!(cases[0].template.trim(), "$x");
        assert_eq!(cases[0].expected.trim(), "42");
    }

    #[test]
    fn test_parse_multiple_cases() {
        let content = r#"
## Test 1

let x = 1

---

$x

---

1

## Test 2

let y = 2

---

$y

---

2
"#;
        let cases = parse_gen_test_file(content).unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].name, "Test 1");
        assert_eq!(cases[1].name, "Test 2");
    }
}
