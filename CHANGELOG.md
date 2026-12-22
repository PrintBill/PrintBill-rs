# Changelog

All notable changes are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). PrintBill uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.4.0] - 2026-12-22

### Changed

- **Complete interface redesign.** New dark ink sidebar with the PrintBill logo,
  warm paper background, shared typography and components, and one consistent
  visual language across every page and dialog.
- **Dashboard rebuilt as one coherent overview.** Four balanced figures on a
  single surface, a compact cost chart with integrated quick-action tiles,
  larger recent-print cards and clearer typographic hierarchy.
- **Print history and print editing.** Filter bar, responsive rows, contextual
  action strip instead of the three-dot menu, larger previews, and a scrollable
  edit dialog whose live totals stay visible.
- **Import flow clarified.** The action is named "Import sliced 3MF" / "Gesliced
  3MF importeren" and explains that only sliced `.3mf` and `.gcode.3mf` files
  from Bambu Studio or OrcaSlicer are supported.
- **Projects, filaments, statements and settings** now use the same cards,
  tables, status labels, spacing and responsive layouts.
- **Settings and Update Center.** Category navigation, cleaner folder rows,
  compact sidebar footer on small windows, and a redesigned Update Center.
- **Update popup release notes.** Short bullets are read from the GitHub release
  body in Dutch and English; no notes are invented when they are missing.
- **Statement wizard** fits smaller windows with a scrollable form and a fixed
  summary bar.

### Fixed

- **Statement PDF pagination.** At most two print cards per page, unchanged card
  sizes. Personal statements fit 1 or 2 prints with the total overview on page
  1; 3 and 5 prints put the last print with the total; 4 and 6 prints give the
  total overview its own final page. When full Business details leave too
  little space for two prints and the total block, the two prints stay together
  on page 1 and the total overview moves to page 2 without overlap.
- Folder rows no longer widen settings cards or clip buttons in English.
- Sidebar footer no longer overlaps navigation on shorter windows.

## [1.3.1] - 2026-12-21

### Changed

- **Settings split into categories.** The settings page now has tabs for
  General, Printer, Filament, PDF / Statements and About PrintBill. All
  existing settings are still available and both interface languages are
  supported.
- **Update Center redesigned** inside Settings → About PrintBill. The current
  version, green up-to-date state, orange update-available state, checking
  spinner, error state, release information, progress bar and download/install
  actions now fit in one clear card.

### Fixed

- **Settings buttons no longer silently stop responding.** The modal backdrop
  now blocks clicks to the page behind it, so Reset database and Check for
  updates cannot open a hidden second dialog behind an open dialog. A manual
  update check during the startup check now shows its status and opens the
  result dialog.
- Added an update-check watchdog and recovery when a worker stops without a
  result, so the update button cannot stay disabled.
- Added `Logs/app.log` entries for reset, update check, download and install
  actions and errors.

## [1.3.0] - 2026-12-21

### Added

- **Automatic updater via GitHub Releases.** PrintBill checks the latest
  published release on a background thread when it starts. The check has a
  timeout and never blocks the window. When a newer semantic version is
  available, a dialog shows the current and new version with **Update now**,
  **Later** and **View release**.
- **Manual update check** in **Settings → About PrintBill → Check for updates**
  (Dutch: **Instellingen → Over PrintBill → Controleren op updates**). It shows
  a clear up-to-date, available, error or retry message.
- **Verified installer download.** The installer is downloaded over HTTPS to
  `%TEMP%\PrintBill\Updates\<version>` with a progress bar and cancel button.
  Size, `MZ` header and the SHA-256 digest from the GitHub release API are
  checked before installation starts. Release assets outside the PrintBill
  repository or without a digest are rejected.
- **Safe installation.** PrintBill flushes the database write-ahead log, starts
  the downloaded installer and closes. The existing installer keeps user data
  in `%LOCALAPPDATA%\PrintBill`.
- **Single version source.** The app version now comes from `Cargo.toml`; the
  sidebar no longer shows the stale `1.1.0`.

### Documentation

- README, SECURITY and the new PRIVACY.md now describe the GitHub update
  requests and remove the claim that PrintBill makes no network connections.
- Removed the incorrect claim that the executable and installer are code signed
  by SignPath; the current builds are not digitally signed.
- Added the new TLS dependencies to THIRD_PARTY_NOTICES.md and documented the
  release tag and asset naming that the updater expects.

## [1.2.2] - 2026-12-20

### Changed

- **Fixed print pagination.** Print cards keep their fixed size and each page
  holds at most two prints. The total overview gets its own page when it no
  longer fits under the last print:
  2 prints = 2 + total page; 3 prints = 2 + 1 with total;
  4 prints = 2 + 2 + total page; 5 prints = 2 + 2 + 1 with total;
  6 prints = 2 + 2 + 2 + total page, and so on.
- The total overview on its own page starts at the top of the page.

## [1.2.1] - 2026-12-20

### Fixed

- **New filament colour triggers the price popup again.** Filament matching
  now checks the colour. A different or unset colour no longer reuses a
  profile of another colour, so a new profile is created and the "Set filament
  price" popup appears.
- **Statement wizard keeps the filament details.** Candidate prints now load
  their filament rows, so the PDF shows the filament name, colour, weight,
  price per kilogram and cost instead of the fallback "Filament —" row.
- A filament without type, name or filament ID still gets a profile and a
  price popup.

## [1.2.0] - 2026-12-19

### Changed

- **Larger PDF print cards.** Each print is now a 44 mm card with a 38 mm
  preview image, a 13.5 pt print name, larger print details and larger cost
  lines. Print cards are no longer compressed to fit the page.
- **Filament colour swatches are always shown.** Set colours use their real
  colour. A missing or invalid colour gets a neutral grey swatch, so every
  filament row keeps a visible colour square.
- **TE VERGOEDEN block returns** on normal statements in Dutch ("TE
  VERGOEDEN") and English ("AMOUNT DUE"), below the total overview, with the
  document number and description. Professional statements keep their own
  payment details and do not show this block.
- Balanced page breaks keep the final print with the total overview.

### Fixed

- Print previews in the PDF are embedded as plain RGB images. RGBA thumbnails
  no longer produce an invalid soft mask, so previews now show in every PDF
  viewer and print correctly.

## [1.1.1] - 2026-12-19

### Changed

- **Redesigned PDF statement layout.** The PrintBill header and branding stay
  the same. Each print is now a card with its preview, name, quantity,
  printer, print time, weight, filament cost and print total. Below the card
  is a filament table with brand, material, colour swatch, weight, price per
  kilogram and cost.
- The total overview now closes the statement at the bottom of the last page:
  number of prints, total weight, total print time, printer model, material
  costs, optional electricity, machine and other costs, and the grand total.
  Print blocks and the total overview flow to the next page when they do not
  fit, so details stay readable on A4.
- The preview at the top of the statement no longer repeats the total; the
  document number and date stay in the header.

[1.1.1]: https://github.com/PrintBill/PrintBill-rs/releases/tag/v1.1.1

## [1.1.0] - 2026-12-15

### Added

- **Extended customer details** in professional mode: private individual or
  company, separate first and last name fields, company name, address, postal
  code, city and country. The settings page, the statement wizard and the
  edit dialog use the same fields.
- On a company statement the company name is the primary line and the contact
  person is shown below it as "T.a.v.". For a private customer the name is
  the primary line.

### Changed

- **Statement layout:** the FROM block and the BILLED TO block now have equal
  columns, one on the left and one on the right, with the same heading, name
  and address typography.
- Database schema 8 adds the customer columns to `invoices`. Older statements
  with only name, school and class keep their layout and are converted when
  they are edited.
- New PrintBill logo in the app, sidebar, window icon, executable icon,
  installer and all PDF statements. The Windows icon is cropped to remove
  excess padding, so the mark fills 82% of the icon at every size instead of
  about 41%. `scripts/make_logo.py` regenerates the assets with transparent
  rounded corners and native frames for 16, 20, 24, 32, 40, 48, 64, 128 and
  256 px.

### Fixed

- Settings: the left and right cards no longer overlap; every control stays
  inside its card.
- Form fields in settings, the statement wizard and the edit dialogs use the
  same aligned rows for labels, inputs and spacing.
- The window layout is responsive: cards and buttons stack, wrap or scroll when
  the window is made smaller, so no control is cut off.
- Statement wizard: the Project dropdown is visible and the whole dialog
  scrolls inside the window, so every field and button stays reachable.
- Statements: the detail card sits next to the list again, and wide tables
  scroll horizontally on small windows.
- New **Reset database** button in Settings. After confirmation it removes all
  PrintBill data (prints, projects, filaments, statements, counters, import
  log and settings) and restores the default settings.

[1.1.0]: https://github.com/PrintBill/PrintBill-rs/releases/tag/v1

## [1.0.1] - 2026-12-15

### Changed

- **Professional PDF layout** now uses a clearer invoice structure. Company
  identification details (name, address, phone, email, website and
  VAT/company number) stay in the FROM block. The contact details and
  VAT/company number each get their own line with readable spacing.
- **Payment details** moved to their own section below the total. It shows the
  14-day payment term, due date, invoice reference, IBAN and BIC. The bank
  details are no longer repeated in the footer.
- Professional statements with notes or footer text keep the totals, payment
  details and notes clear of the page footer. When needed, the last print
  continues on the next page.
- Personal mode and cost calculations are unchanged.

[1.0.1]: https://github.com/PrintBill/PrintBill-rs/releases/tag/v1.0.1

## [1.0.0] - 2026-12-14

First public release of the Rust edition.

### Added

- Native Windows app built with Rust and egui, in a light and a dark theme.
- **Professional and personal mode.** Professional mode adds company name,
  address, VAT/company number, IBAN, BIC and a footer to the PDF, plus the
  billed-to block. Personal mode uses the same layout without the business
  details, without "Billed to" and without the default thank-you note.
- **Print preview on every statement line.** The PDF and the statement screen
  show a small image of each print.
- **Dark mode** in Settings → Appearance.
- **Five accent colours** taken from the PrintBill logo, with the logo blue as
  the default.
- **Filament price popup after import.** A new or price-less filament opens a
  dialog at once, so the price can be set without a separate step.
- **Clickable statement cards.** The whole card opens the statement.
- Automatic import of sliced Bambu Studio `.gcode.3mf` files from the Incoming
  folder, with a folder watcher.
- Reads print name, printer, filaments, colour, weight, print time, plate count
  and the print image.
- Cost calculation for filament, power, machine fee and extra costs, with a
  quantity per print.
- Projects, print history with search and filters, and a filament manager.
- Statements with unique document numbers and a two-step confirmation.
- Automatic and manual database backups, restore and an integrity check.
- English and Dutch interface. The PDF follows the interface language,
  including the file name.
- Windows installer and uninstaller. The uninstaller asks whether to keep or
  delete the user data.

### Changed

- The same 3MF file can be imported again as a new print. This fixes printing
  the same model again weeks later.
- Database schema 7 rebuilds `prints` without the unique file-hash constraint.
- A migration marker stops a deleted database from being filled again from
  `C:\PrintBill`.
- Smaller status labels and buttons, and fewer full reloads after a change.

[1.0.0]: https://github.com/PrintBill/PrintBill-rs/releases/tag/v1.0.0
