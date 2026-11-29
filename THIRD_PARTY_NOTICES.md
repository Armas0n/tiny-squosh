# Third-party notices

TinySquosh uses the same independently maintained open-source codec projects
used by Squoosh: MozJPEG, OxiPNG and libwebp, compiled natively through Rust
bindings. It does not embed Squoosh's UI or claim affiliation with Squoosh or
TinyPNG.

- MozJPEG / libjpeg-turbo: IJG, BSD and zlib-style notices from `mozjpeg-sys`.
- libwebp: BSD-3-Clause and its additional patent grant.
- OxiPNG: MIT; libdeflate has its own permissive license.
- The Linux AppImage includes the ALSA shared library (LGPL-2.1-or-later).
  Its copyright notice and license are in `usr/share/doc/alsa-lib/` inside the image.
- Tauri and Rust ecosystem dependencies retain their declared licenses.
- SolidJS and Seroval: MIT; Tauri's frontend API and dialog plugin retain their
  Apache-2.0 / MIT notices.
- The Select uses Kobalte (MIT) and follows the
  [shadcn-solidjs Select composition](https://shadcn-solidjs.com/docs/components/select).

The generated [full dependency notices](docs/THIRD_PARTY_LICENSES.txt) cover
the committed Cargo.lock across supported platforms, including test/build-only
dependencies, and the shipped frontend packages. Regenerate with `bun run licenses`
after dependency changes. Both notice files are bundled as application resources.
Original source headers and the upstream licenses remain authoritative.
