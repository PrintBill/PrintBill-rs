# Contributing to PrintBill-rs

Thanks for your help. This page tells you how to report a problem and how to
send a change.

## Report a bug or ask for a feature

1. Search the [open issues](https://github.com/PrintBill/PrintBill-rs/issues)
   first.
2. Open a new issue and use the template.
3. Add the version from the bottom of the sidebar, your Windows version, and
   what you did, what you expected and what happened.
4. For an import problem, add the log lines from
   `%LOCALAPPDATA%\PrintBill\Logs\printbill.log`. Never add a full 3MF file with
   private data, and remove personal paths.

## Send a change

1. Fork the repository and make a branch: `git switch -c fix/my-fix`.
2. Install Rust with the MSVC toolchain and the Windows SDK.
3. Keep the change small and focused. One problem per pull request.
4. Build the app:
   ```bat
   cargo build --release
   ```
5. Write the commit message in the imperative form, for example
   `Fix duplicate detection for renamed files`.
6. Open a pull request and explain why the change is needed.

The project does not have an automated test suite yet. Describe in the pull
request how you tested the change. At minimum, run `cargo check` and start the
app on a test folder with `PRINTBILL_DATA_DIR`.

## Code rules

- Rust 2021 with the MSVC toolchain, and the Windows SDK.
- Keep money in whole cents. Only format to euro text in the interface and the
  PDF.
- Never make up slicer values. A missing value is a warning, not a guess.
- A print keeps the prices of its import. Do not recalculate closed prints.
- Interface text is Dutch in the source and English next to it, for example
  `lang.pick("Instellingen", "Settings")`. Keep both languages complete when
  you add text.
- Update the database in a migration. Do not change the schema in place.
- Keep the PDF in line with the interface. Both languages use the same layout.

## Commit and license

By sending a pull request you agree that your change is published under the MIT
license of this project.

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).
