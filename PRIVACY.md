# PrintBill privacy statement

This statement describes the privacy behaviour of PrintBill for Windows (Rust
edition), version 1.3.0 and later. It explains what the application stores, what
it sends over the network, and what it does not do.

## Your data stays on your computer

PrintBill stores the following data locally in your Windows profile, by default
under `%LOCALAPPDATA%\PrintBill`:

- the SQLite database with prints, filament profiles, projects, statements and
  settings in `Database\printbill.db`;
- generated PDF statements in `Invoices`;
- imported source files and print images in `Incoming`, `Processed` and
  `Archive\Thumbnails`;
- sliced plates from Bambu Studio waiting to be imported in `Queue`;
- local backups in `Backups`;
- local log files in `Logs`.

PrintBill does not upload this data. It has no user account, no sync service and
no cloud storage. The database is not encrypted; anyone who can read your Windows
profile can read the database file.

## Reading slices from Bambu Studio

From version 1.7.0, a background companion reads the temporary folder in which
Bambu Studio keeps its sliced plates (`%TEMP%\bamboo_model`). It copies finished
slices to the `Queue` folder and imports them. It does not change Bambu Studio or
its files and has no network connection of its own. To run while PrintBill is
closed, it registers itself as a startup app for your Windows account. You can
switch off the connection and the startup entry in **Settings → Bambu Studio**.

## Network connection for updates

PrintBill uses only GitHub Releases in the public repository
`https://github.com/PrintBill/PrintBill-rs` to check for updates and to download
an installer. All requests use HTTPS.

### Update check

When PrintBill starts, it sends a background HTTPS `GET` request to:

`https://api.github.com/repos/PrintBill/PrintBill-rs/releases/latest`

The same request is made when you choose **Settings → About PrintBill → Check
for updates** (Dutch: **Instellingen → Over PrintBill → Controleren op
updates**).

The request contains:

- the user agent `PrintBill/<version>`, for example `PrintBill/1.3.0`;
- standard HTTP headers for the GitHub API (`Accept` and
  `X-GitHub-Api-Version`);
- no account name, email address, token, licence key, machine identifier, print
  data or settings.

Like any HTTPS request, GitHub can see your IP address and the time of the
request. PrintBill does not send any local data to GitHub. The response from
GitHub contains public release information: the version number, release page,
asset file names, download URLs and the SHA-256 digest of the assets.

The check runs on a worker thread with a timeout. If GitHub is unreachable, slow
or returns an error, PrintBill keeps working normally and shows no update popup.

### Downloading an update

PrintBill downloads an installer only after you click **Update now** (Dutch:
**Nu updaten**) and confirm the download. The installer is downloaded from the
release asset URL of the latest release, which points to
`https://github.com/PrintBill/PrintBill-rs/releases/download/...`. GitHub may
redirect this request to its download service.

The file is stored temporarily in:

`%TEMP%\PrintBill\Updates\<version>\PrintBill-Setup-<version>.exe`

Before the installer may start, PrintBill checks:

- that the asset is a `PrintBill-Setup-*.exe` file in the PrintBill repository;
- that the download URL uses HTTPS and points to the PrintBill repository;
- that the file size matches the release asset size;
- that the SHA-256 digest matches the `digest` field from the GitHub release API;
- that the file starts with the Windows `MZ` header.

If any check fails, or the download is cancelled or incomplete, the partial file
is deleted and no installer is started.

### Installing an update

When you choose **Install and close** (Dutch: **Installeren en afsluiten**),
PrintBill flushes its local database, starts the downloaded installer and
closes. Windows can ask for administrator rights because the installer writes to
Program Files. The installer keeps your data in `%LOCALAPPDATA%\PrintBill` and
never removes user data. The uninstaller asks whether to keep or delete your
data.

## No telemetry, tracking or analytics

PrintBill has no telemetry, no crash reporting, no analytics, no advertising and
no tracking. It does not embed web content or third-party scripts. The only
network connections are the GitHub update requests described above.

## Your choices

- You decide whether to download and install an update. A check alone downloads
  no installer.
- You can ignore the update popup with **Later** or open the release page with
  **View release**.
- You can check for updates manually at any time in **Settings → About
  PrintBill**.
- If GitHub is blocked on your network, PrintBill still works; update checks
  show an error only when you check manually.

## Questions and changes

This statement matches the source code in `src/updater.rs` and the installer
script `installer/PrintBill.iss`. When the network behaviour changes, this
statement, the README and the security policy must be updated in the same
change. For security reports, see [SECURITY.md](SECURITY.md).
