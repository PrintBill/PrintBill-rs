# Third-party notices

PrintBill-rs is distributed with the components below. Each component keeps its
own license. The license texts are in the packages and on the linked pages.
`Cargo.lock` lists every crate and its exact version, including transitive
dependencies.

| Component | Use in PrintBill | License |
|---|---|---|
| [eframe / egui / egui_extras](https://github.com/emilk/egui) | Window, interface, widgets | MIT OR Apache-2.0 |
| [rusqlite](https://github.com/rusqlite/rusqlite) | SQLite access | MIT |
| [SQLite](https://www.sqlite.org/) | Database engine (bundled) | Public domain |
| [chrono](https://github.com/chronotope/chrono) | Dates and times | MIT OR Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | Settings and metadata | MIT OR Apache-2.0 |
| [zip](https://github.com/zip-rs/zip2) | Read 3MF archives | MIT |
| [quick-xml](https://github.com/tafia/quick-xml) | Read 3MF XML | MIT |
| [image](https://github.com/image-rs/image) | Print images | MIT OR Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd) | File and folder dialogs | MIT |
| [printpdf](https://github.com/fschutt/printpdf) | PDF generation | MIT |
| [sha2](https://github.com/RustCrypto/hashes) | File hashes | MIT OR Apache-2.0 |
| [hex](https://github.com/KokaKiwi/rust-hex) | Hash text | MIT OR Apache-2.0 |
| [ureq](https://github.com/algesten/ureq) | HTTPS requests for updates | MIT OR Apache-2.0 |
| [rustls](https://github.com/rustls/rustls) | TLS for update requests | ISC |
| [ring](https://github.com/briansmith/ring) | Cryptography for TLS and hashes | Apache-2.0 AND ISC |
| [rustls-webpki](https://github.com/rustls/webpki) | Certificate checks | ISC |
| [webpki-roots](https://github.com/rustls/webpki-roots) | Trusted root certificates | CDLA-Permissive-2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) | Windows API | MIT OR Apache-2.0 |
| [winresource](https://github.com/mxre/winres) | Icon and version resource (build only) | MIT |
| [DejaVu Sans](https://dejavu-fonts.github.io/) | Interface and PDF fonts | DejaVu Fonts License |

## DejaVu Sans

The fonts in `assets/fonts` are DejaVu Sans and DejaVu Sans Bold. They are
distributed under the DejaVu Fonts License, which is based on the Bitstream Vera
Fonts License. The full license text is at
<https://dejavu-fonts.github.io/License.html>.

## Logo

The PrintBill logo in `assets` is part of this project and is published under
the MIT license of the repository.
