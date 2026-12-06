# GhostFrame — Implementation Checklist

- [x] **Step 1:** Archive draft `gemini-*` files into `history/` and create `implementation.md`.
- [x] **Step 2:** Configure `Cargo.toml` for `ghostframe` (`edition = "2024"`, pinned `servo` with `media-gstreamer`/`devtools`/`multiprocess` disabled, `egui` + `egui_glow` + `egui-winit`, `lto = "thin"`).
- [x] **Step 3:** Implement `src/delegate.rs` (`Tab`, `BrowserState`, `GhostDelegate` with URL/title/history/load-status sync, `target="_blank"` tab creation, permission denial, and zero-disk defaults).
- [x] **Step 4:** Implement `src/chrome.rs` (40px top bar via `egui` + `CentralPanel` `PaintCallback` blitting the active `WebView`).
- [x] **Step 5:** Implement `src/main.rs` (`harden_process`, RAM-only env setup, URL/DuckDuckGo search parser, `Waker`, `winit` event loop, keyboard shortcuts + Panic Nuke, and input forwarding) while keeping total Rust LOC minimal for human auditing.
- [x] **Step 6:** Run static zero-disk audit (`grep` + `wc -l`) and `cargo check` (no `cargo build`).
- [x] **Step 7:** Measure disk/RAM usage and CPU specs to estimate full `cargo build --release` feasibility on this machine and storage.
- [x] **Step 8:** Add built-in invisible Pi-hole-style adblocker (`src/adblock.rs` + StevenBlack `src/blocklist.txt`) wired into `WebViewDelegate` and `ServoDelegate`.
- [x] **Step 9:** Verify with `cargo clippy --release --no-deps -- -D warnings` and build release binary (`cargo build --release -j 4`).
- [x] **Step 10:** Fix top-bar `egui` `default_fonts`, link click routing, and clean GPU shutdown (`SIGSEGV`); add right-click context menu (Open Link + Raw HTTPS Show Source), dynamic auto-hiding overlay scrollbar, and baked-in Mozilla `webpki-roots` + HTTPS-only TLS hardening.
- [x] **Step 11:** Fix Servo `subresource_integrity.rs` panic on blocked scripts (`403 Forbidden` + `.finish()`), enable WebGL (`servo-webgl` + `mozangle`), add per-session random mainstream browser persona (`src/persona.rs`), and add full 925-crate SBOM & Credits to `README.md`.
- [x] **Step 12:** Add external RAM-only `mpv` playback with help page, `--verbose`/`-v` diagnostics, and all 10 compact features (hover URL preview pill, tracking-param stripper, canvas noise, `[N]` block counter, zoom, tab shortcuts, copy clean URL, `Ctrl+F` find bar, CLI URLs, and `Ctrl+Shift+S` RAM-only clipboard screenshot).
