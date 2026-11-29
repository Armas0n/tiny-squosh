# Verified sources

Versions are resolved from registries at initialization and locked, rather than
relying on a stale `latest` range for reproducible installs.

- Tauri native command bridge: https://v2.tauri.app/develop/calling-rust/
- Tauri prerequisites: https://v2.tauri.app/start/prerequisites/
- Tauri native distribution: https://v2.tauri.app/distribute/pipelines/github/
- Tauri cross-build for Windows: https://v2.tauri.app/distribute/windows-installer/#build-windows-apps-on-linux-and-macos
- Tauri Linux distribution baseline: https://v2.tauri.app/distribute/appimage/#limitations
- Solid reactive resources: https://docs.solidjs.com/reference/basic-reactivity/create-resource
- Squoosh codecs: https://github.com/GoogleChromeLabs/squoosh/tree/dev/codecs
- MozJPEG: https://github.com/mozilla/mozjpeg and https://github.com/kornelski/mozjpeg-rust
- OxiPNG memory API: https://docs.rs/oxipng/latest/oxipng/fn.optimize_from_memory.html
- libwebp Rust encoder: https://docs.rs/webp/latest/webp/struct.Encoder.html
- WebP color profiles: https://developers.google.com/speed/webp/docs/riff_container#color-profile
- ICC transforms: https://github.com/awxkee/moxcms/releases/tag/0.9.1
- MCP Rust SDK: https://github.com/modelcontextprotocol/rust-sdk
- MCP HTTP transport and local Origin validation: https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http

MCP protocol version support is reported accurately by the server and tested with
the official SDK. No deprecated Squoosh Node CLI runtime is required.
