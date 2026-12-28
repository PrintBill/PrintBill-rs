<p align="center">
  <a href="https://github.com/PrintBill/PrintBill-rs/releases/latest">
    <img src="docs/banner.webp" alt="PrintBill — The easy way to handle your 3D print costs" width="100%">
  </a>
</p>

<h1 align="center">PrintBill</h1>

<p align="center">
  <strong>Local-first 3D print accounting for Windows.</strong><br>
  Import Bambu Studio prints, calculate real costs and create clear PDF cost statements in seconds.
</p>

<p align="center">
  <a href="https://github.com/PrintBill/PrintBill-rs/releases/latest"><img src="https://img.shields.io/github/v/release/PrintBill/PrintBill-rs?style=for-the-badge&label=release&color=0B84F3" alt="Latest release"></a>
  <a href="https://github.com/PrintBill/PrintBill-rs/actions/workflows/ci.yml"><img src="https://github.com/PrintBill/PrintBill-rs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4?style=for-the-badge" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/built%20with-Rust-000000?style=for-the-badge&logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/languages-5-0B84F3?style=for-the-badge" alt="Five interface languages">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-f5c542?style=for-the-badge" alt="MIT license"></a>
</p>

---

PrintBill is a local Windows app for 3D print accounting. It reads sliced Bambu
Studio files, works out what each print costs in filament, time and power, and
writes a clean PDF cost statement. Hand that statement to your school, club,
employer or customer and get the money back — without a spreadsheet.

Everything stays on your computer. No cloud and no account.

## At a glance

| | |
|---|---|
| **Platform** | Windows 10 and 11 (x64) |
| **Built with** | Rust, eframe/egui, SQLite and printpdf |
| **Languages** | Nederlands, English, Français, Deutsch, Español |
| **Data** | Local SQLite database in `%LOCALAPPDATA%\PrintBill` |
| **License** | MIT |

## Why PrintBill?

- **No more spreadsheet archaeology.** Import a sliced file and the weight,
  print time, material and preview are already filled in.
- **A statement people understand.** A clean A4 PDF with a line per print, a
  cost breakdown and a total — ready to send or print.
- **Your data stays yours.** The database, PDFs and images live in your own
  Windows profile. Your prints, settings and statements are never uploaded.

## Features

### Import and calculate

- **Automatic import from Bambu Studio.** Slice as usual; the print appears in
  PrintBill within seconds, also when PrintBill is closed. A small background
  companion starts with Windows and only reads Bambu Studio's temporary files.
  It never changes Bambu Studio. A changed slice of the same plate replaces the
  earlier one; an identical slice waits for your decision. Manage it in
  **Settings → Bambu Studio**.
- Watches the Incoming folder and imports sliced `.gcode.3mf` files
  automatically.
- Reads the print name, printer, filaments, colour, weight, print time, plate
  count and preview image.
- Reads Bambu filament profiles, filament IDs and AMS/spool information.
- Calculates filament, electricity, machine and extra costs per print. Quantity
  per print is supported, including on the PDF.
- Importing the same file again with **Import** creates a new print, so you can print the same
  model again weeks later.
- **Professional and personal mode.** Professional adds company details, VAT,
  IBAN/BIC and a billed-to block to the PDF. Personal uses the same layout
  without those business details.

### Statements and payments

- Statement builder with print preview on every line, unique document numbers
  and a two-step confirmation.
- Clean A4 PDF statements with previews and a professional business layout.
- **Payment status per statement:** open, partially paid, paid or cancelled,
  with paid amount and paid date stored separately from the PDF. **Settle**
  completes the statement without changing its payment status.
- **Business workflow:** clients, quotes and orders with units per line (piece,
  gram, kilogram, millilitre, litre, metre, centimetre and hour), quote PDFs,
  conversion to orders and statements, and safe archiving of clients.
- Add a client directly from the quote or order client dropdown, using the same
  client dialog as the client overview.

### Filament, printers and reports

- **Complete filament manager:** roll statuses, purchase history, automatic
  stock deduction, low stock warnings, usage per material and colour, stock
  value and colour swatches with colour names. CSV exports keep the colour code
  as text.
- **Electricity profiles and multiple printers:** power, profiles and machine
  rates per printer, with print history and usage statistics. Existing prints
  keep their cost snapshot when a profile or printer is removed.
- **PrintFarm:** view, add and remove printers directly in PrintFarm. Extensive
  printer settings stay in Settings.
- **Projects and print history** with search and filters.
- **Reports with charts:** costs per month, cost split, comparison with last
  year, cost per project, a print calendar, filament and printer usage, and a
  cost forecast. Exact figures appear on hover. PDF and CSV export included.
- **Finance:** revenue, costs and profit per month, outstanding and overdue
  payments, and results per client. Personal mode shows what you spent, billed
  and received.

### Privacy, language and updates

- **Five interface languages:** Dutch, English, French, German and Spanish,
  including dialogs, validation, error messages and PDFs.
- **Light and dark theme** with five accent colours taken from the PrintBill
  logo.
- Automatic and manual database backups, restore and integrity check.
- **Automatic update check.** On startup PrintBill checks GitHub Releases on a
  background thread. When a newer version exists, a popup offers to download
  and install it. If GitHub is unreachable, PrintBill keeps working normally.
- **Manual update check:** **Settings → About PrintBill → Check for updates**
  (Dutch: **Instellingen → Over PrintBill → Controleren op updates**).
- **Verified downloads.** The Windows installer is downloaded only after you
  click **Update now**. Its size and SHA-256 digest come from the GitHub release
  API and are checked before installation starts.
- Windows installer and uninstaller, with a choice to keep or delete your data.

## Screenshots

| Overview | Finance |
|---|---|
| ![Overview](docs/screenshots/dashboard.png) | ![Finance](docs/screenshots/finance.png) |

| Year report | Filament stock and usage |
|---|---|
| ![Year report](docs/screenshots/reports.png) | ![Filaments](docs/screenshots/filaments.png) |

| Import | Settings |
|---|---|
| ![Import](docs/screenshots/import.png) | ![Settings](docs/screenshots/settings.png) |

| Statement builder | PDF cost statement |
|---|---|
| ![Statement builder](docs/screenshots/statements.png) | ![PDF statement](docs/screenshots/statement-pdf.png) |

## Install

1. Open the [latest release](https://github.com/PrintBill/PrintBill-rs/releases/latest).
2. Download `PrintBill-Setup-1.7.0.exe`.
3. Start the installer. The default program folder is
   `C:\Program Files\PrintBill`.
4. Finish the installation and start PrintBill.

Choose the interface language in **Settings → Appearance**. PrintBill checks
for updates when it starts. To check at any time, open **Settings → About
PrintBill** and click **Check for updates**. An update is only downloaded and
installed after you confirm. Your prints, settings and files are kept when you
update.

The app creates its own data folder in `%LOCALAPPDATA%\PrintBill`. A new
installation starts with an empty database: no sample prints, filaments or
projects are included. Installing or updating never deletes or resets existing
data or settings.

The installer is not code signed. Windows SmartScreen can warn you. Check that
the file comes from this repository, then choose **More info → Run anyway**.

On first start PrintBill copies existing data from the old `C:\PrintBill`
folder once and updates the stored paths. The old folder stays as a backup. If
you delete the new database later, the old data is not copied back.

## Build from source

You need:

- Rust with the MSVC toolchain (<https://rustup.rs>).
- The Windows 10 or 11 SDK.
- Optional: Inno Setup 6 to build the installer.

```bat
cargo build --release
target\release\printbill.exe
```

The executable is `target\release\printbill.exe`. The icon and version
information (1.7.0.0) are added by `build.rs` and come from the Cargo version.

For a separate test folder:

```bat
set PRINTBILL_DATA_DIR=%TEMP%\printbill-test
target\release\printbill.exe
```

Useful commands:

```bat
printbill.exe --companion               :: run only the Bambu Studio companion
printbill.exe --init-db                 :: create folders and the database
printbill.exe --inspect file.gcode.3mf  :: show what the 3MF parser reads
printbill.exe --invoice-test            :: make a PDF for all open prints (development)
```

`PRINTBILL_START_PAGE`, `PRINTBILL_START_TAB`, `PRINTBILL_OPEN_PRINT` and `PRINTBILL_START_WIZARD` are
development helpers to open a page, tab, print or the statement wizard at startup.

## Build the installer

Run the script:

```bat
installer\build_installer.bat
```

It builds the release executable, copies only the program and licence files to
`dist\PrintBillRust`, and compiles `installer\PrintBill.iss` with Inno Setup 6.
The result is `dist\PrintBill-Setup-1.7.0.exe`.

The build fails if a database file or a `Database` folder is found in the
staging folder, so test data cannot end up in a public installer.

The program goes to Program Files, the data stays in `%LOCALAPPDATA%\PrintBill`,
and the uninstaller asks whether to keep or delete your data. Installing or
updating never removes user data. The installer stops the background companion
before an update, and the uninstaller also removes its startup entry.

## Releasing an update

The updater reads only the latest published release from
`https://api.github.com/repos/PrintBill/PrintBill-rs/releases/latest`. To make a
new version available to all users:

1. Raise the version in `Cargo.toml`, `installer/PrintBill.iss` and
   `installer/build_installer.bat`. Use semantic versions such as `1.3.0`,
   `1.3.1` or `2.0.0`.
2. Build the installer. The asset name must be
   `PrintBill-Setup-<version>.exe`.
3. Create a published (not draft, not pre-release) GitHub release. The
   existing workflow uses tag `v1`; semantic tags such as `v1.6.0` also work.
   Upload the installer as an asset.

GitHub adds a `sha256:` digest to the uploaded asset. PrintBill reads that digest
from the release API. The version comes from the tag, or from the release name
or installer asset when the tag is `v1`. A release without a
`PrintBill-Setup-*.exe` asset, a valid version, a matching asset URL or a
SHA-256 digest is rejected with a clear error. No updater code change is needed
for future releases.

## Project structure

- `src/models.rs` — data models, payment status and labels
- `src/db.rs`, `src/db_more.rs` — SQLite schema (v11), migrations, queries and backups
- `src/import.rs`, `src/three_mf.rs` — incoming folder, Bambu Studio 3MF parser and print profiles
- `src/bambu.rs` — finds finished Bambu Studio slices, queues and imports them
- `src/companion.rs` — background companion, startup entry and tray notifications
- `src/calc.rs`, `src/format.rs` — cost calculation, units, colour labels and formatting
- `src/pdf.rs`, `src/reports_pdf.rs` — A4 statements, report PDFs and pagination
- `src/settings.rs`, `src/paths.rs` — settings, data folders and first-start migration
- `src/theme.rs`, `src/pages/` — light/dark palettes, pages and dialogs
- `src/app.rs`, `src/app_more.rs` — application state, actions and import loop
- `src/translations.rs`, `src/error_translations.rs`, `src/i18n.rs` — central translations and language handling
- `src/updater.rs` — GitHub release check, version comparison, verified download and update dialogs
- `assets/`, `docs/` — logo, app icon, fonts, screenshots and promotional banner
- `scripts/make_logo.py` — rebuilds the logo PNGs and the multi-size Windows icon
- `installer/` — Inno Setup script and build script

## Data folders

```text
%LOCALAPPDATA%\PrintBill\
    Incoming\            New 3MF files
    Queue\               Bambu Studio slices waiting to be imported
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

- PrintBill stores your prints, filaments, projects, statements, images and
  settings locally in `%LOCALAPPDATA%\PrintBill`. It does not upload this data.
- For the automatic import PrintBill reads the temporary folder in which Bambu
  Studio keeps its sliced plates. This happens only on your computer and can be
  switched off in **Settings → Bambu Studio**.
- PrintBill connects to GitHub over HTTPS for updates. At startup it requests
  the latest release from `api.github.com`. GitHub receives the technical
  details of that HTTPS request, such as your IP address, the time and the
  `PrintBill/<version>` user agent. PrintBill sends no account, no token and no
  print data. There is no telemetry, tracking or analytics.
- An installer is downloaded from `github.com` only when you click **Update
  now**. PrintBill verifies the installer's size, `MZ` header and SHA-256 digest
  from the GitHub release API before starting it. The file is stored in
  `%TEMP%\PrintBill\Updates\<version>`. If GitHub is unreachable, PrintBill
  works normally without updates.
- You decide whether to download and install an update. You can also check
  manually in **Settings → About PrintBill**.
- The database is a local SQLite file without encryption.
- The PDF is a cost statement, not an official tax invoice.
- The installer and the executable are not code signed. Windows SmartScreen can
  warn you. Check that the file comes from this repository and verify its hash.

Read [PRIVACY.md](PRIVACY.md) for the privacy statement and
[SECURITY.md](SECURITY.md) for the security policy.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). This project follows the
[Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately, as
described in [SECURITY.md](SECURITY.md).

## License

MIT License. See [LICENSE](LICENSE). PrintBill uses third-party libraries with
their own licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Credits

Designed and built by the PrintBill contributors.

- Interface and app: Rust, eframe/egui.
- Updates and HTTPS: GitHub Releases API, ureq with rustls.
- Database: SQLite via rusqlite.
- PDF: printpdf.
- Fonts: DejaVu Sans.
- Logo: PrintBill.

<p align="center"><sub>Version 1.7.0 · MIT licensed · Built for Windows 10 and 11.</sub></p>
