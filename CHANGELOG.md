# Changelog

All notable changes are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). PrintBill uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.7.0] - 2026-12-28

### Added

- **Automatic import from Bambu Studio.** Slice a plate and the print appears in
  PrintBill by itself, with name, printer, filaments, weight, print time and
  preview. No export needed.
- **Works while PrintBill is closed.** A small background companion starts with
  Windows and stores every finished slice. Slices are saved to a queue first, so
  a crash or restart does not lose them.
- **Settings → Bambu Studio:** switch the connection, automatic import, start
  with Windows and notifications on or off, see the status and import history,
  test or repair the connection and retry failed slices.
- **Repeat detection.** Slicing a plate again with other settings replaces the
  earlier, unsettled slice. An identical slice asks for your decision instead of
  counting it twice. A sliced file that was already received from
  Bambu Studio is not added again by the Incoming folder.
- **Charts in the reports,** with exact figures on hover: costs per month, cost
  split, running total against last year, cost per project and a print calendar.
- **Finance overview in both modes.** Revenue, costs and profit per month in
  professional mode; spent, billed and received in personal mode. Both show
  payments and totals per client.
- Key figures and charts on the overview, filament and PrintFarm pages, and a
  payment summary above the statements.

### Changed

- **New interface** for every page and dialog, in light and dark, with one
  consistent style for lists, tables, forms and status labels.
- **Settings** use tabs like the other pages. A save bar appears only when
  something was changed.
- The forecast uses the most recent months, whatever year is open, and estimates
  how long the filament stock lasts.
- Database schema 11 stores the Bambu Studio import history. Existing data is
  upgraded automatically.
- Clearer French, German and Spanish terms for statements, quotes and prints.

### Fixed

- Error messages no longer appear in Dutch when the interface is English.
- Fields in several dialogs no longer collapse to an unreadable width.
- An order made from a quote now starts with the status "New".
- "Other" costs in reports and exports now include machine costs, and
  electricity only counts in the split when it is part of the print total.

## [1.6.2] - 2026-12-23

### Fixed

- **Filament brand on import:** missing filament vendor information no longer
  falls back to "Bambu Lab" just because a tray or filament ID is present. The
  parsed vendor or profile name is used; when neither confirms a brand, the
  brand stays empty instead of being invented.

## [1.6.1] - 2026-12-23

### Fixed

- **Statements page layout:** the card list and statement detail now use
  bounded column widths that account for frame margins, borders and spacing.
  Cards align, compact lines wrap cleanly, the search placeholder is fully
  visible and the page no longer scrolls horizontally at narrower widths.
- **Installer data safety:** installing or updating PrintBill no longer deletes
  `%LOCALAPPDATA%\PrintBill` when the installation marker is missing. The
  installer only ensures the data folder exists and never removes user data.
- **Database safety on startup:** when the data folder contains user files but
  the database is missing, PrintBill refuses to start with a clear message
  instead of silently creating an empty database. The first-run wizard only
  appears when the database has no settings at all.
- **Update notes:** the updater no longer limits release notes to four short
  bullets or 118 characters. The update popup shows the complete release text in
  a vertical scroll area with the action buttons fixed below it.

## [1.6.0] - 2026-12-23

### Added

- **Delete electricity and printer profiles:** clear delete buttons with a
  confirmation dialog. A profile linked to printers can be archived safely; a
  printer can be removed without losing the cost snapshot of existing prints.
- **Payment status per statement:** open, partially paid, paid or cancelled,
  shown as calm status badges in the statements list. The payment dialog stores
  the paid amount and paid date separately from the PDF.
- **Units per quote and order line:** piece, gram, kilogram, millilitre, litre,
  metre, centimetre and hour, shown in the editor, detail view and quote PDF.
  Existing lines default to piece.
- **Add a client from the quote and order dropdown:** opens the existing client
  dialog, keeps the current lines and selects the new client immediately.
- **Safe client removal:** clients without documents can be deleted; clients
  linked to quotes, orders or statements can be archived and stay visible on
  existing documents.
- **Visual filament colours:** colour swatches with colour names in the filament
  manager, reports, PDFs, print details and cost overview. CSV export keeps the
  colour code as text.

### Changed

- The statement wizard button is now **Rond af** / **Settle** and no longer
  marks the statement as paid. Payment status is managed on the Statements page.
- PrintFarm has simple printer management of its own: view, add and delete
  printers without leaving the page. Extensive settings stay in Settings.
- Quote and order line editors use consistent field height, spacing and input
  frames.
- The wizard summary no longer squeezes the VAT label vertically, and shows
  errors from the final step in the dialog.
- Database schema v10 adds columns only; existing statements, quotes and orders
  keep their data and open statements keep their open status.

### Fixed

- Buttons no longer stop responding when an invisible modal or toast layer is
  left behind. Toasts are painted on a non-interactive layer and cannot block
  clicks elsewhere on screen.
- The Dutch interface no longer shows the English toast `Payment status saved`
  or other fallback texts; all new and changed texts use the central
  translation table with Dutch, English, French, German and Spanish entries.
- The statement wizard layout and the dark theme details on changed pages were
  corrected.
- The print farm history header no longer repeats the printer name when it is
  the same as the brand and model.

## [1.5.0] - 2026-12-22

### Added

- **Multiple currencies:** EUR, USD, GBP, CHF and CAD. All amounts stay stored
  in cents; changing the currency changes formatting only and never invents an
  exchange rate.
- **Five interface languages:** Dutch, English, French, German and Spanish via
  one central translation table, including dialogs, validation and error
  messages. PDF statements have their own language setting.
- **Complete Filament Manager:** filament roll statuses, purchase history with
  average purchase price, automatic stock deduction through an idempotent
  ledger, manual stock corrections, low stock warnings, usage per material and
  colour, stock value and recent purchases.
- **Electricity profiles and multiple printers:** profiles with a rate per kWh,
  printers with their own power, profile and machine rate, print history and
  usage statistics per printer. Existing prints keep their cost snapshot.
- **Year overview, usage reports and cost forecast:** yearly totals, monthly
  evolution, comparison with last year, usage per material, colour and printer,
  forecast based on completed months with an explicit uncertainty note, plus
  PDF and CSV export.
- **Custom cost items (Personal):** glue, tape, packaging and other costs that
  can be linked to a print or project and are included in totals and reports.
- **PrintBill Business:** client archive with history, quotes with PDF export
  and conversion to orders, orders with status and deadlines, conversion to a
  statement, payment status (open, partial, paid), due dates and overdue
  detection, profit per order/client/period, flexible VAT settings with excl./
  incl. amounts, financial reports and a print farm overview.
- **Redesigned dark theme:** dark-specific palette, readable text, borders,
  inputs, dropdowns, dialogs, tables, charts and active navigation while the
  light theme stays unchanged.

### Changed

- Saving new rates no longer recalculates open prints automatically; existing
  prints keep their calculated costs. Manual recalculation stays available
  under Settings > Maintenance.
- Database schema v9 adds tables and columns only, so existing data is kept.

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
