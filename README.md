# PrintBill-rs

<p align="center">
  <img src="assets/logo.png" alt="PrintBill logo" width="160">
</p>

<h3 align="center">Stop guessing what your 3D prints cost.</h3>

<p align="center">
  PrintBill turns Bambu Studio files into clear PDF cost statements — locally, in seconds.
</p>

<p align="center">
  <a href="https://github.com/PrintBill/PrintBill-rs/releases/latest"><img src="https://img.shields.io/github/v/release/PrintBill/PrintBill-rs?label=download&style=for-the-badge" alt="Latest release"></a>
  <a href="https://github.com/PrintBill/PrintBill-rs/actions/workflows/ci.yml"><img src="https://github.com/PrintBill/PrintBill-rs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-yellow.svg" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4.svg" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/built%20with-Rust-000000.svg?logo=rust" alt="Built with Rust">
</p>

<p align="center">
  <img src="docs/screenshots/dashboard.png" alt="PrintBill dashboard with prints, costs and statements" width="900">
</p>

PrintBill is a local Windows app for 3D print accounting. It reads sliced Bambu
Studio files, works out what each print costs in filament, time and power, and
writes a clean PDF cost statement. Hand that statement to your school, club,
employer or customer and get the money back — without a spreadsheet.

Everything stays on your computer. No cloud, no account, no internet connection.

> **This is the Rust edition of PrintBill and the recommended version for new
> users.** It is the active edition, built with Rust and egui. The original
> Python edition is in [PrintBill-py](https://github.com/PrintBill/PrintBill-py)
> and receives bug fixes only.

## Why PrintBill?

- **No more spreadsheet archaeology.** Import a sliced file and the weight,
  print time, material and preview are already filled in.
- **A statement people understand.** A clean A4 PDF with a line per print, a
  cost breakdown and a total — ready to send or print.
- **Your data stays yours.** The database, PDFs and images live in your own
  Windows profile. Nothing is uploaded.

## Screenshots

| Dashboard | Import |
|---|---|
| ![Dashboard](docs/screenshots/dashboard.png) | ![Import](docs/screenshots/import.png) |

| Statement builder | PDF cost statement |
|---|---|
| ![Statement builder](docs/screenshots/statements.png) | ![PDF statement](docs/screenshots/statement-pdf.png) |

## Features

- Automatic import from the Incoming folder with a folder watcher.
- Reads sliced `.gcode.3mf` files, including name, printer, filaments, colour,
  weight, print time, plate count and the print image.
- Reads Bambu filament profiles, filament IDs and AMS/spool information.
- **Professional and personal mode.** Professional adds company details, VAT,
  IBAN/BIC and a billed-to block to the PDF. Personal uses the same layout
  without those business details.
- **Print preview on every statement line**, in the app and in the PDF.
- **Dark mode** and five accent colours taken from the PrintBill logo.
- **Import the same file again.** A second import becomes a new print, so you
  can print the same model again weeks later.
- **Filament price popup after import.** Set a missing price at once.
- Cost calculation per print: filament, power, machine fee and extra costs.
- Projects, print history with search and filters, and a filament manager.
- Quantity per print. Costs, weight and print time are multiplied, also on the
  PDF.
- Statements with unique document numbers and a two-step confirmation.
- Automatic and manual database backups, restore and integrity check.
- English and Dutch interface. The PDF follows the interface language,
  including the file name.
- Windows installer and uninstaller, with a choice to keep or delete your data.

## Install

1. Open the [latest release](https://github.com/PrintBill/PrintBill-rs/releases/latest).
2. Download `PrintBill-Setup-1.1.0.exe`.
3. Start the installer. The default program folder is
   `C:\Program Files\PrintBill`.
4. Finish the installation and start PrintBill.

On the first start, PrintBill asks you to choose **English** or **Nederlands**.
English is selected by default. You can change the language later in
**Settings → Appearance**.

The app creates its own data folder in `%LOCALAPPDATA%\PrintBill`. The installer
starts with a clean, empty database: no sample prints, filaments or projects are
included.

The installer is not code signed. Windows SmartScreen can warn you. Check that
the file comes from this repository, then choose **More info → Run anyway**.

### Data from an older PrintBill

The Rust edition uses `%LOCALAPPDATA%\PrintBill`. On the first start it copies
data from the old `C:\PrintBill` folder and updates the stored paths. The old
folder stays as a backup. If you delete the new database later, the old data is
not copied back.

Both PrintBill editions use the same app name and installer identity. Install
one edition at a time. Installing the other edition replaces the program; your
data stays.

## Build from source

You need:

- Rust with the MSVC toolchain (<https://rustup.rs>).
- The Windows 10 or 11 SDK.
- Optional: Inno Setup 6 to build the installer.

```bat
cargo build --release
target\release\printbill.exe
```

The executable is `target\release\printbill.exe`. The icon and the version
information (1.1.0.0) are added by `build.rs`.

For a separate test folder:

```bat
set PRINTBILL_DATA_DIR=%TEMP%\printbill-test
target\release\printbill.exe
```

Useful commands:

```bat
printbill.exe --init-db                 :: create folders and the database
printbill.exe --inspect file.gcode.3mf  :: show what the 3MF parser reads
printbill.exe --invoice-test            :: make a PDF for all open prints (development)
```

`PRINTBILL_START_PAGE`, `PRINTBILL_OPEN_PRINT` and `PRINTBILL_START_WIZARD` are
development helpers to open a page, print or the statement wizard at startup.

## Build the installer

Run the script:

```bat
installer\build_installer.bat
```

It builds the release executable, copies only the program and licence files to
`dist\PrintBillRust`, and compiles `installer\PrintBill.iss` with Inno Setup 6.
The result is `dist\PrintBill-Setup-1.1.0.exe`.

The build fails if a database file or a `Database` folder is found in the
staging folder, so test data cannot end up in a public installer.

The program goes to Program Files, the data stays in `%LOCALAPPDATA%\PrintBill`,
and the uninstaller asks whether to keep or delete your data.

## Project structure

- `src/models.rs` - database models
- `src/db.rs` - SQLite schema (v8), queries and backups
- `src/paths.rs` - data folder, migration and install markers
- `src/three_mf.rs` - 3MF parser
- `src/import.rs` - incoming folder, profiles and plates
- `src/calc.rs` - costs and combined statement totals
- `src/pdf.rs` - A4 cost statement, previews and the professional layout
- `src/settings.rs` - settings, mode and company details
- `src/theme.rs` - light and dark palettes, cards, buttons and navigation
- `src/pages/` - one file per page and the dialogs
- `src/app.rs` - state, actions, import loop and shell
- `assets/` - logo source, generated logo PNGs, app icon and fonts
- `scripts/make_logo.py` - rebuilds the logo PNGs and the multi-size Windows icon
- `installer/` - Inno Setup script and build script

## Data folders

```text
%LOCALAPPDATA%\PrintBill\
    Incoming\            New 3MF files
    Processed\           Handled source files
    Invoices\            Generated PDF statements
    Archive\Thumbnails\  Stored print images
    Database\printbill.db
    Logs\
    Backups\
```

You can change the import, export and backup folders in Settings. The default
paths are created for the current Windows user; no path contains a developer
name or a fixed user folder.

## Privacy and limits

- All data stays on the computer. PrintBill makes no network connections and
  collects no telemetry.
- The database is a local SQLite file without encryption.
- The PDF is a cost statement, not an official tax invoice.
- The installer and the executable are not code signed.

Read [SECURITY.md](SECURITY.md) for the security policy.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). This project follows the
[Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately, as
described in [SECURITY.md](SECURITY.md).

## Related project

- [PrintBill-py](https://github.com/PrintBill/PrintBill-py) - the original
  Python/PySide6 edition. It is feature-complete and receives bug fixes only.

## License

MIT License. See [LICENSE](LICENSE). PrintBill uses third-party libraries with
their own licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Credits

Designed and built by the PrintBill contributors.

- Interface and app: Rust, eframe/egui.
- Database: SQLite via rusqlite.
- PDF: printpdf.
- Fonts: DejaVu Sans.
- Logo: PrintBill.

Version: **1.1.0**
