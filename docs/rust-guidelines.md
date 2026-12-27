# Rust guidelines

The parts of the official documentation that shape this project.

## Errors

- A function that can fail returns `Result`; `panic!` is for programmer mistakes.
  [Book 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
- `unwrap`, `expect` and `panic!` are lint warnings outside tests.
- Error types are meaningful and implement `std::error::Error`.
  [C-GOOD-ERR](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err)
- Public functions that return errors have an `# Errors` section.
  [C-FAILURE](https://rust-lang.github.io/api-guidelines/documentation.html#c-failure)

## Types and validation

- Functions validate their input. [C-VALIDATE](https://rust-lang.github.io/api-guidelines/dependability.html#c-validate)
- Meaning is carried by types such as `PadKey`, `KeyName` and `Step`, not by `bool` or strings.
  [C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html#c-custom-type)
- Fields are private where a rule has to hold; changes go through a validating method such as `Config::set_task`.
  [C-STRUCT-PRIVATE](https://rust-lang.github.io/api-guidelines/future-proofing.html#c-struct-private)
- Public types implement `Debug`. [C-DEBUG](https://rust-lang.github.io/api-guidelines/debuggability.html#c-debug)

## Starting programs

Source: [std::process](https://doc.rust-lang.org/std/process/index.html)

- No shell. The program and each argument are passed to `Command` separately.
- `Command` never gets a `.bat` or `.cmd`: Windows hands those to `cmd.exe`, whose
  arguments cannot always be escaped safely.
- Child processes are waited for, or they stay behind as zombies on macOS and Linux.

## Security

- `unsafe` is forbidden in our crates.
- Only `http` and `https` addresses are opened.
- The window can call only what `capabilities/main.json` grants.
  [Tauri capabilities](https://v2.tauri.app/security/capabilities/)
- No remote content is loaded; the CSP blocks it. [Tauri CSP](https://v2.tauri.app/security/csp/)

## Further reading

- [The Rust Book](https://doc.rust-lang.org/book/)
- [API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html)
- [Clippy lints](https://rust-lang.github.io/rust-clippy/stable/index.html)
- [Cargo Book](https://doc.rust-lang.org/cargo/)
- [QMK: The Key V2](https://github.com/qmk/qmk_firmware/tree/master/keyboards/drop/thekey/v2)
