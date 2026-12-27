# Changelog

## 0.1.1

- Fix shadowed-rule detection for universal catch-alls, equivalent patterns,
  and provable literal directory coverage, while avoiding partial-overlap warnings.
- Add `ShadowedRule`, `CodeOwners::shadowed_details()`, and
  `Pattern::provably_covers()` for detailed lint diagnostics.
- Replace recursive double-star matching with bounded iterative matching;
  fix wildcard matching against literal asterisks in paths.
- Add an optional dependency-free CLI: `check` and `owners`, with strict
  CI exit codes, CODEOWNERS discovery and file-size checks.
- Expand pattern, shadowing, and CLI regression tests; test both default and
  all-feature builds, and retain the embedded no_std build.
- Document command-line usage and a GitHub Actions validation example.

## 0.1.0

Initial release.

- `CodeOwners::parse` — never fails, collects per-line errors
- `of()` distinguishes owned / explicitly-unowned / unmatched
- Correct CODEOWNERS pattern semantics, not gitignore semantics
- `shadowed()` lint for rules that can never take effect
- Every example from GitHub's docs pinned as a test
- `no_std`, zero dependencies
