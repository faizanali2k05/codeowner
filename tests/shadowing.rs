use codeowner::{CodeOwners, Pattern};

#[test]
fn catch_all_makes_earlier_rules_redundant() {
    for catch_all in ["*", "**"] {
        let owners = CodeOwners::parse(&format!("/src/ @dev\n*.md @docs\n{catch_all} @all"));
        let details = owners.shadowed_details();
        assert_eq!(details.len(), 2);
        assert_eq!(details[0].rule.line, 1);
        assert_eq!(details[1].rule.line, 2);
        assert!(details.iter().all(|detail| detail.shadowed_by.line == 3));
        assert_eq!(owners.shadowed().len(), 2);
    }
}

#[test]
fn earlier_catch_all_is_not_shadowed_by_specific_rules() {
    let owners = CodeOwners::parse("* @all\n/src/ @dev\n/src/private/\n");
    assert!(owners.shadowed().is_empty());
    assert_eq!(owners.of("src/private/key").unwrap().len(), 0);
    assert_eq!(owners.rule_for("src/private/key").unwrap().line, 3);
    assert_eq!(owners.rule_for("src/lib.rs").unwrap().line, 2);
    assert_eq!(owners.rule_for("README.md").unwrap().line, 1);
}

#[test]
fn literal_directory_coverage_and_duplicates() {
    let owners =
        CodeOwners::parse("/src/internal/*.rs @a\n/src/**/tests/ @b\n/src/ @c\n/src/ @d\n");
    let details = owners.shadowed_details();
    assert_eq!(details.len(), 3);
    assert!(details.iter().all(|detail| detail.shadowed_by.line == 4));

    let owners = CodeOwners::parse("logs/ @a\n/logs/ @b\n");
    assert!(owners.shadowed().is_empty());
    let owners = CodeOwners::parse("/logs/ @a\nlogs/ @b\n");
    assert_eq!(owners.shadowed()[0].line, 1);
}

#[test]
fn partial_overlaps_are_not_shadowed() {
    for (earlier, later) in [
        ("*.rs", "/src/"),
        ("/src/**", "/src/"),
        ("/docs/**", "/docs/*"),
        ("/src/*", "/src/internal/"),
        ("logs/", "/logs/"),
        ("*.rs", "test*.rs"),
        ("/src", "/src/"),
    ] {
        let owners = CodeOwners::parse(&format!("{earlier} @a\n{later} @b"));
        assert!(owners.shadowed().is_empty(), "{earlier} vs {later}");
    }
}

#[test]
fn double_star_handles_zero_and_multiple_components() {
    let p = Pattern::new("/src/**/test?.rs").unwrap();
    assert!(p.matches("src/test1.rs"));
    assert!(p.matches("src/a/b/test2.rs"));
    assert!(!p.matches("x/src/test1.rs"));
    assert!(!p.matches("src/a/test12.rs"));
    assert!(!p.matches("src/a/test1.rs/extra"));
    let p = Pattern::new("**/logs").unwrap();
    assert!(p.matches("logs"));
    assert!(p.matches("a/b/logs/old.txt"));
}

#[test]
fn many_double_stars_do_not_cause_recursive_backtracking() {
    let pattern = format!("/{}missing", "**/".repeat(64));
    let path = format!("{}present", "dir/".repeat(128));
    assert!(!Pattern::new(&pattern).unwrap().matches(&path));
    let pattern = format!("/{}present", "**/".repeat(64));
    assert!(Pattern::new(&pattern).unwrap().matches(&path));
}

#[test]
fn wildcard_and_unicode_cases() {
    let p = Pattern::new("*.rs").unwrap();
    assert!(p.matches("src/*name.rs"));
    assert!(p.matches("ذریعہ.rs"));
    assert!(!p.matches("src/main.RS"));
    assert!(!p.matches("src/main.rs/extra"));
    assert!(Pattern::new("?.rs").unwrap().matches("ا.rs"));
    assert!(!Pattern::new("docs/*")
        .unwrap()
        .matches("docs/nested/file.md"));
}

#[test]
fn every_reported_coverage_contains_sample_matches() {
    let patterns = [
        "*",
        "**",
        "a",
        "/a",
        "a/",
        "/a/",
        "a/*",
        "a/**",
        "/a/**/",
        "/a/**/b",
        "/a/**/b/",
        "**/a",
        "**/a/",
        "a/b",
        "a/b/",
        "/a/*/b",
        "/b/**/a",
        "b/",
        "?",
        "*.rs",
        "a/*.rs",
        "a/**/b/**",
    ];
    let components = ["a", "b", "file.rs"];
    let mut paths = Vec::new();
    for a in components {
        paths.push(a.to_string());
        for b in components {
            paths.push(format!("{a}/{b}"));
            for c in components {
                paths.push(format!("{a}/{b}/{c}"));
            }
        }
    }

    for broad in patterns {
        let broad = Pattern::new(broad).unwrap();
        for narrow in patterns {
            let narrow = Pattern::new(narrow).unwrap();
            if broad.provably_covers(&narrow) {
                for path in &paths {
                    assert!(
                        !narrow.matches(path) || broad.matches(path),
                        "{} does not cover {} at {path}",
                        broad.as_str(),
                        narrow.as_str()
                    );
                }
            }
        }
    }
}
