# Contributing to MarkPlus (Community Edition)

Thank you for contributing to the `markplus` CLI and facade library! To ensure a smooth review process and maintain code quality, please follow these guidelines before submitting a pull request.

## Developer Checklist

Before committing your changes, clone [`markplus-core`](https://github.com/PurnenduK90/markplus-core) and [`markplus-render`](https://github.com/PurnenduK90/markplus-render) next to this repository, on the same branch (`dev` for new work), and run the following commands here to ensure everything is formatted, linted, tested, and compiles correctly.

### 1. Format Code
Ensure your code complies with the standard Rust formatting style.
```bash
cargo fmt
```

### 2. Linting (Clippy)
Run Clippy to catch common mistakes and improve your Rust code.
```bash
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown --no-default-features --lib -- -D warnings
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

GitHub runs all of this on every pull request, with the tests on Linux, Windows and macOS. It also checks that at least 85% of lines are tested (`cargo llvm-cov`) and that the code builds with Rust 1.89.

## Submitting a Pull Request
1. Ensure all the steps above complete without errors.
2. If you added new features, please add corresponding tests.
3. Update `CHANGELOG.md` if your change is notable.
4. Create a descriptive Pull Request.
