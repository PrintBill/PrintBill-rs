# Security policy

## Supported versions

| Version | Supported |
|---|---|
| 1.3.x | Yes |
| Older versions | No |

## Report a problem

Do not open a public issue for a security problem.

Send a private report through GitHub: open the **Security** tab of this
repository and choose **Report a vulnerability**.

Add:

- the PrintBill version from the bottom of the sidebar;
- your Windows version;
- what an attacker can do, and how;
- the steps to repeat the problem;
- the log lines or files that matter, with private data removed.

You get an answer as soon as possible, normally within 14 days. When the
problem is fixed, you are named in the release notes unless you ask not to be.

## What PrintBill does with your data

- All data stays on your computer in `%LOCALAPPDATA%\PrintBill`. PrintBill does
  not upload prints, settings, statements or other user data.
- PrintBill makes HTTPS requests to GitHub Releases to check for updates at
  startup and when you click **Check for updates**. It downloads an installer
  only after you confirm. GitHub sees normal request details such as your IP
  address, time and the `PrintBill/<version>` user agent. There is no account,
  no telemetry and no tracking. See [PRIVACY.md](PRIVACY.md).
- Downloads are limited to a `PrintBill-Setup-*.exe` asset in this repository.
  The size, PE header and SHA-256 digest from the GitHub release API are checked
  before the installer may start.
- The database is a local SQLite file without encryption. Anyone who can read
  your disk can read it.
- Print images from the 3MF file are copied to
  `%LOCALAPPDATA%\PrintBill\Archive\Thumbnails`.
- The log file is in `%LOCALAPPDATA%\PrintBill\Logs`.

## Known limits

- The Windows installer and the executable are not code signed. Windows
  SmartScreen can warn you. Check the release page and the file hash before you
  run a build that you did not make yourself.
- The PDF statements are not signed. They are cost statements, not official tax
  invoices.
- The app writes a log file. The log can contain file paths. Send it only when
  you agree that the maintainer sees those paths.
