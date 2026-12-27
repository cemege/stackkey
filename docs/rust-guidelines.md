# Rust guidelines

These are the rules from the official documentation that this project obeys.

## Errors

- A function that can fail returns `Result`. Use `panic!` only for an error in the code.
  [Book 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
- `unwrap`, `expect` and `panic!` cause a lint warning, but not in tests.
- An error type tells what went wrong. It implements `std::error::Error`.
  [C-GOOD-ERR](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err)
- The documentation of a public function that returns errors has an `# Errors` section.
  [C-FAILURE](https://rust-lang.github.io/api-guidelines/documentation.html#c-failure)

## Types and validation

- A function validates its input. [C-VALIDATE](https://rust-lang.github.io/api-guidelines/dependability.html#c-validate)
- Use types with a meaning, such as `PadKey`, `KeyName` and `Step`. Do not use `bool` or strings.
  [C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html#c-custom-type)
- Make a field private if it must obey a rule. Change it through a method that validates, such as `Config::set_task`.
  [C-STRUCT-PRIVATE](https://rust-lang.github.io/api-guidelines/future-proofing.html#c-struct-private)
- A public type implements `Debug`. [C-DEBUG](https://rust-lang.github.io/api-guidelines/debuggability.html#c-debug)

## Starting programs

Source: [std::process](https://doc.rust-lang.org/std/process/index.html)

- Do not use a shell. Give the program and each argument to `Command` separately.
- Do not give a `.bat` or `.cmd` file to `Command`. Windows runs these files with `cmd.exe`,
  and it is not always possible to escape their arguments safely.
- Wait for each child process. If you do not, it stays as a zombie on macOS and Linux.

## Scripts

A script is the one step that can do all that the user can do. These rules apply to it:

- Start the interpreter with an absolute path that StackKey finds. Do not start it by its name.
- Put the source in a private temporary file. Do not make it a part of a command line.
- Run a script only after a key press, or when the user clicks "Test". Do not run it when a
  task is saved or changed.
- Give each script a time limit. At the limit, end all processes that the script started.
- Do not give a script more rights than the app has.
- Keep the output in the memory only. Do not write it to a log or a file.

## Firmware

These rules apply to `stackkey-flash` and `flasher.rs`:

- Write only the files in `firmware/prebuilt`. The window selects a model and a layout. It
  cannot send a file.
- The bootloader does not tell the name of the keyboard. Write only if the app saw The Key
  disconnect, or if the user confirmed the keyboard.
- Before a full erase, the bootloader refuses to read the memory. Thus a backup of the old
  firmware is not possible.
- Read the memory after each write and compare it.
- Use administrator rights only to select the driver, in a separate process without input.

## Security

- Do not use `unsafe` in our crates. The one exception is `stackkey-driver`, because Windows
  gives the functions for drivers only as a C interface. Write a `SAFETY` comment for each use.
- Open only `http` and `https` addresses.
- The window can call only the commands that `capabilities/main.json` permits.
  [Tauri capabilities](https://v2.tauri.app/security/capabilities/)
- Do not load remote content. The CSP blocks it. [Tauri CSP](https://v2.tauri.app/security/csp/)

## Further reading

- [The Rust Book](https://doc.rust-lang.org/book/)
- [API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html)
- [Clippy lints](https://rust-lang.github.io/rust-clippy/stable/index.html)
- [Cargo Book](https://doc.rust-lang.org/cargo/)
- [QMK: The Key V2](https://github.com/qmk/qmk_firmware/tree/master/keyboards/drop/thekey/v2)
