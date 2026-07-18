# Contributing to MarkPlus (Community Edition)

Thank you for contributing to the `markplus` CLI and facade library! To ensure a smooth review process and maintain code quality, please follow these guidelines before submitting a pull request.

## Developer Checklist

Before committing your changes, please run the following commands in the workspace root to ensure everything is formatted, linted, tested, and compiles correctly.

### 1. Format Code
Ensure your code complies with the standard Rust formatting style.
```bash
cargo fmt
```

### 2. Linting (Clippy)
Run Clippy to catch common mistakes and improve your Rust code.
```bash
cargo clippy -- -D warnings
```

### 3. Run Tests
Run the standard test suite to ensure no regressions were introduced.
```bash
cargo test
```

### 4. Build the CLI
Ensure that the `mpc` binary builds successfully.
```bash
cargo build --release
```

## Submitting a Pull Request
1. Ensure all the steps above complete without errors.
2. If you added new features, please add corresponding tests.
3. Update `CHANGELOG.md` if your change is notable.
4. Create a descriptive Pull Request.
