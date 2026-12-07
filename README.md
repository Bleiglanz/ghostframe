# GhostFrame

**A single-binary, zero-disk, paranoid-grade ephemeral web browser written in ~1,582 lines of auditable Rust.**

Backed by the [Servo](https://servo.org) engine (`v0.9.0`), `winit`, and an `egui` + `egui_glow` 40px top bar — built so a human can read the entire browser source in ten minutes and verify every claim with `strace`.

**Cloudflare and strict anti-bot gates (e.g. DataDome / NYTimes) may not like this browser. Use only if you know what you are doing.**

> **Why strict anti-bot WAFs may block GhostFrame:**
> - **TLS fingerprint (JA3/JA4):** GhostFrame uses pure-Rust `rustls` + `aws-lc-rs`, whose TLS handshake differs from Firefox/Chrome's NSS/BoringSSL handshakes.
> - **Zero-cookie ephemeral sessions & adblocking:** Every launch (and `NUKE`) starts with zero prior cookies/reputation and cancels third-party tracker/telemetry scripts.
> - **Engine differences:** Servo's DOM/JS surface still differs from mainstream Chrome and Firefox, and GhostFrame intentionally does not attempt to bypass anti-bot challenges or CAPTCHAs. If a site presents a visible human-verification challenge, complete it manually or use a standard browser for sites behind strict anti-bot gates.

### Download Prebuilt Linux Binary (`v0.1.0`)

- **Latest Linux x86_64 binary:** [ghostframe-linux-x86_64](https://github.com/Bleiglanz/ghostframe/releases/latest/download/ghostframe-linux-x86_64) ([v0.1.0 release](https://github.com/Bleiglanz/ghostframe/releases/tag/v0.1.0))
- **SHA-256 checksum:** [SHA256SUMS.txt](https://github.com/Bleiglanz/ghostframe/releases/latest/download/SHA256SUMS.txt)

```bash
curl -LO https://github.com/Bleiglanz/ghostframe/releases/latest/download/ghostframe-linux-x86_64
curl -LO https://github.com/Bleiglanz/ghostframe/releases/latest/download/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt && chmod +x ghostframe-linux-x86_64 && ./ghostframe-linux-x86_64
```

---

## Why It's a Flex

| Invariant | Implementation |
|---|---|
| **Zero Disk Writes** | Never passes a persistent path to Servo (`storage_directory: None`, `cache_directory: None`). Redirects `TMPDIR=/dev/shm` and `MESA_SHADER_CACHE_DIR=/dev/shm/ghostframe-mesa` (`tmpfs` RAM) and disables NVIDIA disk shader caching (`__GL_SHADER_DISK_CACHE=0`) before any thread spawns. Zero `File::create`, `OpenOptions`, or database code in `src/`. Verified with `strace`. |
| **Process Memory Hardening** | Sets `RLIMIT_CORE = 0`, Linux `prctl(PR_SET_DUMPABLE, 0)` (blocks core dumps and `ptrace` inspection), and calls `mlockall` at startup (`MCL_CURRENT \| MCL_FUTURE` when `RLIMIT_MEMLOCK` is unlimited, safely falling back to `MCL_CURRENT` when finite so SpiderMonkey's `PROT_NONE` guard arenas don't `EAGAIN`). |
| **Hardened TLS & HTTPS-Only** | Pure-Rust `rustls` + `aws-lc-rs` (TLS 1.2 & TLS 1.3 only, AEAD + forward secrecy). Trusts **only the 112 baked-in Mozilla NSS root CAs** (`network_use_webpki_roots = true`) — immune to host `/etc/ssl/certs` or `$SSL_CERT_FILE` MITM injection, with zero CA disk reads. Strict HTTPS-only (`network_enforce_tls_enabled = true`, including `localhost` and `.onion`). |
| **Invisible Pi-Hole Adblocker & Tracker Stripper** | **80,608** deduplicated StevenBlack ad/tracker/malware domains compiled directly into the binary via `include_str!("blocklist.txt")`. Intercepted in both `WebViewDelegate` and `ServoDelegate` (even after Panic Nuke) and cancelled (`LoadCancelled`) before a single packet leaves the machine, with a subtle live `[N]` session block counter in the top bar. Automatically strips `utm_*`, `fbclid`, `gclid`, `mc_eid`, `igsh`, `si`, etc. from URLs on navigation, right-click open, copy, source view, and `mpv` launch. |
| **WebGL 2 + Random Firefox Persona, Canvas Noise, Font Allowlist & Fixed `en-US`/`UTC`** | Full hardware-accelerated WebGL & WebGL 2 (`servo-webgl` + `mozangle`, `dom_webgl2_enabled = true`) plus modern RAM-only DOM APIs (`Web Animations`, `IntersectionObserver`, `IndexedDB`, `CookieStore`, `adoptedStyleSheets`, `VisualViewport`, `OffscreenCanvas`), paired with per-session random desktop **Firefox 147** personas across Windows/macOS/Linux (aligned with Servo's SpiderMonkey engine and no Chromium `Sec-Ch-Ua*` header mismatch): coherent HTTP `User-Agent`, `navigator.platform`/`vendor`/`hardwareConcurrency`, masked WebGL `UNMASKED_VENDOR`/`UNMASKED_RENDERER` strings, 32-bit per-session deterministic non-transparent pixel canvas noise (`getImageData`/`toDataURL`/`toBlob`), pure in-memory `libfontconfig` allowlist (exposes only `DejaVu Sans/Serif/Sans Mono` while `@font-face` web fonts still work), and fixed **`en-US`** locale + **`UTC`** timezone — re-randomized on every launch and Panic Nuke. *(Note: defeats passive UA/locale/timezone/font/navigator/GPU/canvas fingerprinting; active JS-engine or TLS JA3/JA4 fingerprinters can still distinguish Servo/`rustls`.)* |
| **Safe Raw Source Viewer** | Right-click any link or page → **Show source in new tab**. Fetches raw bytes over HTTPS-only using baked-in `webpki-roots` and the session's persona `User-Agent` (2 MiB RAM cap, respects adblocker, **zero JS execution**, zero disk I/O) and opens it in a new tab as `data:text/plain`. |
| **External RAM-Only Video (`mpv`)** | Zero GStreamer / codec libraries linked into the browser binary. Right-click any video link or page → **Play in mpv (RAM-only)** spawns `mpv --no-config --no-resume-playback --cache=yes --cache-on-disk=no --ytdl-raw-options=no-cache-dir= -- <https-url>` (respecting HTTPS-only, adblocker, and persona UA). If `mpv` isn't installed, GhostFrame opens an in-tab setup help page. |
| **RAM-Only Screenshots (`Ctrl+Shift+S`)** | Captures the active viewport via Servo's `take_screenshot()` and copies the RGBA image straight to the Wayland/X11 clipboard in RAM (`arboard`) — zero PNG files ever hit disk. |
| **Panic Nuke (`NUKE` / `Ctrl+Shift+Delete`)** | Drops all `WebView`s, volatile-zeros URL/find RAM buffers, clears the clipboard, cleanly tears down `Servo` (unlinking `/dev/shm/.tmp*`), and replaces the process in-place via Linux `execve("/proc/self/exe")` so the kernel destroys the entire address space (SpiderMonkey heap, IndexedDB, cookies, TLS sessions, WebRender textures) and launches a fresh GhostFrame with a newly rolled persona. |
| **Zero Bloat** | No settings menu, no profiles, no history, no bookmarks, no extensions, no telemetry, no devtools, no GStreamer, no multiprocess sprawl, no download folder writes. |
| **Human-Auditable Codebase** | **1,582 lines of Rust** (Edition 2024) across 5 files, passing `#![deny(clippy::all)]` and `#![warn(clippy::pedantic)]` with zero warnings. |

---

## Codebase Layout

```text
src/
├── main.rs        (829 lines)  Hardening, HTTPS-only Servo builder, CLI URLs, shortcuts, zoom, screenshots, raw source & mpv launch
├── chrome.rs      (297 lines)  40px egui top bar, [N] block counter, Ctrl+F find bar, hover URL pill, context menu & overlay scrollbar
├── delegate.rs    (254 lines)  Tab/BrowserState, WebViewDelegate & ServoDelegate, hover status & right-click context menu
├── persona.rs     (124 lines)  Per-session random mainstream browser persona + WebGL/navigator/canvas spoof script
├── adblock.rs      (78 lines)  O(1) suffix-matching Pi-hole domain blocker, counter & URL tracking-param stripper
└── blocklist.txt (80,608 domains)  Deduplicated StevenBlack hosts baked into the binary
```

---

## Controls & Shortcuts

- **Top 40px bar:** `<` Back · `>` Forward · `R`/`X` Reload/Stop · `H` Home (`https://duckduckgo.com`) · URL / DuckDuckGo search input · `[N]` blocked-request counter · **`NUKE`** button · Tab strip (`x` close, `+` new tab)
- **Anti-phishing hover pill:** Hovering any link displays its real destination URL in the bottom-left corner before you click
- **Right-click menu:** Open link in new tab · Copy clean link · Show link source in new tab · Play link in mpv (RAM-only) · Copy clean page URL · Show page source in new tab · Play page in mpv (RAM-only)
- **Optional media setup:** To use *Play in mpv (RAM-only)*, install `mpv` and `yt-dlp` on your system (e.g. `sudo apt install mpv yt-dlp`). GhostFrame itself stays a zero-extra-dependency binary.
- **Dynamic scrollbar:** Thin 6px auto-hiding `egui` overlay thumb on the right edge (fades out after 1.2s)

| Shortcut | Action |
|---|---|
| `Ctrl+L` / `Cmd+L` | Focus and select URL bar |
| `Ctrl+F` / `Cmd+F` | Open in-page find bar (`Enter` next, `Shift+Enter` prev, `Esc` close) |
| `Ctrl+T` / `Cmd+T` | New Home tab (`https://duckduckgo.com`) |
| `Ctrl+W` / `Cmd+W` | Close active tab (spawns fresh Home tab if last) |
| `Ctrl+1..9` / `Ctrl+Tab` / `Ctrl+Shift+Tab` | Switch tabs by index or cycle next/previous |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / zoom out / reset zoom |
| `Ctrl+Shift+S` | **RAM-only screenshot** of active viewport straight to clipboard |
| `Alt+Left` / `Alt+Right` | Back / Forward |
| `F5` / `Ctrl+R` | Reload active tab |
| `Ctrl+Shift+Delete` | **Panic Nuke** — wipe all tabs, re-instantiate Servo & roll new persona |
| `Escape` | Dismiss context menu / find bar / unfocus URL bar |

---

## Build & Verify (Linux)

> Requires Rust (Edition 2024), `clang`, `cmake`, `ninja`, `pkg-config`, and standard OpenGL/EGL/Wayland/X11 dev headers. No GStreamer needed (`media-gstreamer` is disabled).

```bash
# On Ubuntu/Debian, point bindgen to libstdc++ headers for mozangle (WebGL):
export BINDGEN_EXTRA_CLANG_ARGS="-isystem /usr/include/c++/13 -isystem /usr/include/x86_64-linux-gnu/c++/13"

# Lint (pedantic, zero warnings)
cargo clippy --release --no-deps -- -D warnings

# Build stripped single binary (opt-level = 3, ThinLTO, stripped)
cargo build --release -j 4

# Run (silent by default; pass URLs as args and/or --verbose / -v for stderr diagnostics)
./target/release/ghostframe
./target/release/ghostframe https://example.com https://threejs.org/examples/
./target/release/ghostframe --verbose
```

### Zero-Disk `strace` Audit

```bash
strace -f -e trace=openat,creat,mkdir,mkdirat,rename,renameat,renameat2,unlink,unlinkat \
  -o /dev/shm/ghostframe-strace.log \
  ./target/release/ghostframe
```

All temporary Servo runtime state stays strictly inside RAM-only `/dev/shm/.tmp*` and is removed automatically on clean window close (leaving zero forensic artifacts on disk).

### Binary Footprint & System Libraries (`ldd`)

GhostFrame ships as a **single stripped x86_64 ELF executable (~98 MiB)** with **zero** sidecar `.so` files, `resources/` folders, or config files: Servo, SpiderMonkey, WebRender, Stylo, ANGLE, AWS-LC, HarfRust, egui fonts, Servo default resources, 112 Mozilla root CAs, and 80,608 adblock domains are all statically compiled into the binary.

Only **12 standard Linux base libraries** are dynamically linked (verified via `ldd target/release/ghostframe`), plus runtime `dlopen` for the host's Wayland/X11 and OpenGL/EGL GPU drivers:

```text
libstdc++.so.6       libz.so.1            libfontconfig.so.1
libgcc_s.so.1        libm.so.6            libc.so.6
libfreetype.so.6     libexpat.so.1        libbz2.so.1.0
libpng16.so.16       libbrotlidec.so.1    libbrotlicommon.so.1
```

---

## Software Bill of Materials (SBOM) & Credits

GhostFrame stands on the shoulders of extraordinary open-source projects. Every direct dependency, core engine component, embedded dataset, and transitive crate locked in [Cargo.lock](Cargo.lock) is credited below.

### Direct Dependencies (`Cargo.toml`)

| Crate | Version | License | Role | Credit / Project |
|---|---|---|---|---|
| [`servo`](https://github.com/servo/servo) | `0.9.0` (`40745e65`) | MPL-2.0 | Embeddable web browser engine (HTML, CSS, DOM, layout, networking, WebGL) | The Servo Project Developers |
| [`winit`](https://github.com/rust-windowing/winit) | `0.30.13` | Apache-2.0 | Cross-platform Wayland/X11 window creation & event loop | Rust Windowing Contributors |
| [`egui`](https://github.com/emilk/egui) | `0.38.0` | MIT / Apache-2.0 | Immediate-mode 40px top chrome bar, context menu & overlay scrollbar | Emil Ernerfeldt & egui Contributors |
| [`egui_glow`](https://github.com/emilk/egui) | `0.38.0` | MIT / Apache-2.0 | OpenGL (`glow`) renderer & `winit` integration for `egui` | Emil Ernerfeldt & egui Contributors |
| [`rustls`](https://github.com/rustls/rustls) | `0.23.48` | Apache-2.0 / ISC / MIT | Pure-Rust TLS 1.2 / TLS 1.3 protocol stack | Rustls Contributors |
| [`hyper`](https://github.com/hyperium/hyper) | `1.13.0` | MIT | HTTP/1.1 & HTTP/2 client used by the raw source viewer | Hyperium / Sean McArthur |
| [`hyper-util`](https://github.com/hyperium/hyper-util) | `0.1.21` | MIT | Legacy pooled HTTP client & Tokio executor glue | Hyperium Contributors |
| [`hyper-rustls`](https://github.com/rustls/hyper-rustls) | `0.27.10` | Apache-2.0 / ISC / MIT | HTTPS-only connector with `webpki-roots` for raw source fetching | Rustls Contributors |
| [`http-body-util`](https://github.com/hyperium/http-body) | `0.1.5` | MIT | Size-limited (2 MiB) RAM response body collection | Hyperium Contributors |
| [`tokio`](https://github.com/tokio-rs/tokio) | `1.54.1` | MIT | Async runtime for HTTPS raw source fetches | Tokio Contributors |
| [`url`](https://github.com/servo/rust-url) | `2.5.9` | MIT / Apache-2.0 | WHATWG URL parser | The rust-url / Servo Developers |
| [`euclid`](https://github.com/servo/euclid) | `0.22.14` | MIT / Apache-2.0 | 2D geometry types (`Size2D`, `Rect`, `Scale`) | The Servo Project Developers |
| [`dpi`](https://github.com/rust-windowing/winit) | `0.1.2` | Apache-2.0 | Physical/logical pixel sizing types | Rust Windowing Contributors |
| [`arboard`](https://github.com/1Password/arboard) | `3.7.0` | MIT / Apache-2.0 | RAM-only RGBA screenshot copy to Wayland/X11 clipboard | 1Password & arboard Contributors |
| [`libc`](https://github.com/rust-lang/libc) | `0.2.191` | MIT / Apache-2.0 | Unix FFI for `setrlimit`, `mlockall`, and `prctl` | The Rust Project Developers |

### Core Engine Components & Embedded Data

| Component / Dataset | Version / Source | License | Role | Credit |
|---|---|---|---|---|
| **SpiderMonkey** (`mozjs` / `mozjs_sys`) | `0.28.0` / `153.8.0-0` | MPL-2.0 | JavaScript JIT engine | Mozilla & Servo |
| **WebRender** (`webrender`) | `0.70.1` | MPL-2.0 | GPU-accelerated 2D/3D compositor | Mozilla & Servo |
| **Stylo** (`stylo`) | `0.25.0` | MPL-2.0 | Parallel CSS selector & cascade engine | Mozilla & Servo |
| **ANGLE** (`mozangle`) | `0.7.1` | BSD-3-Clause | WebGL GLSL shader translation & validation | Google & Mozilla |
| **AWS-LC** (`aws-lc-rs`) | `1.19.0` | Apache-2.0 / ISC | Cryptographic primitives for `rustls` | Amazon Web Services |
| **Mozilla NSS Root CAs** (`webpki-roots`) | `1.0.12` (112 roots) | MPL-2.0 / CDLA-Permissive-2.0 | Baked-in TLS trust anchors | Mozilla & Rustls |
| **HarfRust & FreeType** (`harfrust`) | `0.15.0` | MIT / FTL | Pure-Rust text shaping & bundled font rendering | Google Fonts / HarfBuzz / FreeType |
| **epaint Default Fonts** (`epaint_default_fonts`) | `0.38.0` | MIT / OFL / Apache-2.0 | Embedded UI fonts (Hack, Ubuntu-Light, Noto Emoji) | egui & respective font authors |
| **StevenBlack Unified Hosts** (`src/blocklist.txt`) | 80,608 domains | MIT | Baked-in Pi-hole-style adware & malware blocklist | [Steven Black & contributors](https://github.com/StevenBlack/hosts) |

### Complete Transitive Crate SBOM (925 Crates Locked in `Cargo.lock`)

<details>
<summary>Expand full list of all 925 locked Rust crates</summary>

| Crate | Version | Source |
|---|---|---|
| `ab_glyph` | `0.2.32` | [crates.io](https://crates.io/crates/ab_glyph/0.2.32) |
| `ab_glyph_rasterizer` | `0.1.10` | [crates.io](https://crates.io/crates/ab_glyph_rasterizer/0.1.10) |
| `accesskit` | `0.25.2` | [crates.io](https://crates.io/crates/accesskit/0.25.2) |
| `addr2line` | `0.27.1` | [crates.io](https://crates.io/crates/addr2line/0.27.1) |
| `adler2` | `2.0.1` | [crates.io](https://crates.io/crates/adler2/2.0.1) |
| `aead` | `0.6.1` | [crates.io](https://crates.io/crates/aead/0.6.1) |
| `aes` | `0.9.4` | [crates.io](https://crates.io/crates/aes/0.9.4) |
| `aes-gcm` | `0.11.1` | [crates.io](https://crates.io/crates/aes-gcm/0.11.1) |
| `aes-kw` | `0.3.1` | [crates.io](https://crates.io/crates/aes-kw/0.3.1) |
| `ahash` | `0.8.16` | [crates.io](https://crates.io/crates/ahash/0.8.16) |
| `aho-corasick` | `1.1.5` | [crates.io](https://crates.io/crates/aho-corasick/1.1.5) |
| `aligned` | `0.4.3` | [crates.io](https://crates.io/crates/aligned/0.4.3) |
| `aligned-vec` | `0.6.4` | [crates.io](https://crates.io/crates/aligned-vec/0.6.4) |
| `alloc-no-stdlib` | `3.0.0` | [crates.io](https://crates.io/crates/alloc-no-stdlib/3.0.0) |
| `alloc-stdlib` | `0.3.0` | [crates.io](https://crates.io/crates/alloc-stdlib/0.3.0) |
| `allocator-api2` | `0.2.22` | [crates.io](https://crates.io/crates/allocator-api2/0.2.22) |
| `android-activity` | `0.6.1` | [crates.io](https://crates.io/crates/android-activity/0.6.1) |
| `android-properties` | `0.2.2` | [crates.io](https://crates.io/crates/android-properties/0.2.2) |
| `android_system_properties` | `0.1.7` | [crates.io](https://crates.io/crates/android_system_properties/0.1.7) |
| `anstream` | `1.0.1` | [crates.io](https://crates.io/crates/anstream/1.0.1) |
| `anstyle` | `1.0.15` | [crates.io](https://crates.io/crates/anstyle/1.0.15) |
| `anstyle-parse` | `1.0.1` | [crates.io](https://crates.io/crates/anstyle-parse/1.0.1) |
| `anstyle-query` | `1.1.6` | [crates.io](https://crates.io/crates/anstyle-query/1.1.6) |
| `anstyle-wincon` | `3.0.12` | [crates.io](https://crates.io/crates/anstyle-wincon/3.0.12) |
| `anyhow` | `1.0.105` | [crates.io](https://crates.io/crates/anyhow/1.0.105) |
| `app_units` | `0.7.8` | [crates.io](https://crates.io/crates/app_units/0.7.8) |
| `arbitrary` | `1.5.0` | [crates.io](https://crates.io/crates/arbitrary/1.5.0) |
| `arboard` | `3.7.0` | [crates.io](https://crates.io/crates/arboard/3.7.0) |
| `arg_enum_proc_macro` | `0.3.4` | [crates.io](https://crates.io/crates/arg_enum_proc_macro/0.3.4) |
| `argon2` | `0.6.0` | [crates.io](https://crates.io/crates/argon2/0.6.0) |
| `arrayref` | `0.3.9` | [crates.io](https://crates.io/crates/arrayref/0.3.9) |
| `arraystring` | `0.3.0` | [crates.io](https://crates.io/crates/arraystring/0.3.0) |
| `arrayvec` | `0.7.9` | [crates.io](https://crates.io/crates/arrayvec/0.7.9) |
| `as-raw-xcb-connection` | `1.0.1` | [crates.io](https://crates.io/crates/as-raw-xcb-connection/1.0.1) |
| `as-slice` | `0.2.1` | [crates.io](https://crates.io/crates/as-slice/0.2.1) |
| `async-compression` | `0.4.54` | [crates.io](https://crates.io/crates/async-compression/0.4.54) |
| `async-recursion` | `1.2.0` | [crates.io](https://crates.io/crates/async-recursion/1.2.0) |
| `async-tungstenite` | `0.35.0` | [crates.io](https://crates.io/crates/async-tungstenite/0.35.0) |
| `atomic-waker` | `1.1.2` | [crates.io](https://crates.io/crates/atomic-waker/1.1.2) |
| `atomic_refcell` | `0.1.14` | [crates.io](https://crates.io/crates/atomic_refcell/0.1.14) |
| `autocfg` | `1.5.1` | [crates.io](https://crates.io/crates/autocfg/1.5.1) |
| `av-scenechange` | `0.14.1` | [crates.io](https://crates.io/crates/av-scenechange/0.14.1) |
| `av1-grain` | `0.2.5` | [crates.io](https://crates.io/crates/av1-grain/0.2.5) |
| `avif-serialize` | `0.8.9` | [crates.io](https://crates.io/crates/avif-serialize/0.8.9) |
| `aws-lc-rs` | `1.19.0` | [crates.io](https://crates.io/crates/aws-lc-rs/1.19.0) |
| `aws-lc-sys` | `0.47.0` | [crates.io](https://crates.io/crates/aws-lc-sys/0.47.0) |
| `backtrace` | `0.3.77` | [crates.io](https://crates.io/crates/backtrace/0.3.77) |
| `base16ct` | `1.0.0` | [crates.io](https://crates.io/crates/base16ct/1.0.0) |
| `base64` | `0.22.1` | [crates.io](https://crates.io/crates/base64/0.22.1) |
| `base64` | `0.23.1` | [crates.io](https://crates.io/crates/base64/0.23.1) |
| `base64ct` | `1.8.3` | [crates.io](https://crates.io/crates/base64ct/1.8.3) |
| `bincode` | `1.3.3` | [crates.io](https://crates.io/crates/bincode/1.3.3) |
| `bindgen` | `0.72.1` | [crates.io](https://crates.io/crates/bindgen/0.72.1) |
| `bit_field` | `0.10.4` | [crates.io](https://crates.io/crates/bit_field/0.10.4) |
| `bitflags` | `1.3.2` | [crates.io](https://crates.io/crates/bitflags/1.3.2) |
| `bitflags` | `2.13.2` | [crates.io](https://crates.io/crates/bitflags/2.13.2) |
| `bitstream-io` | `4.10.0` | [crates.io](https://crates.io/crates/bitstream-io/4.10.0) |
| `blake2` | `0.11.0` | [crates.io](https://crates.io/crates/blake2/0.11.0) |
| `block-buffer` | `0.10.4` | [crates.io](https://crates.io/crates/block-buffer/0.10.4) |
| `block-buffer` | `0.12.1` | [crates.io](https://crates.io/crates/block-buffer/0.12.1) |
| `block-padding` | `0.4.2` | [crates.io](https://crates.io/crates/block-padding/0.4.2) |
| `block2` | `0.5.1` | [crates.io](https://crates.io/crates/block2/0.5.1) |
| `block2` | `0.6.2` | [crates.io](https://crates.io/crates/block2/0.6.2) |
| `brotli` | `9.1.5` | [crates.io](https://crates.io/crates/brotli/9.1.5) |
| `brotli-decompressor` | `6.4.2` | [crates.io](https://crates.io/crates/brotli-decompressor/6.4.2) |
| `bs58` | `0.5.1` | [crates.io](https://crates.io/crates/bs58/0.5.1) |
| `buf-read-ext` | `0.4.0` | [crates.io](https://crates.io/crates/buf-read-ext/0.4.0) |
| `build-parallel` | `0.1.2` | [crates.io](https://crates.io/crates/build-parallel/0.1.2) |
| `built` | `0.8.1` | [crates.io](https://crates.io/crates/built/0.8.1) |
| `bumpalo` | `3.20.4` | [crates.io](https://crates.io/crates/bumpalo/3.20.4) |
| `byte-slice-cast` | `1.2.3` | [crates.io](https://crates.io/crates/byte-slice-cast/1.2.3) |
| `bytemuck` | `1.25.2` | [crates.io](https://crates.io/crates/bytemuck/1.25.2) |
| `bytemuck_derive` | `1.12.1` | [crates.io](https://crates.io/crates/bytemuck_derive/1.12.1) |
| `byteorder` | `1.5.1` | [crates.io](https://crates.io/crates/byteorder/1.5.1) |
| `byteorder-lite` | `0.1.0` | [crates.io](https://crates.io/crates/byteorder-lite/0.1.0) |
| `bytes` | `1.12.2` | [crates.io](https://crates.io/crates/bytes/1.12.2) |
| `calendrical_calculations` | `0.2.4` | [crates.io](https://crates.io/crates/calendrical_calculations/0.2.4) |
| `calloop` | `0.13.0` | [crates.io](https://crates.io/crates/calloop/0.13.0) |
| `calloop` | `0.14.5` | [crates.io](https://crates.io/crates/calloop/0.14.5) |
| `calloop-wayland-source` | `0.3.0` | [crates.io](https://crates.io/crates/calloop-wayland-source/0.3.0) |
| `calloop-wayland-source` | `0.4.1` | [crates.io](https://crates.io/crates/calloop-wayland-source/0.4.1) |
| `cbc` | `0.2.1` | [crates.io](https://crates.io/crates/cbc/0.2.1) |
| `cbindgen` | `0.29.4` | [crates.io](https://crates.io/crates/cbindgen/0.29.4) |
| `cc` | `1.13.0` | [crates.io](https://crates.io/crates/cc/1.13.0) |
| `cexpr` | `0.6.0` | [crates.io](https://crates.io/crates/cexpr/0.6.0) |
| `cfg-if` | `1.0.5` | [crates.io](https://crates.io/crates/cfg-if/1.0.5) |
| `cfg_aliases` | `0.2.2` | [crates.io](https://crates.io/crates/cfg_aliases/0.2.2) |
| `cgl` | `0.3.2` | [crates.io](https://crates.io/crates/cgl/0.3.2) |
| `chacha20` | `0.10.2` | [crates.io](https://crates.io/crates/chacha20/0.10.2) |
| `chacha20poly1305` | `0.11.0` | [crates.io](https://crates.io/crates/chacha20poly1305/0.11.0) |
| `chardetng` | `1.0.0` | [crates.io](https://crates.io/crates/chardetng/1.0.0) |
| `chrono` | `0.4.45` | [crates.io](https://crates.io/crates/chrono/0.4.45) |
| `cipher` | `0.5.2` | [crates.io](https://crates.io/crates/cipher/0.5.2) |
| `clang-sys` | `1.9.1` | [crates.io](https://crates.io/crates/clang-sys/1.9.1) |
| `clap` | `4.6.10` | [crates.io](https://crates.io/crates/clap/4.6.10) |
| `clap_builder` | `4.6.10` | [crates.io](https://crates.io/crates/clap_builder/4.6.10) |
| `clap_lex` | `1.1.2` | [crates.io](https://crates.io/crates/clap_lex/1.1.2) |
| `clipboard-win` | `5.5.0` | [crates.io](https://crates.io/crates/clipboard-win/5.5.0) |
| `cmake` | `0.1.58` | [crates.io](https://crates.io/crates/cmake/0.1.58) |
| `cmov` | `0.5.4` | [crates.io](https://crates.io/crates/cmov/0.5.4) |
| `cobs` | `0.3.0` | [crates.io](https://crates.io/crates/cobs/0.3.0) |
| `color` | `0.3.3` | [crates.io](https://crates.io/crates/color/0.3.3) |
| `color_quant` | `1.1.0` | [crates.io](https://crates.io/crates/color_quant/1.1.0) |
| `colorchoice` | `1.0.6` | [crates.io](https://crates.io/crates/colorchoice/1.0.6) |
| `combine` | `4.6.9` | [crates.io](https://crates.io/crates/combine/4.6.9) |
| `compression-codecs` | `0.4.49` | [crates.io](https://crates.io/crates/compression-codecs/0.4.49) |
| `compression-core` | `0.4.34` | [crates.io](https://crates.io/crates/compression-core/0.4.34) |
| `concurrent-queue` | `2.5.0` | [crates.io](https://crates.io/crates/concurrent-queue/2.5.0) |
| `const-oid` | `0.10.3` | [crates.io](https://crates.io/crates/const-oid/0.10.3) |
| `content-security-policy` | `0.9.0` | [crates.io](https://crates.io/crates/content-security-policy/0.9.0) |
| `cookie` | `0.16.2` | [crates.io](https://crates.io/crates/cookie/0.16.2) |
| `cookie` | `0.18.3` | [crates.io](https://crates.io/crates/cookie/0.18.3) |
| `core-foundation` | `0.10.1` | [crates.io](https://crates.io/crates/core-foundation/0.10.1) |
| `core-foundation` | `0.9.4` | [crates.io](https://crates.io/crates/core-foundation/0.9.4) |
| `core-foundation-sys` | `0.8.7` | [crates.io](https://crates.io/crates/core-foundation-sys/0.8.7) |
| `core-graphics` | `0.23.2` | [crates.io](https://crates.io/crates/core-graphics/0.23.2) |
| `core-graphics-types` | `0.1.3` | [crates.io](https://crates.io/crates/core-graphics-types/0.1.3) |
| `core-text` | `20.1.0` | [crates.io](https://crates.io/crates/core-text/20.1.0) |
| `core_detect` | `1.0.0` | [crates.io](https://crates.io/crates/core_detect/1.0.0) |
| `core_maths` | `0.1.1` | [crates.io](https://crates.io/crates/core_maths/0.1.1) |
| `cpubits` | `0.1.1` | [crates.io](https://crates.io/crates/cpubits/0.1.1) |
| `cpufeatures` | `0.2.17` | [crates.io](https://crates.io/crates/cpufeatures/0.2.17) |
| `cpufeatures` | `0.3.1` | [crates.io](https://crates.io/crates/cpufeatures/0.3.1) |
| `crc32fast` | `1.5.6` | [crates.io](https://crates.io/crates/crc32fast/1.5.6) |
| `crossbeam-channel` | `0.5.17` | [crates.io](https://crates.io/crates/crossbeam-channel/0.5.17) |
| `crossbeam-deque` | `0.8.8` | [crates.io](https://crates.io/crates/crossbeam-deque/0.8.8) |
| `crossbeam-epoch` | `0.9.21` | [crates.io](https://crates.io/crates/crossbeam-epoch/0.9.21) |
| `crossbeam-utils` | `0.8.23` | [crates.io](https://crates.io/crates/crossbeam-utils/0.8.23) |
| `crunchy` | `0.2.4` | [crates.io](https://crates.io/crates/crunchy/0.2.4) |
| `crypto-bigint` | `0.7.11` | [crates.io](https://crates.io/crates/crypto-bigint/0.7.11) |
| `crypto-common` | `0.1.7` | [crates.io](https://crates.io/crates/crypto-common/0.1.7) |
| `crypto-common` | `0.2.2` | [crates.io](https://crates.io/crates/crypto-common/0.2.2) |
| `crypto-primes` | `0.7.2` | [crates.io](https://crates.io/crates/crypto-primes/0.7.2) |
| `cshake` | `0.2.1` | [crates.io](https://crates.io/crates/cshake/0.2.1) |
| `cssparser` | `0.38.0` | [crates.io](https://crates.io/crates/cssparser/0.38.0) |
| `cssparser-macros` | `0.7.1` | [crates.io](https://crates.io/crates/cssparser-macros/0.7.1) |
| `ctr` | `0.10.1` | [crates.io](https://crates.io/crates/ctr/0.10.1) |
| `ctutils` | `0.4.8` | [crates.io](https://crates.io/crates/ctutils/0.4.8) |
| `cursor-icon` | `1.2.0` | [crates.io](https://crates.io/crates/cursor-icon/1.2.0) |
| `curve25519-dalek` | `5.1.0` | [crates.io](https://crates.io/crates/curve25519-dalek/5.1.0) |
| `curve25519-dalek-derive` | `0.1.1` | [crates.io](https://crates.io/crates/curve25519-dalek-derive/0.1.1) |
| `darling` | `0.20.11` | [crates.io](https://crates.io/crates/darling/0.20.11) |
| `darling` | `0.24.1` | [crates.io](https://crates.io/crates/darling/0.24.1) |
| `darling_core` | `0.20.11` | [crates.io](https://crates.io/crates/darling_core/0.20.11) |
| `darling_core` | `0.24.1` | [crates.io](https://crates.io/crates/darling_core/0.24.1) |
| `darling_macro` | `0.20.11` | [crates.io](https://crates.io/crates/darling_macro/0.20.11) |
| `darling_macro` | `0.24.1` | [crates.io](https://crates.io/crates/darling_macro/0.24.1) |
| `data-encoding` | `2.11.1` | [crates.io](https://crates.io/crates/data-encoding/2.11.1) |
| `data-url` | `0.3.2` | [crates.io](https://crates.io/crates/data-url/0.3.2) |
| `dbl` | `0.5.0` | [crates.io](https://crates.io/crates/dbl/0.5.0) |
| `der` | `0.8.3` | [crates.io](https://crates.io/crates/der/0.8.3) |
| `deranged` | `0.5.9` | [crates.io](https://crates.io/crates/deranged/0.5.9) |
| `derive_more` | `2.1.1` | [crates.io](https://crates.io/crates/derive_more/2.1.1) |
| `derive_more-impl` | `2.1.1` | [crates.io](https://crates.io/crates/derive_more-impl/2.1.1) |
| `digest` | `0.10.7` | [crates.io](https://crates.io/crates/digest/0.10.7) |
| `digest` | `0.11.3` | [crates.io](https://crates.io/crates/digest/0.11.3) |
| `diplomat` | `0.14.0` | [crates.io](https://crates.io/crates/diplomat/0.14.0) |
| `diplomat-runtime` | `0.14.0` | [crates.io](https://crates.io/crates/diplomat-runtime/0.14.0) |
| `diplomat_core` | `0.14.0` | [crates.io](https://crates.io/crates/diplomat_core/0.14.0) |
| `dispatch` | `0.2.0` | [crates.io](https://crates.io/crates/dispatch/0.2.0) |
| `dispatch2` | `0.3.1` | [crates.io](https://crates.io/crates/dispatch2/0.3.1) |
| `displaydoc` | `0.2.7` | [crates.io](https://crates.io/crates/displaydoc/0.2.7) |
| `dlib` | `0.5.3` | [crates.io](https://crates.io/crates/dlib/0.5.3) |
| `downcast-rs` | `1.2.1` | [crates.io](https://crates.io/crates/downcast-rs/1.2.1) |
| `dpi` | `0.1.2` | [crates.io](https://crates.io/crates/dpi/0.1.2) |
| `dtoa` | `1.0.11` | [crates.io](https://crates.io/crates/dtoa/1.0.11) |
| `dtoa-short` | `0.3.5` | [crates.io](https://crates.io/crates/dtoa-short/0.3.5) |
| `dunce` | `1.0.5` | [crates.io](https://crates.io/crates/dunce/1.0.5) |
| `dwrote` | `0.11.5` | [crates.io](https://crates.io/crates/dwrote/0.11.5) |
| `dyn-clone` | `1.0.20` | [crates.io](https://crates.io/crates/dyn-clone/1.0.20) |
| `ecdsa` | `0.17.0` | [crates.io](https://crates.io/crates/ecdsa/0.17.0) |
| `ecolor` | `0.38.0` | [crates.io](https://crates.io/crates/ecolor/0.38.0) |
| `ed25519` | `3.0.0` | [crates.io](https://crates.io/crates/ed25519/3.0.0) |
| `ed25519-dalek` | `3.0.0` | [crates.io](https://crates.io/crates/ed25519-dalek/3.0.0) |
| `ed448` | `0.5.0` | [crates.io](https://crates.io/crates/ed448/0.5.0) |
| `ed448-goldilocks` | `0.14.0-pre.15` | [crates.io](https://crates.io/crates/ed448-goldilocks/0.14.0-pre.15) |
| `egui` | `0.38.0` | [crates.io](https://crates.io/crates/egui/0.38.0) |
| `egui-winit` | `0.38.0` | [crates.io](https://crates.io/crates/egui-winit/0.38.0) |
| `egui_glow` | `0.38.0` | [crates.io](https://crates.io/crates/egui_glow/0.38.0) |
| `either` | `1.19.0` | [crates.io](https://crates.io/crates/either/1.19.0) |
| `elliptic-curve` | `0.14.3` | [crates.io](https://crates.io/crates/elliptic-curve/0.14.3) |
| `emath` | `0.38.0` | [crates.io](https://crates.io/crates/emath/0.38.0) |
| `embedded-io` | `0.4.0` | [crates.io](https://crates.io/crates/embedded-io/0.4.0) |
| `embedded-io` | `0.6.1` | [crates.io](https://crates.io/crates/embedded-io/0.6.1) |
| `encoding_c` | `0.9.8` | [crates.io](https://crates.io/crates/encoding_c/0.9.8) |
| `encoding_c_mem` | `0.2.6` | [crates.io](https://crates.io/crates/encoding_c_mem/0.2.6) |
| `encoding_rs` | `0.8.44` | [crates.io](https://crates.io/crates/encoding_rs/0.8.44) |
| `enumn` | `0.1.14` | [crates.io](https://crates.io/crates/enumn/0.1.14) |
| `env_filter` | `2.1.0` | [crates.io](https://crates.io/crates/env_filter/2.1.0) |
| `env_logger` | `0.11.12` | [crates.io](https://crates.io/crates/env_logger/0.11.12) |
| `epaint` | `0.38.0` | [crates.io](https://crates.io/crates/epaint/0.38.0) |
| `epaint_default_fonts` | `0.38.0` | [crates.io](https://crates.io/crates/epaint_default_fonts/0.38.0) |
| `equator` | `0.4.2` | [crates.io](https://crates.io/crates/equator/0.4.2) |
| `equator-macro` | `0.4.2` | [crates.io](https://crates.io/crates/equator-macro/0.4.2) |
| `equivalent` | `1.0.3` | [crates.io](https://crates.io/crates/equivalent/1.0.3) |
| `errno` | `0.3.15` | [crates.io](https://crates.io/crates/errno/0.3.15) |
| `error-code` | `3.4.0` | [crates.io](https://crates.io/crates/error-code/3.4.0) |
| `etagere` | `0.2.15` | [crates.io](https://crates.io/crates/etagere/0.2.15) |
| `euclid` | `0.22.14` | [crates.io](https://crates.io/crates/euclid/0.22.14) |
| `exr` | `1.74.3` | [crates.io](https://crates.io/crates/exr/1.74.3) |
| `fallible-iterator` | `0.3.0` | [crates.io](https://crates.io/crates/fallible-iterator/0.3.0) |
| `fallible-streaming-iterator` | `0.1.9` | [crates.io](https://crates.io/crates/fallible-streaming-iterator/0.1.9) |
| `fastrand` | `2.5.0` | [crates.io](https://crates.io/crates/fastrand/2.5.0) |
| `fax` | `0.2.7` | [crates.io](https://crates.io/crates/fax/0.2.7) |
| `fdeflate` | `0.3.7` | [crates.io](https://crates.io/crates/fdeflate/0.3.7) |
| `fearless_simd` | `0.4.1` | [crates.io](https://crates.io/crates/fearless_simd/0.4.1) |
| `fearless_simd` | `1.3.0` | [crates.io](https://crates.io/crates/fearless_simd/1.3.0) |
| `fearless_simd_macros` | `0.1.0` | [crates.io](https://crates.io/crates/fearless_simd_macros/0.1.0) |
| `ff` | `0.14.0` | [crates.io](https://crates.io/crates/ff/0.14.0) |
| `fft-convolver` | `0.4.0` | [crates.io](https://crates.io/crates/fft-convolver/0.4.0) |
| `fiat-crypto` | `0.3.0` | [crates.io](https://crates.io/crates/fiat-crypto/0.3.0) |
| `filetime` | `0.2.30` | [crates.io](https://crates.io/crates/filetime/0.2.30) |
| `find-msvc-tools` | `0.1.17` | [crates.io](https://crates.io/crates/find-msvc-tools/0.1.17) |
| `fixed_decimal` | `0.7.3` | [crates.io](https://crates.io/crates/fixed_decimal/0.7.3) |
| `fixedbitset` | `0.5.9` | [crates.io](https://crates.io/crates/fixedbitset/0.5.9) |
| `flate2` | `1.1.11` | [crates.io](https://crates.io/crates/flate2/1.1.11) |
| `float-cmp` | `0.9.0` | [crates.io](https://crates.io/crates/float-cmp/0.9.0) |
| `fnv` | `1.0.7` | [crates.io](https://crates.io/crates/fnv/1.0.7) |
| `foldhash` | `0.1.5` | [crates.io](https://crates.io/crates/foldhash/0.1.5) |
| `foldhash` | `0.2.0` | [crates.io](https://crates.io/crates/foldhash/0.2.0) |
| `font-types` | `0.12.7` | [crates.io](https://crates.io/crates/font-types/0.12.7) |
| `fontconfig-parser` | `0.5.8` | [crates.io](https://crates.io/crates/fontconfig-parser/0.5.8) |
| `fontdb` | `0.24.0` | [crates.io](https://crates.io/crates/fontdb/0.24.0) |
| `fontsan` | `0.7.0` | [crates.io](https://crates.io/crates/fontsan/0.7.0) |
| `foreign-types` | `0.5.0` | [crates.io](https://crates.io/crates/foreign-types/0.5.0) |
| `foreign-types-macros` | `0.2.4` | [crates.io](https://crates.io/crates/foreign-types-macros/0.2.4) |
| `foreign-types-shared` | `0.3.1` | [crates.io](https://crates.io/crates/foreign-types-shared/0.3.1) |
| `form_urlencoded` | `1.2.3` | [crates.io](https://crates.io/crates/form_urlencoded/1.2.3) |
| `freetype` | `0.8.0` | [crates.io](https://crates.io/crates/freetype/0.8.0) |
| `freetype-sys` | `0.23.0` | [crates.io](https://crates.io/crates/freetype-sys/0.23.0) |
| `fs_extra` | `1.3.0` | [crates.io](https://crates.io/crates/fs_extra/1.3.0) |
| `fst` | `0.4.7` | [crates.io](https://crates.io/crates/fst/0.4.7) |
| `futures` | `0.3.34` | [crates.io](https://crates.io/crates/futures/0.3.34) |
| `futures-channel` | `0.3.34` | [crates.io](https://crates.io/crates/futures-channel/0.3.34) |
| `futures-core` | `0.3.34` | [crates.io](https://crates.io/crates/futures-core/0.3.34) |
| `futures-io` | `0.3.34` | [crates.io](https://crates.io/crates/futures-io/0.3.34) |
| `futures-sink` | `0.3.34` | [crates.io](https://crates.io/crates/futures-sink/0.3.34) |
| `futures-task` | `0.3.34` | [crates.io](https://crates.io/crates/futures-task/0.3.34) |
| `futures-util` | `0.3.34` | [crates.io](https://crates.io/crates/futures-util/0.3.34) |
| `gaol` | `0.2.1` | [crates.io](https://crates.io/crates/gaol/0.2.1) |
| `generic-array` | `0.14.7` | [crates.io](https://crates.io/crates/generic-array/0.14.7) |
| `gethostname` | `1.1.0` | [crates.io](https://crates.io/crates/gethostname/1.1.0) |
| `getrandom` | `0.2.17` | [crates.io](https://crates.io/crates/getrandom/0.2.17) |
| `getrandom` | `0.3.4` | [crates.io](https://crates.io/crates/getrandom/0.3.4) |
| `getrandom` | `0.4.3` | [crates.io](https://crates.io/crates/getrandom/0.4.3) |
| `ghash` | `0.6.0` | [crates.io](https://crates.io/crates/ghash/0.6.0) |
| `gif` | `0.14.2` | [crates.io](https://crates.io/crates/gif/0.14.2) |
| `gimli` | `0.34.0` | [crates.io](https://crates.io/crates/gimli/0.34.0) |
| `gl_generator` | `0.14.0` | [crates.io](https://crates.io/crates/gl_generator/0.14.0) |
| `gleam` | `0.15.1` | [crates.io](https://crates.io/crates/gleam/0.15.1) |
| `glifo` | `0.3.0` | [crates.io](https://crates.io/crates/glifo/0.3.0) |
| `glifo` | `0.5.0` | [crates.io](https://crates.io/crates/glifo/0.5.0) |
| `glob` | `0.3.4` | [crates.io](https://crates.io/crates/glob/0.3.4) |
| `glow` | `0.17.0` | [crates.io](https://crates.io/crates/glow/0.17.0) |
| `glslopt` | `0.1.14` | [crates.io](https://crates.io/crates/glslopt/0.1.14) |
| `group` | `0.14.0` | [crates.io](https://crates.io/crates/group/0.14.0) |
| `guillotiere` | `0.7.0` | [crates.io](https://crates.io/crates/guillotiere/0.7.0) |
| `h2` | `0.4.21` | [crates.io](https://crates.io/crates/h2/0.4.21) |
| `half` | `2.7.1` | [crates.io](https://crates.io/crates/half/2.7.1) |
| `harfrust` | `0.15.0` | [crates.io](https://crates.io/crates/harfrust/0.15.0) |
| `hash2curve` | `0.14.0` | [crates.io](https://crates.io/crates/hash2curve/0.14.0) |
| `hashbrown` | `0.12.3` | [crates.io](https://crates.io/crates/hashbrown/0.12.3) |
| `hashbrown` | `0.15.5` | [crates.io](https://crates.io/crates/hashbrown/0.15.5) |
| `hashbrown` | `0.16.1` | [crates.io](https://crates.io/crates/hashbrown/0.16.1) |
| `hashbrown` | `0.17.2` | [crates.io](https://crates.io/crates/hashbrown/0.17.2) |
| `hashlink` | `0.11.1` | [crates.io](https://crates.io/crates/hashlink/0.11.1) |
| `headers` | `0.4.2` | [crates.io](https://crates.io/crates/headers/0.4.2) |
| `headers-core` | `0.3.0` | [crates.io](https://crates.io/crates/headers-core/0.3.0) |
| `heck` | `0.4.1` | [crates.io](https://crates.io/crates/heck/0.4.1) |
| `heck` | `0.5.0` | [crates.io](https://crates.io/crates/heck/0.5.0) |
| `hermit-abi` | `0.5.3` | [crates.io](https://crates.io/crates/hermit-abi/0.5.3) |
| `hex` | `0.4.3` | [crates.io](https://crates.io/crates/hex/0.4.3) |
| `hkdf` | `0.13.0` | [crates.io](https://crates.io/crates/hkdf/0.13.0) |
| `hmac` | `0.13.0` | [crates.io](https://crates.io/crates/hmac/0.13.0) |
| `html5ever` | `0.40.1` | [crates.io](https://crates.io/crates/html5ever/0.40.1) |
| `http` | `1.6.0` | [crates.io](https://crates.io/crates/http/1.6.0) |
| `http-body` | `1.1.0` | [crates.io](https://crates.io/crates/http-body/1.1.0) |
| `http-body-util` | `0.1.5` | [crates.io](https://crates.io/crates/http-body-util/0.1.5) |
| `httparse` | `1.10.1` | [crates.io](https://crates.io/crates/httparse/1.10.1) |
| `httpdate` | `1.0.3` | [crates.io](https://crates.io/crates/httpdate/1.0.3) |
| `hybrid-array` | `0.4.15` | [crates.io](https://crates.io/crates/hybrid-array/0.4.15) |
| `hyper` | `1.13.0` | [crates.io](https://crates.io/crates/hyper/1.13.0) |
| `hyper-rustls` | `0.27.10` | [crates.io](https://crates.io/crates/hyper-rustls/0.27.10) |
| `hyper-util` | `0.1.21` | [crates.io](https://crates.io/crates/hyper-util/0.1.21) |
| `iana-time-zone` | `0.1.65` | [crates.io](https://crates.io/crates/iana-time-zone/0.1.65) |
| `iana-time-zone-haiku` | `0.1.2` | [crates.io](https://crates.io/crates/iana-time-zone-haiku/0.1.2) |
| `icu_calendar` | `2.1.1` | [crates.io](https://crates.io/crates/icu_calendar/2.1.1) |
| `icu_calendar_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_calendar_data/2.1.1) |
| `icu_capi` | `2.1.2` | [crates.io](https://crates.io/crates/icu_capi/2.1.2) |
| `icu_casemap` | `2.1.1` | [crates.io](https://crates.io/crates/icu_casemap/2.1.1) |
| `icu_casemap_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_casemap_data/2.1.1) |
| `icu_collator` | `2.1.2` | [crates.io](https://crates.io/crates/icu_collator/2.1.2) |
| `icu_collator_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_collator_data/2.1.1) |
| `icu_collections` | `2.1.1` | [crates.io](https://crates.io/crates/icu_collections/2.1.1) |
| `icu_datetime` | `2.1.1` | [crates.io](https://crates.io/crates/icu_datetime/2.1.1) |
| `icu_datetime_data` | `2.1.2` | [crates.io](https://crates.io/crates/icu_datetime_data/2.1.2) |
| `icu_decimal` | `2.1.1` | [crates.io](https://crates.io/crates/icu_decimal/2.1.1) |
| `icu_decimal_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_decimal_data/2.1.1) |
| `icu_experimental` | `0.4.0` | [crates.io](https://crates.io/crates/icu_experimental/0.4.0) |
| `icu_experimental_data` | `0.4.1` | [crates.io](https://crates.io/crates/icu_experimental_data/0.4.1) |
| `icu_list` | `2.1.1` | [crates.io](https://crates.io/crates/icu_list/2.1.1) |
| `icu_list_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_list_data/2.1.1) |
| `icu_locale` | `2.1.1` | [crates.io](https://crates.io/crates/icu_locale/2.1.1) |
| `icu_locale_core` | `2.4.0` | [crates.io](https://crates.io/crates/icu_locale_core/2.4.0) |
| `icu_locale_data` | `2.1.2` | [crates.io](https://crates.io/crates/icu_locale_data/2.1.2) |
| `icu_normalizer` | `2.1.1` | [crates.io](https://crates.io/crates/icu_normalizer/2.1.1) |
| `icu_normalizer_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_normalizer_data/2.1.1) |
| `icu_pattern` | `0.4.2` | [crates.io](https://crates.io/crates/icu_pattern/0.4.2) |
| `icu_plurals` | `2.1.1` | [crates.io](https://crates.io/crates/icu_plurals/2.1.1) |
| `icu_plurals_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_plurals_data/2.1.1) |
| `icu_properties` | `2.1.2` | [crates.io](https://crates.io/crates/icu_properties/2.1.2) |
| `icu_properties_data` | `2.1.2` | [crates.io](https://crates.io/crates/icu_properties_data/2.1.2) |
| `icu_provider` | `2.4.0` | [crates.io](https://crates.io/crates/icu_provider/2.4.0) |
| `icu_provider_adapters` | `2.1.1` | [crates.io](https://crates.io/crates/icu_provider_adapters/2.1.1) |
| `icu_segmenter` | `2.1.2` | [crates.io](https://crates.io/crates/icu_segmenter/2.1.2) |
| `icu_segmenter_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_segmenter_data/2.1.1) |
| `icu_time` | `2.1.1` | [crates.io](https://crates.io/crates/icu_time/2.1.1) |
| `icu_time_data` | `2.1.1` | [crates.io](https://crates.io/crates/icu_time_data/2.1.1) |
| `ident_case` | `1.0.1` | [crates.io](https://crates.io/crates/ident_case/1.0.1) |
| `idna` | `1.1.0` | [crates.io](https://crates.io/crates/idna/1.1.0) |
| `idna_adapter` | `1.2.1` | [crates.io](https://crates.io/crates/idna_adapter/1.2.1) |
| `image` | `0.25.10` | [crates.io](https://crates.io/crates/image/0.25.10) |
| `image-webp` | `0.2.5` | [crates.io](https://crates.io/crates/image-webp/0.2.5) |
| `imagesize` | `0.15.0` | [crates.io](https://crates.io/crates/imagesize/0.15.0) |
| `imgref` | `1.12.3` | [crates.io](https://crates.io/crates/imgref/1.12.3) |
| `imsz` | `0.4.1` | [crates.io](https://crates.io/crates/imsz/0.4.1) |
| `indexmap` | `1.9.3` | [crates.io](https://crates.io/crates/indexmap/1.9.3) |
| `indexmap` | `2.14.2` | [crates.io](https://crates.io/crates/indexmap/2.14.2) |
| `inout` | `0.2.6` | [crates.io](https://crates.io/crates/inout/0.2.6) |
| `interpolate_name` | `0.2.4` | [crates.io](https://crates.io/crates/interpolate_name/0.2.4) |
| `inventory` | `0.3.25` | [crates.io](https://crates.io/crates/inventory/0.3.25) |
| `ipc-channel` | `0.23.2` | [crates.io](https://crates.io/crates/ipc-channel/0.23.2) |
| `ipnet` | `2.12.3` | [crates.io](https://crates.io/crates/ipnet/2.12.3) |
| `is_terminal_polyfill` | `1.70.2` | [crates.io](https://crates.io/crates/is_terminal_polyfill/1.70.2) |
| `itertools` | `0.13.0` | [crates.io](https://crates.io/crates/itertools/0.13.0) |
| `itertools` | `0.14.0` | [crates.io](https://crates.io/crates/itertools/0.14.0) |
| `itertools` | `0.15.0` | [crates.io](https://crates.io/crates/itertools/0.15.0) |
| `itoa` | `1.0.19` | [crates.io](https://crates.io/crates/itoa/1.0.19) |
| `ixdtf` | `0.6.7` | [crates.io](https://crates.io/crates/ixdtf/0.6.7) |
| `jiff` | `0.2.46` | [crates.io](https://crates.io/crates/jiff/0.2.46) |
| `jiff` | `1.1.0` | [crates.io](https://crates.io/crates/jiff/1.1.0) |
| `jiff-core` | `0.1.8` | [crates.io](https://crates.io/crates/jiff-core/0.1.8) |
| `jiff-core` | `1.1.0` | [crates.io](https://crates.io/crates/jiff-core/1.1.0) |
| `jiff-static` | `0.2.46` | [crates.io](https://crates.io/crates/jiff-static/0.2.46) |
| `jiff-static` | `1.1.0` | [crates.io](https://crates.io/crates/jiff-static/1.1.0) |
| `jiff-tzdb` | `0.1.10` | [crates.io](https://crates.io/crates/jiff-tzdb/0.1.10) |
| `jiff-tzdb` | `1.0.0` | [crates.io](https://crates.io/crates/jiff-tzdb/1.0.0) |
| `jiff-tzdb-platform` | `0.1.3` | [crates.io](https://crates.io/crates/jiff-tzdb-platform/0.1.3) |
| `jiff-tzdb-platform` | `1.0.0` | [crates.io](https://crates.io/crates/jiff-tzdb-platform/1.0.0) |
| `jni` | `0.22.4` | [crates.io](https://crates.io/crates/jni/0.22.4) |
| `jni-macros` | `0.22.4` | [crates.io](https://crates.io/crates/jni-macros/0.22.4) |
| `jni-sys` | `0.3.1` | [crates.io](https://crates.io/crates/jni-sys/0.3.1) |
| `jni-sys` | `0.4.1` | [crates.io](https://crates.io/crates/jni-sys/0.4.1) |
| `jni-sys-macros` | `0.4.1` | [crates.io](https://crates.io/crates/jni-sys-macros/0.4.1) |
| `jobserver` | `0.1.35` | [crates.io](https://crates.io/crates/jobserver/0.1.35) |
| `js-sys` | `0.3.107` | [crates.io](https://crates.io/crates/js-sys/0.3.107) |
| `k12` | `0.5.1` | [crates.io](https://crates.io/crates/k12/0.5.1) |
| `keccak` | `0.2.2` | [crates.io](https://crates.io/crates/keccak/0.2.2) |
| `kem` | `0.3.0` | [crates.io](https://crates.io/crates/kem/0.3.0) |
| `keyboard-types` | `0.8.3` | [crates.io](https://crates.io/crates/keyboard-types/0.8.3) |
| `khronos_api` | `3.1.0` | [crates.io](https://crates.io/crates/khronos_api/3.1.0) |
| `kurbo` | `0.13.1` | [crates.io](https://crates.io/crates/kurbo/0.13.1) |
| `lazy_static` | `1.5.1` | [crates.io](https://crates.io/crates/lazy_static/1.5.1) |
| `lebe` | `0.5.3` | [crates.io](https://crates.io/crates/lebe/0.5.3) |
| `libc` | `0.2.191` | [crates.io](https://crates.io/crates/libc/0.2.191) |
| `libfuzzer-sys` | `0.4.13` | [crates.io](https://crates.io/crates/libfuzzer-sys/0.4.13) |
| `libloading` | `0.8.9` | [crates.io](https://crates.io/crates/libloading/0.8.9) |
| `libm` | `0.2.16` | [crates.io](https://crates.io/crates/libm/0.2.16) |
| `libredox` | `0.1.25` | [crates.io](https://crates.io/crates/libredox/0.1.25) |
| `libsqlite3-sys` | `0.36.0` | [crates.io](https://crates.io/crates/libsqlite3-sys/0.36.0) |
| `libz-sys` | `1.1.33` | [crates.io](https://crates.io/crates/libz-sys/1.1.33) |
| `linebender_resource_handle` | `0.1.1` | [crates.io](https://crates.io/crates/linebender_resource_handle/0.1.1) |
| `linux-raw-sys` | `0.12.1` | [crates.io](https://crates.io/crates/linux-raw-sys/0.12.1) |
| `linux-raw-sys` | `0.4.15` | [crates.io](https://crates.io/crates/linux-raw-sys/0.4.15) |
| `litemap` | `0.8.3` | [crates.io](https://crates.io/crates/litemap/0.8.3) |
| `lock_api` | `0.4.14` | [crates.io](https://crates.io/crates/lock_api/0.4.14) |
| `log` | `0.4.35` | [crates.io](https://crates.io/crates/log/0.4.35) |
| `loop9` | `0.1.5` | [crates.io](https://crates.io/crates/loop9/0.1.5) |
| `mach2` | `0.7.0` | [crates.io](https://crates.io/crates/mach2/0.7.0) |
| `malloc_buf` | `0.0.6` | [crates.io](https://crates.io/crates/malloc_buf/0.0.6) |
| `malloc_size_of_derive` | `0.1.3` | [crates.io](https://crates.io/crates/malloc_size_of_derive/0.1.3) |
| `markup5ever` | `0.40.0` | [crates.io](https://crates.io/crates/markup5ever/0.40.0) |
| `maybe-rayon` | `0.1.1` | [crates.io](https://crates.io/crates/maybe-rayon/0.1.1) |
| `memchr` | `2.8.3` | [crates.io](https://crates.io/crates/memchr/2.8.3) |
| `memmap2` | `0.9.12` | [crates.io](https://crates.io/crates/memmap2/0.9.12) |
| `mime` | `0.3.18` | [crates.io](https://crates.io/crates/mime/0.3.18) |
| `mime_guess` | `2.0.5` | [crates.io](https://crates.io/crates/mime_guess/2.0.5) |
| `minimal-lexical` | `0.2.1` | [crates.io](https://crates.io/crates/minimal-lexical/0.2.1) |
| `miniz_oxide` | `0.8.9` | [crates.io](https://crates.io/crates/miniz_oxide/0.8.9) |
| `miniz_oxide` | `0.9.1` | [crates.io](https://crates.io/crates/miniz_oxide/0.9.1) |
| `mio` | `1.2.5` | [crates.io](https://crates.io/crates/mio/1.2.5) |
| `ml-dsa` | `0.1.2` | [crates.io](https://crates.io/crates/ml-dsa/0.1.2) |
| `ml-kem` | `0.3.4` | [crates.io](https://crates.io/crates/ml-kem/0.3.4) |
| `module-lattice` | `0.2.4` | [crates.io](https://crates.io/crates/module-lattice/0.2.4) |
| `moxcms` | `0.8.1` | [crates.io](https://crates.io/crates/moxcms/0.8.1) |
| `mozangle` | `0.7.1` | [crates.io](https://crates.io/crates/mozangle/0.7.1) |
| `mozjs` | `0.28.0` | [crates.io](https://crates.io/crates/mozjs/0.28.0) |
| `mozjs_collator_glue` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_collator_glue/153.8.0) |
| `mozjs_icu_collator` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_icu_collator/153.8.0) |
| `mozjs_icu_collator_data` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_icu_collator_data/153.8.0) |
| `mozjs_icu_collections` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_icu_collections/153.8.0) |
| `mozjs_icu_normalizer` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_icu_normalizer/153.8.0) |
| `mozjs_icu_normalizer_data` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_icu_normalizer_data/153.8.0) |
| `mozjs_locale_glue` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_locale_glue/153.8.0) |
| `mozjs_normalizer_glue` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_normalizer_glue/153.8.0) |
| `mozjs_properties_glue` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_properties_glue/153.8.0) |
| `mozjs_sys` | `153.8.0-0` | [crates.io](https://crates.io/crates/mozjs_sys/153.8.0-0) |
| `mozjs_unicode_bidi_ffi` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_unicode_bidi_ffi/153.8.0) |
| `mozjs_utf16_iter` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_utf16_iter/153.8.0) |
| `mozjs_utf8_iter` | `153.8.0` | [crates.io](https://crates.io/crates/mozjs_utf8_iter/153.8.0) |
| `multiversion` | `0.8.1` | [crates.io](https://crates.io/crates/multiversion/0.8.1) |
| `multiversion` | `0.9.2` | [crates.io](https://crates.io/crates/multiversion/0.9.2) |
| `multiversion-macros` | `0.8.1` | [crates.io](https://crates.io/crates/multiversion-macros/0.8.1) |
| `multiversion-macros` | `0.9.2` | [crates.io](https://crates.io/crates/multiversion-macros/0.9.2) |
| `multiversion_no_op` | `1.0.0` | [crates.io](https://crates.io/crates/multiversion_no_op/1.0.0) |
| `ndk` | `0.9.0` | [crates.io](https://crates.io/crates/ndk/0.9.0) |
| `ndk-context` | `0.1.1` | [crates.io](https://crates.io/crates/ndk-context/0.1.1) |
| `ndk-sys` | `0.6.0+11769913` | [crates.io](https://crates.io/crates/ndk-sys/0.6.0+11769913) |
| `new_debug_unreachable` | `1.0.6` | [crates.io](https://crates.io/crates/new_debug_unreachable/1.0.6) |
| `no_std_io2` | `0.9.4` | [crates.io](https://crates.io/crates/no_std_io2/0.9.4) |
| `nohash-hasher` | `0.2.0` | [crates.io](https://crates.io/crates/nohash-hasher/0.2.0) |
| `nom` | `7.1.3` | [crates.io](https://crates.io/crates/nom/7.1.3) |
| `nom` | `8.0.0` | [crates.io](https://crates.io/crates/nom/8.0.0) |
| `nom-language` | `0.1.0` | [crates.io](https://crates.io/crates/nom-language/0.1.0) |
| `nom-rfc8288` | `0.4.0` | [crates.io](https://crates.io/crates/nom-rfc8288/0.4.0) |
| `noop_proc_macro` | `0.3.0` | [crates.io](https://crates.io/crates/noop_proc_macro/0.3.0) |
| `num-bigint` | `0.4.8` | [crates.io](https://crates.io/crates/num-bigint/0.4.8) |
| `num-complex` | `0.4.6` | [crates.io](https://crates.io/crates/num-complex/0.4.6) |
| `num-conv` | `0.2.2` | [crates.io](https://crates.io/crates/num-conv/0.2.2) |
| `num-derive` | `0.4.2` | [crates.io](https://crates.io/crates/num-derive/0.4.2) |
| `num-integer` | `0.1.47` | [crates.io](https://crates.io/crates/num-integer/0.1.47) |
| `num-rational` | `0.4.2` | [crates.io](https://crates.io/crates/num-rational/0.4.2) |
| `num-traits` | `0.2.19` | [crates.io](https://crates.io/crates/num-traits/0.2.19) |
| `num_cpus` | `1.17.0` | [crates.io](https://crates.io/crates/num_cpus/1.17.0) |
| `num_enum` | `0.7.6` | [crates.io](https://crates.io/crates/num_enum/0.7.6) |
| `num_enum_derive` | `0.7.6` | [crates.io](https://crates.io/crates/num_enum_derive/0.7.6) |
| `num_threads` | `0.1.8` | [crates.io](https://crates.io/crates/num_threads/0.1.8) |
| `objc` | `0.2.7` | [crates.io](https://crates.io/crates/objc/0.2.7) |
| `objc-sys` | `0.3.5` | [crates.io](https://crates.io/crates/objc-sys/0.3.5) |
| `objc2` | `0.5.3` | [crates.io](https://crates.io/crates/objc2/0.5.3) |
| `objc2` | `0.6.5` | [crates.io](https://crates.io/crates/objc2/0.6.5) |
| `objc2-app-kit` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-app-kit/0.2.2) |
| `objc2-app-kit` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-app-kit/0.3.2) |
| `objc2-cloud-kit` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-cloud-kit/0.2.2) |
| `objc2-contacts` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-contacts/0.2.2) |
| `objc2-core-data` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-core-data/0.2.2) |
| `objc2-core-foundation` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-core-foundation/0.3.2) |
| `objc2-core-graphics` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-core-graphics/0.3.2) |
| `objc2-core-image` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-core-image/0.2.2) |
| `objc2-core-location` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-core-location/0.2.2) |
| `objc2-core-text` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-core-text/0.3.2) |
| `objc2-core-video` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-core-video/0.3.2) |
| `objc2-encode` | `4.1.0` | [crates.io](https://crates.io/crates/objc2-encode/4.1.0) |
| `objc2-foundation` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-foundation/0.2.2) |
| `objc2-foundation` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-foundation/0.3.2) |
| `objc2-io-surface` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-io-surface/0.3.2) |
| `objc2-link-presentation` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-link-presentation/0.2.2) |
| `objc2-metal` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-metal/0.2.2) |
| `objc2-metal` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-metal/0.3.2) |
| `objc2-quartz-core` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-quartz-core/0.2.2) |
| `objc2-quartz-core` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-quartz-core/0.3.2) |
| `objc2-symbols` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-symbols/0.2.2) |
| `objc2-ui-kit` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-ui-kit/0.2.2) |
| `objc2-ui-kit` | `0.3.2` | [crates.io](https://crates.io/crates/objc2-ui-kit/0.3.2) |
| `objc2-uniform-type-identifiers` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-uniform-type-identifiers/0.2.2) |
| `objc2-user-notifications` | `0.2.2` | [crates.io](https://crates.io/crates/objc2-user-notifications/0.2.2) |
| `object` | `0.40.0` | [crates.io](https://crates.io/crates/object/0.40.0) |
| `ocb3` | `0.2.0` | [crates.io](https://crates.io/crates/ocb3/0.2.0) |
| `ohos-deviceinfo` | `0.1.0` | [crates.io](https://crates.io/crates/ohos-deviceinfo/0.1.0) |
| `ohos-deviceinfo-sys` | `0.1.8` | [crates.io](https://crates.io/crates/ohos-deviceinfo-sys/0.1.8) |
| `ohos-media-sys` | `0.1.2` | [crates.io](https://crates.io/crates/ohos-media-sys/0.1.2) |
| `ohos-pasteboard` | `0.1.0` | [crates.io](https://crates.io/crates/ohos-pasteboard/0.1.0) |
| `ohos-pasteboard-sys` | `0.1.6` | [crates.io](https://crates.io/crates/ohos-pasteboard-sys/0.1.6) |
| `ohos-sys-opaque-types` | `0.1.12` | [crates.io](https://crates.io/crates/ohos-sys-opaque-types/0.1.12) |
| `ohos-window-sys` | `0.1.8` | [crates.io](https://crates.io/crates/ohos-window-sys/0.1.8) |
| `once_cell` | `1.21.4` | [crates.io](https://crates.io/crates/once_cell/1.21.4) |
| `once_cell_polyfill` | `1.70.2` | [crates.io](https://crates.io/crates/once_cell_polyfill/1.70.2) |
| `openssl-probe` | `0.2.2` | [crates.io](https://crates.io/crates/openssl-probe/0.2.2) |
| `orbclient` | `0.3.55` | [crates.io](https://crates.io/crates/orbclient/0.3.55) |
| `ordered-channel` | `1.2.0` | [crates.io](https://crates.io/crates/ordered-channel/1.2.0) |
| `os_pipe` | `1.2.4` | [crates.io](https://crates.io/crates/os_pipe/1.2.4) |
| `owned_ttf_parser` | `0.25.1` | [crates.io](https://crates.io/crates/owned_ttf_parser/0.25.1) |
| `p256` | `0.14.0` | [crates.io](https://crates.io/crates/p256/0.14.0) |
| `p384` | `0.14.0` | [crates.io](https://crates.io/crates/p384/0.14.0) |
| `p521` | `0.14.0` | [crates.io](https://crates.io/crates/p521/0.14.0) |
| `parking_lot` | `0.12.5` | [crates.io](https://crates.io/crates/parking_lot/0.12.5) |
| `parking_lot_core` | `0.9.12` | [crates.io](https://crates.io/crates/parking_lot_core/0.9.12) |
| `password-hash` | `0.6.1` | [crates.io](https://crates.io/crates/password-hash/0.6.1) |
| `paste` | `1.0.15` | [crates.io](https://crates.io/crates/paste/1.0.15) |
| `pastey` | `0.1.1` | [crates.io](https://crates.io/crates/pastey/0.1.1) |
| `pbkdf2` | `0.13.0` | [crates.io](https://crates.io/crates/pbkdf2/0.13.0) |
| `peek-poke` | `0.3.0` | [crates.io](https://crates.io/crates/peek-poke/0.3.0) |
| `peek-poke-derive` | `0.3.0` | [crates.io](https://crates.io/crates/peek-poke-derive/0.3.0) |
| `pem-rfc7468` | `1.0.0` | [crates.io](https://crates.io/crates/pem-rfc7468/1.0.0) |
| `peniko` | `0.6.1` | [crates.io](https://crates.io/crates/peniko/0.6.1) |
| `percent-encoding` | `2.3.2` | [crates.io](https://crates.io/crates/percent-encoding/2.3.2) |
| `petgraph` | `0.8.3` | [crates.io](https://crates.io/crates/petgraph/0.8.3) |
| `phc` | `0.6.1` | [crates.io](https://crates.io/crates/phc/0.6.1) |
| `phf` | `0.14.0` | [crates.io](https://crates.io/crates/phf/0.14.0) |
| `phf_codegen` | `0.14.0` | [crates.io](https://crates.io/crates/phf_codegen/0.14.0) |
| `phf_generator` | `0.14.0` | [crates.io](https://crates.io/crates/phf_generator/0.14.0) |
| `phf_macros` | `0.14.0` | [crates.io](https://crates.io/crates/phf_macros/0.14.0) |
| `phf_shared` | `0.14.0` | [crates.io](https://crates.io/crates/phf_shared/0.14.0) |
| `pico-args` | `0.5.0` | [crates.io](https://crates.io/crates/pico-args/0.5.0) |
| `pin-project` | `1.2.0` | [crates.io](https://crates.io/crates/pin-project/1.2.0) |
| `pin-project-internal` | `1.2.0` | [crates.io](https://crates.io/crates/pin-project-internal/1.2.0) |
| `pin-project-lite` | `0.2.19` | [crates.io](https://crates.io/crates/pin-project-lite/0.2.19) |
| `pkcs1` | `0.8.0` | [crates.io](https://crates.io/crates/pkcs1/0.8.0) |
| `pkcs8` | `0.11.0` | [crates.io](https://crates.io/crates/pkcs8/0.11.0) |
| `pkg-config` | `0.3.34` | [crates.io](https://crates.io/crates/pkg-config/0.3.34) |
| `plain` | `0.2.3` | [crates.io](https://crates.io/crates/plain/0.2.3) |
| `plane-split` | `0.18.0` | [crates.io](https://crates.io/crates/plane-split/0.18.0) |
| `png` | `0.18.1` | [crates.io](https://crates.io/crates/png/0.18.1) |
| `polling` | `3.12.0` | [crates.io](https://crates.io/crates/polling/3.12.0) |
| `poly1305` | `0.9.1` | [crates.io](https://crates.io/crates/poly1305/0.9.1) |
| `polycool` | `0.4.0` | [crates.io](https://crates.io/crates/polycool/0.4.0) |
| `polyval` | `0.7.3` | [crates.io](https://crates.io/crates/polyval/0.7.3) |
| `portable-atomic` | `1.15.0` | [crates.io](https://crates.io/crates/portable-atomic/1.15.0) |
| `portable-atomic-util` | `0.2.8` | [crates.io](https://crates.io/crates/portable-atomic-util/0.2.8) |
| `postcard` | `1.2.0` | [crates.io](https://crates.io/crates/postcard/1.2.0) |
| `potential_utf` | `0.1.6` | [crates.io](https://crates.io/crates/potential_utf/0.1.6) |
| `powerfmt` | `0.2.1` | [crates.io](https://crates.io/crates/powerfmt/0.2.1) |
| `ppv-lite86` | `0.2.21` | [crates.io](https://crates.io/crates/ppv-lite86/0.2.21) |
| `precomputed-hash` | `0.1.1` | [crates.io](https://crates.io/crates/precomputed-hash/0.1.1) |
| `prettyplease` | `0.2.37` | [crates.io](https://crates.io/crates/prettyplease/0.2.37) |
| `primal-check` | `0.3.4` | [crates.io](https://crates.io/crates/primal-check/0.3.4) |
| `primefield` | `0.14.0` | [crates.io](https://crates.io/crates/primefield/0.14.0) |
| `primeorder` | `0.14.0` | [crates.io](https://crates.io/crates/primeorder/0.14.0) |
| `proc-macro-crate` | `3.5.0` | [crates.io](https://crates.io/crates/proc-macro-crate/3.5.0) |
| `proc-macro2` | `1.0.107` | [crates.io](https://crates.io/crates/proc-macro2/1.0.107) |
| `profiling` | `1.0.18` | [crates.io](https://crates.io/crates/profiling/1.0.18) |
| `profiling-procmacros` | `1.0.18` | [crates.io](https://crates.io/crates/profiling-procmacros/1.0.18) |
| `pxfm` | `0.1.30` | [crates.io](https://crates.io/crates/pxfm/0.1.30) |
| `quick-error` | `2.0.1` | [crates.io](https://crates.io/crates/quick-error/2.0.1) |
| `quick-xml` | `0.41.0` | [crates.io](https://crates.io/crates/quick-xml/0.41.0) |
| `quick_cache` | `0.7.0` | [crates.io](https://crates.io/crates/quick_cache/0.7.0) |
| `quote` | `1.0.47` | [crates.io](https://crates.io/crates/quote/1.0.47) |
| `r-efi` | `5.3.0` | [crates.io](https://crates.io/crates/r-efi/5.3.0) |
| `r-efi` | `6.0.0` | [crates.io](https://crates.io/crates/r-efi/6.0.0) |
| `rand` | `0.10.4` | [crates.io](https://crates.io/crates/rand/0.10.4) |
| `rand` | `0.8.8` | [crates.io](https://crates.io/crates/rand/0.8.8) |
| `rand` | `0.9.5` | [crates.io](https://crates.io/crates/rand/0.9.5) |
| `rand_chacha` | `0.9.0` | [crates.io](https://crates.io/crates/rand_chacha/0.9.0) |
| `rand_core` | `0.10.1` | [crates.io](https://crates.io/crates/rand_core/0.10.1) |
| `rand_core` | `0.6.4` | [crates.io](https://crates.io/crates/rand_core/0.6.4) |
| `rand_core` | `0.9.5` | [crates.io](https://crates.io/crates/rand_core/0.9.5) |
| `rav1e` | `0.8.1` | [crates.io](https://crates.io/crates/rav1e/0.8.1) |
| `ravif` | `0.13.0` | [crates.io](https://crates.io/crates/ravif/0.13.0) |
| `raw-window-handle` | `0.6.2` | [crates.io](https://crates.io/crates/raw-window-handle/0.6.2) |
| `rayon` | `1.12.0` | [crates.io](https://crates.io/crates/rayon/1.12.0) |
| `rayon-core` | `1.13.0` | [crates.io](https://crates.io/crates/rayon-core/1.13.0) |
| `read-fonts` | `0.41.0` | [crates.io](https://crates.io/crates/read-fonts/0.41.0) |
| `read-fonts` | `0.46.0` | [crates.io](https://crates.io/crates/read-fonts/0.46.0) |
| `realfft` | `3.5.1` | [crates.io](https://crates.io/crates/realfft/3.5.1) |
| `redox_syscall` | `0.4.1` | [crates.io](https://crates.io/crates/redox_syscall/0.4.1) |
| `redox_syscall` | `0.5.18` | [crates.io](https://crates.io/crates/redox_syscall/0.5.18) |
| `redox_syscall` | `0.9.5` | [crates.io](https://crates.io/crates/redox_syscall/0.9.5) |
| `ref-cast` | `1.0.27` | [crates.io](https://crates.io/crates/ref-cast/1.0.27) |
| `ref-cast-impl` | `1.0.27` | [crates.io](https://crates.io/crates/ref-cast-impl/1.0.27) |
| `regex` | `1.13.2` | [crates.io](https://crates.io/crates/regex/1.13.2) |
| `regex-automata` | `0.4.19` | [crates.io](https://crates.io/crates/regex-automata/0.4.19) |
| `regex-syntax` | `0.8.12` | [crates.io](https://crates.io/crates/regex-syntax/0.8.12) |
| `resvg` | `0.50.0` | [crates.io](https://crates.io/crates/resvg/0.50.0) |
| `rfc6979` | `0.6.0` | [crates.io](https://crates.io/crates/rfc6979/0.6.0) |
| `rgb` | `0.8.53` | [crates.io](https://crates.io/crates/rgb/0.8.53) |
| `ring` | `0.17.14` | [crates.io](https://crates.io/crates/ring/0.17.14) |
| `roxmltree` | `0.20.0` | [crates.io](https://crates.io/crates/roxmltree/0.20.0) |
| `roxmltree` | `0.21.2` | [crates.io](https://crates.io/crates/roxmltree/0.21.2) |
| `rsa` | `0.10.0` | [crates.io](https://crates.io/crates/rsa/0.10.0) |
| `rsqlite-vfs` | `0.1.1` | [crates.io](https://crates.io/crates/rsqlite-vfs/0.1.1) |
| `rtsan-standalone` | `0.3.0` | [crates.io](https://crates.io/crates/rtsan-standalone/0.3.0) |
| `rtsan-standalone-macros` | `0.3.0` | [crates.io](https://crates.io/crates/rtsan-standalone-macros/0.3.0) |
| `rtsan-standalone-sys` | `0.3.0` | [crates.io](https://crates.io/crates/rtsan-standalone-sys/0.3.0) |
| `rusqlite` | `0.38.0` | [crates.io](https://crates.io/crates/rusqlite/0.38.0) |
| `rustc-demangle` | `0.1.28` | [crates.io](https://crates.io/crates/rustc-demangle/0.1.28) |
| `rustc-hash` | `2.1.4` | [crates.io](https://crates.io/crates/rustc-hash/2.1.4) |
| `rustc_version` | `0.4.1` | [crates.io](https://crates.io/crates/rustc_version/0.4.1) |
| `rustfft` | `6.4.1` | [crates.io](https://crates.io/crates/rustfft/6.4.1) |
| `rustix` | `0.38.44` | [crates.io](https://crates.io/crates/rustix/0.38.44) |
| `rustix` | `1.1.6` | [crates.io](https://crates.io/crates/rustix/1.1.6) |
| `rustls` | `0.23.48` | [crates.io](https://crates.io/crates/rustls/0.23.48) |
| `rustls-native-certs` | `0.8.5` | [crates.io](https://crates.io/crates/rustls-native-certs/0.8.5) |
| `rustls-pki-types` | `1.16.0` | [crates.io](https://crates.io/crates/rustls-pki-types/1.16.0) |
| `rustls-platform-verifier` | `0.7.1` | [crates.io](https://crates.io/crates/rustls-platform-verifier/0.7.1) |
| `rustls-platform-verifier-android` | `0.2.0` | [crates.io](https://crates.io/crates/rustls-platform-verifier-android/0.2.0) |
| `rustls-webpki` | `0.103.17` | [crates.io](https://crates.io/crates/rustls-webpki/0.103.17) |
| `rustversion` | `1.0.23` | [crates.io](https://crates.io/crates/rustversion/1.0.23) |
| `ryu` | `1.0.23` | [crates.io](https://crates.io/crates/ryu/1.0.23) |
| `same-file` | `1.0.6` | [crates.io](https://crates.io/crates/same-file/1.0.6) |
| `schannel` | `0.1.30` | [crates.io](https://crates.io/crates/schannel/0.1.30) |
| `schemars` | `0.9.0` | [crates.io](https://crates.io/crates/schemars/0.9.0) |
| `schemars` | `1.2.3` | [crates.io](https://crates.io/crates/schemars/1.2.3) |
| `scoped-tls` | `1.0.1` | [crates.io](https://crates.io/crates/scoped-tls/1.0.1) |
| `scopeguard` | `1.2.0` | [crates.io](https://crates.io/crates/scopeguard/1.2.0) |
| `sctk-adwaita` | `0.10.1` | [crates.io](https://crates.io/crates/sctk-adwaita/0.10.1) |
| `sea-query` | `1.0.2` | [crates.io](https://crates.io/crates/sea-query/1.0.2) |
| `sea-query-derive` | `1.0.0` | [crates.io](https://crates.io/crates/sea-query-derive/1.0.0) |
| `sea-query-rusqlite` | `0.8.0` | [crates.io](https://crates.io/crates/sea-query-rusqlite/0.8.0) |
| `sec1` | `0.8.1` | [crates.io](https://crates.io/crates/sec1/0.8.1) |
| `security-framework` | `3.7.0` | [crates.io](https://crates.io/crates/security-framework/3.7.0) |
| `security-framework-sys` | `2.17.0` | [crates.io](https://crates.io/crates/security-framework-sys/2.17.0) |
| `selectors` | `0.43.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `self_cell` | `1.3.0` | [crates.io](https://crates.io/crates/self_cell/1.3.0) |
| `semver` | `1.0.28` | [crates.io](https://crates.io/crates/semver/1.0.28) |
| `serde` | `1.0.229` | [crates.io](https://crates.io/crates/serde/1.0.229) |
| `serde_bytes` | `0.11.19` | [crates.io](https://crates.io/crates/serde_bytes/0.11.19) |
| `serde_core` | `1.0.229` | [crates.io](https://crates.io/crates/serde_core/1.0.229) |
| `serde_derive` | `1.0.229` | [crates.io](https://crates.io/crates/serde_derive/1.0.229) |
| `serde_json` | `1.0.154` | [crates.io](https://crates.io/crates/serde_json/1.0.154) |
| `serde_spanned` | `1.1.3` | [crates.io](https://crates.io/crates/serde_spanned/1.1.3) |
| `serde_urlencoded` | `0.7.1` | [crates.io](https://crates.io/crates/serde_urlencoded/0.7.1) |
| `serde_with` | `3.25.0` | [crates.io](https://crates.io/crates/serde_with/3.25.0) |
| `serde_with_macros` | `3.25.0` | [crates.io](https://crates.io/crates/serde_with_macros/3.25.0) |
| `serdect` | `0.4.3` | [crates.io](https://crates.io/crates/serdect/0.4.3) |
| `servo` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-allocator` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-background-hang-monitor` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-background-hang-monitor-api` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-base` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-canvas` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-canvas-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-config` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-config-macro` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-constellation` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-constellation-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-default-resources` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-deny-public-fields` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-dom-struct` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-embedder-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-fonts` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-fonts-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-geometry` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-hyper-serde` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-jstraceable-derive` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-layout` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-layout-api` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-malloc-size-of` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-audio` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-derive` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-dummy` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-ohos` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-player` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-streams` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-thread` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-media-webrtc` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-metrics` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-net` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-net-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-paint` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-paint-api` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-pixels` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-profile` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-profile-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-script` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-script-bindings` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-script-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-script-webcrypto` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-speech-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-storage` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-storage-traits` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-timers` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-tracing` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-url` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-wakelock` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-webgl` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-webvtt` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-webxr-api` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo-xpath` | `0.9.0` | [git `40745e65`](https://github.com/servo/servo) |
| `servo_arc` | `0.6.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `sha1` | `0.10.7` | [crates.io](https://crates.io/crates/sha1/0.10.7) |
| `sha1` | `0.11.0` | [crates.io](https://crates.io/crates/sha1/0.11.0) |
| `sha1_smol` | `1.0.1` | [crates.io](https://crates.io/crates/sha1_smol/1.0.1) |
| `sha2` | `0.10.9` | [crates.io](https://crates.io/crates/sha2/0.10.9) |
| `sha2` | `0.11.3` | [crates.io](https://crates.io/crates/sha2/0.11.3) |
| `sha3` | `0.12.0` | [crates.io](https://crates.io/crates/sha3/0.12.0) |
| `shake` | `0.1.0` | [crates.io](https://crates.io/crates/shake/0.1.0) |
| `shlex` | `1.3.0` | [crates.io](https://crates.io/crates/shlex/1.3.0) |
| `shlex` | `2.0.1` | [crates.io](https://crates.io/crates/shlex/2.0.1) |
| `signal-hook-registry` | `1.4.8` | [crates.io](https://crates.io/crates/signal-hook-registry/1.4.8) |
| `signature` | `3.0.0` | [crates.io](https://crates.io/crates/signature/3.0.0) |
| `simd-adler32` | `0.3.10` | [crates.io](https://crates.io/crates/simd-adler32/0.3.10) |
| `simd_cesu8` | `1.2.0` | [crates.io](https://crates.io/crates/simd_cesu8/1.2.0) |
| `simd_helpers` | `0.1.1` | [crates.io](https://crates.io/crates/simd_helpers/0.1.1) |
| `simdutf8` | `0.1.5` | [crates.io](https://crates.io/crates/simdutf8/0.1.5) |
| `simplecss` | `0.2.2` | [crates.io](https://crates.io/crates/simplecss/0.2.2) |
| `siphasher` | `1.0.4` | [crates.io](https://crates.io/crates/siphasher/1.0.4) |
| `skrifa` | `0.44.0` | [crates.io](https://crates.io/crates/skrifa/0.44.0) |
| `skrifa` | `0.49.0` | [crates.io](https://crates.io/crates/skrifa/0.49.0) |
| `slab` | `0.4.12` | [crates.io](https://crates.io/crates/slab/0.4.12) |
| `slotmap` | `1.1.1` | [crates.io](https://crates.io/crates/slotmap/1.1.1) |
| `smallbitvec` | `2.6.1` | [crates.io](https://crates.io/crates/smallbitvec/2.6.1) |
| `smallvec` | `1.16.6` | [crates.io](https://crates.io/crates/smallvec/1.16.6) |
| `smithay-client-toolkit` | `0.19.2` | [crates.io](https://crates.io/crates/smithay-client-toolkit/0.19.2) |
| `smithay-client-toolkit` | `0.20.0` | [crates.io](https://crates.io/crates/smithay-client-toolkit/0.20.0) |
| `smithay-clipboard` | `0.7.3` | [crates.io](https://crates.io/crates/smithay-clipboard/0.7.3) |
| `smol_str` | `0.2.2` | [crates.io](https://crates.io/crates/smol_str/0.2.2) |
| `socket2` | `0.6.5` | [crates.io](https://crates.io/crates/socket2/0.6.5) |
| `speexdsp-resampler` | `0.1.0` | [crates.io](https://crates.io/crates/speexdsp-resampler/0.1.0) |
| `spki` | `0.8.1` | [crates.io](https://crates.io/crates/spki/0.8.1) |
| `sponge-cursor` | `0.1.0` | [crates.io](https://crates.io/crates/sponge-cursor/0.1.0) |
| `sqlite-wasm-rs` | `0.5.5` | [crates.io](https://crates.io/crates/sqlite-wasm-rs/0.5.5) |
| `stable_deref_trait` | `1.2.1` | [crates.io](https://crates.io/crates/stable_deref_trait/1.2.1) |
| `static_assertions` | `1.1.0` | [crates.io](https://crates.io/crates/static_assertions/1.1.0) |
| `strck` | `1.0.0` | [crates.io](https://crates.io/crates/strck/1.0.0) |
| `strength_reduce` | `0.2.4` | [crates.io](https://crates.io/crates/strength_reduce/0.2.4) |
| `strict-num` | `0.1.1` | [crates.io](https://crates.io/crates/strict-num/0.1.1) |
| `string_cache` | `0.11.0` | [crates.io](https://crates.io/crates/string_cache/0.11.0) |
| `string_cache_codegen` | `0.11.2` | [crates.io](https://crates.io/crates/string_cache_codegen/0.11.2) |
| `strsim` | `0.11.1` | [crates.io](https://crates.io/crates/strsim/0.11.1) |
| `strum` | `0.28.0` | [crates.io](https://crates.io/crates/strum/0.28.0) |
| `strum_macros` | `0.28.0` | [crates.io](https://crates.io/crates/strum_macros/0.28.0) |
| `stylo` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `stylo_atoms` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `stylo_derive` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `stylo_dom` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `stylo_malloc_size_of` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `stylo_static_prefs` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `stylo_traits` | `0.25.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `subtle` | `2.6.1` | [crates.io](https://crates.io/crates/subtle/2.6.1) |
| `surfman` | `0.14.0` | [crates.io](https://crates.io/crates/surfman/0.14.0) |
| `svg_fmt` | `0.4.5` | [crates.io](https://crates.io/crates/svg_fmt/0.4.5) |
| `svgtypes` | `0.16.2` | [crates.io](https://crates.io/crates/svgtypes/0.16.2) |
| `swapper` | `0.1.0` | [crates.io](https://crates.io/crates/swapper/0.1.0) |
| `syn` | `2.0.119` | [crates.io](https://crates.io/crates/syn/2.0.119) |
| `syn` | `3.0.10` | [crates.io](https://crates.io/crates/syn/3.0.10) |
| `sync_wrapper` | `1.0.2` | [crates.io](https://crates.io/crates/sync_wrapper/1.0.2) |
| `synstructure` | `0.13.2` | [crates.io](https://crates.io/crates/synstructure/0.13.2) |
| `synstructure` | `0.14.0` | [crates.io](https://crates.io/crates/synstructure/0.14.0) |
| `sys-locale` | `0.3.2` | [crates.io](https://crates.io/crates/sys-locale/0.3.2) |
| `taffy` | `0.16.1` | [crates.io](https://crates.io/crates/taffy/0.16.1) |
| `tar` | `0.4.46` | [crates.io](https://crates.io/crates/tar/0.4.46) |
| `target-features` | `0.1.6` | [crates.io](https://crates.io/crates/target-features/0.1.6) |
| `tempfile` | `3.27.0` | [crates.io](https://crates.io/crates/tempfile/3.27.0) |
| `tendril` | `0.5.1` | [crates.io](https://crates.io/crates/tendril/0.5.1) |
| `thin-vec` | `0.2.21` | [crates.io](https://crates.io/crates/thin-vec/0.2.21) |
| `thiserror` | `1.0.69` | [crates.io](https://crates.io/crates/thiserror/1.0.69) |
| `thiserror` | `2.0.21` | [crates.io](https://crates.io/crates/thiserror/2.0.21) |
| `thiserror-impl` | `1.0.69` | [crates.io](https://crates.io/crates/thiserror-impl/1.0.69) |
| `thiserror-impl` | `2.0.21` | [crates.io](https://crates.io/crates/thiserror-impl/2.0.21) |
| `thread_local` | `1.1.10` | [crates.io](https://crates.io/crates/thread_local/1.1.10) |
| `tiff` | `0.11.3` | [crates.io](https://crates.io/crates/tiff/0.11.3) |
| `time` | `0.3.55` | [crates.io](https://crates.io/crates/time/0.3.55) |
| `time-core` | `0.1.9` | [crates.io](https://crates.io/crates/time-core/0.1.9) |
| `time-macros` | `0.2.32` | [crates.io](https://crates.io/crates/time-macros/0.2.32) |
| `tiny-skia` | `0.11.4` | [crates.io](https://crates.io/crates/tiny-skia/0.11.4) |
| `tiny-skia` | `0.12.0` | [crates.io](https://crates.io/crates/tiny-skia/0.12.0) |
| `tiny-skia-path` | `0.11.4` | [crates.io](https://crates.io/crates/tiny-skia-path/0.11.4) |
| `tiny-skia-path` | `0.12.0` | [crates.io](https://crates.io/crates/tiny-skia-path/0.12.0) |
| `tinystr` | `0.8.5` | [crates.io](https://crates.io/crates/tinystr/0.8.5) |
| `tinyvec` | `1.13.3` | [crates.io](https://crates.io/crates/tinyvec/1.13.3) |
| `to_shmem` | `0.8.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `to_shmem_derive` | `0.3.0` | [git `37a10b5f`](https://github.com/servo/stylo) |
| `tokio` | `1.54.1` | [crates.io](https://crates.io/crates/tokio/1.54.1) |
| `tokio-macros` | `2.7.2` | [crates.io](https://crates.io/crates/tokio-macros/2.7.2) |
| `tokio-rustls` | `0.26.6` | [crates.io](https://crates.io/crates/tokio-rustls/0.26.6) |
| `tokio-stream` | `0.1.19` | [crates.io](https://crates.io/crates/tokio-stream/0.1.19) |
| `tokio-util` | `0.7.20` | [crates.io](https://crates.io/crates/tokio-util/0.7.20) |
| `toml` | `0.9.12+spec-1.1.0` | [crates.io](https://crates.io/crates/toml/0.9.12+spec-1.1.0) |
| `toml` | `1.2.3+spec-1.1.0` | [crates.io](https://crates.io/crates/toml/1.2.3+spec-1.1.0) |
| `toml_datetime` | `0.7.5+spec-1.1.0` | [crates.io](https://crates.io/crates/toml_datetime/0.7.5+spec-1.1.0) |
| `toml_datetime` | `1.1.3+spec-1.1.0` | [crates.io](https://crates.io/crates/toml_datetime/1.1.3+spec-1.1.0) |
| `toml_edit` | `0.25.21+spec-1.1.0` | [crates.io](https://crates.io/crates/toml_edit/0.25.21+spec-1.1.0) |
| `toml_parser` | `1.1.7+spec-1.1.0` | [crates.io](https://crates.io/crates/toml_parser/1.1.7+spec-1.1.0) |
| `toml_writer` | `1.2.0+spec-1.1.0` | [crates.io](https://crates.io/crates/toml_writer/1.2.0+spec-1.1.0) |
| `topological-sort` | `0.1.0` | [crates.io](https://crates.io/crates/topological-sort/0.1.0) |
| `tower` | `0.5.3` | [crates.io](https://crates.io/crates/tower/0.5.3) |
| `tower-layer` | `0.3.3` | [crates.io](https://crates.io/crates/tower-layer/0.3.3) |
| `tower-service` | `0.3.3` | [crates.io](https://crates.io/crates/tower-service/0.3.3) |
| `tracing` | `0.1.44` | [crates.io](https://crates.io/crates/tracing/0.1.44) |
| `tracing-core` | `0.1.36` | [crates.io](https://crates.io/crates/tracing-core/0.1.36) |
| `tracy-rs` | `0.1.2` | [crates.io](https://crates.io/crates/tracy-rs/0.1.2) |
| `trait-set` | `0.5.0` | [crates.io](https://crates.io/crates/trait-set/0.5.0) |
| `transpose` | `0.2.3` | [crates.io](https://crates.io/crates/transpose/0.2.3) |
| `tree_magic_mini` | `3.2.2` | [crates.io](https://crates.io/crates/tree_magic_mini/3.2.2) |
| `try-lock` | `0.2.5` | [crates.io](https://crates.io/crates/try-lock/0.2.5) |
| `ttf-parser` | `0.25.1` | [crates.io](https://crates.io/crates/ttf-parser/0.25.1) |
| `tungstenite` | `0.30.0` | [crates.io](https://crates.io/crates/tungstenite/0.30.0) |
| `typenum` | `1.20.1` | [crates.io](https://crates.io/crates/typenum/1.20.1) |
| `udmf` | `0.1.1` | [crates.io](https://crates.io/crates/udmf/0.1.1) |
| `udmf-sys` | `0.1.5` | [crates.io](https://crates.io/crates/udmf-sys/0.1.5) |
| `uluru` | `3.1.0` | [crates.io](https://crates.io/crates/uluru/3.1.0) |
| `unic-char-property` | `0.9.0` | [crates.io](https://crates.io/crates/unic-char-property/0.9.0) |
| `unic-char-range` | `0.9.0` | [crates.io](https://crates.io/crates/unic-char-range/0.9.0) |
| `unic-common` | `0.9.0` | [crates.io](https://crates.io/crates/unic-common/0.9.0) |
| `unic-ucd-ident` | `0.9.0` | [crates.io](https://crates.io/crates/unic-ucd-ident/0.9.0) |
| `unic-ucd-version` | `0.9.0` | [crates.io](https://crates.io/crates/unic-ucd-version/0.9.0) |
| `unicase` | `2.10.0` | [crates.io](https://crates.io/crates/unicase/2.10.0) |
| `unicode-bidi` | `0.3.18` | [crates.io](https://crates.io/crates/unicode-bidi/0.3.18) |
| `unicode-general-category` | `1.1.0` | [crates.io](https://crates.io/crates/unicode-general-category/1.1.0) |
| `unicode-ident` | `1.0.27` | [crates.io](https://crates.io/crates/unicode-ident/1.0.27) |
| `unicode-properties` | `0.1.5` | [crates.io](https://crates.io/crates/unicode-properties/0.1.5) |
| `unicode-script` | `0.5.9` | [crates.io](https://crates.io/crates/unicode-script/0.5.9) |
| `unicode-segmentation` | `1.13.3` | [crates.io](https://crates.io/crates/unicode-segmentation/1.13.3) |
| `unicode-vo` | `0.1.0` | [crates.io](https://crates.io/crates/unicode-vo/0.1.0) |
| `unicode_categories` | `0.1.1` | [crates.io](https://crates.io/crates/unicode_categories/0.1.1) |
| `universal-hash` | `0.6.1` | [crates.io](https://crates.io/crates/universal-hash/0.6.1) |
| `untrusted` | `0.9.0` | [crates.io](https://crates.io/crates/untrusted/0.9.0) |
| `url` | `2.5.9` | [crates.io](https://crates.io/crates/url/2.5.9) |
| `urlpattern` | `0.3.0` | [crates.io](https://crates.io/crates/urlpattern/0.3.0) |
| `usvg` | `0.50.0` | [crates.io](https://crates.io/crates/usvg/0.50.0) |
| `utf16_iter` | `1.1.0` | [crates.io](https://crates.io/crates/utf16_iter/1.1.0) |
| `utf8_iter` | `1.1.0` | [crates.io](https://crates.io/crates/utf8_iter/1.1.0) |
| `utf8parse` | `0.2.2` | [crates.io](https://crates.io/crates/utf8parse/0.2.2) |
| `utf_types` | `1.0.0` | [crates.io](https://crates.io/crates/utf_types/1.0.0) |
| `uuid` | `1.29.3` | [crates.io](https://crates.io/crates/uuid/1.29.3) |
| `v_frame` | `0.3.9` | [crates.io](https://crates.io/crates/v_frame/0.3.9) |
| `vcpkg` | `0.2.15` | [crates.io](https://crates.io/crates/vcpkg/0.2.15) |
| `vello_common` | `0.2.0` | [crates.io](https://crates.io/crates/vello_common/0.2.0) |
| `vello_common` | `0.4.0` | [crates.io](https://crates.io/crates/vello_common/0.4.0) |
| `vello_cpu` | `0.2.0` | [crates.io](https://crates.io/crates/vello_cpu/0.2.0) |
| `vello_cpu` | `0.4.0` | [crates.io](https://crates.io/crates/vello_cpu/0.4.0) |
| `version_check` | `0.9.5` | [crates.io](https://crates.io/crates/version_check/0.9.5) |
| `void` | `1.0.2` | [crates.io](https://crates.io/crates/void/1.0.2) |
| `walkdir` | `2.5.1` | [crates.io](https://crates.io/crates/walkdir/2.5.1) |
| `want` | `0.3.2` | [crates.io](https://crates.io/crates/want/0.3.2) |
| `warp` | `0.4.4` | [crates.io](https://crates.io/crates/warp/0.4.4) |
| `wasi` | `0.11.1+wasi-snapshot-preview1` | [crates.io](https://crates.io/crates/wasi/0.11.1+wasi-snapshot-preview1) |
| `wasip2` | `1.0.4+wasi-0.2.12` | [crates.io](https://crates.io/crates/wasip2/1.0.4+wasi-0.2.12) |
| `wasm-bindgen` | `0.2.130` | [crates.io](https://crates.io/crates/wasm-bindgen/0.2.130) |
| `wasm-bindgen-futures` | `0.4.80` | [crates.io](https://crates.io/crates/wasm-bindgen-futures/0.4.80) |
| `wasm-bindgen-macro` | `0.2.130` | [crates.io](https://crates.io/crates/wasm-bindgen-macro/0.2.130) |
| `wasm-bindgen-macro-support` | `0.2.130` | [crates.io](https://crates.io/crates/wasm-bindgen-macro-support/0.2.130) |
| `wasm-bindgen-shared` | `0.2.130` | [crates.io](https://crates.io/crates/wasm-bindgen-shared/0.2.130) |
| `wayland-backend` | `0.3.17` | [crates.io](https://crates.io/crates/wayland-backend/0.3.17) |
| `wayland-client` | `0.31.15` | [crates.io](https://crates.io/crates/wayland-client/0.31.15) |
| `wayland-csd-frame` | `0.3.0` | [crates.io](https://crates.io/crates/wayland-csd-frame/0.3.0) |
| `wayland-cursor` | `0.31.14` | [crates.io](https://crates.io/crates/wayland-cursor/0.31.14) |
| `wayland-protocols` | `0.32.13` | [crates.io](https://crates.io/crates/wayland-protocols/0.32.13) |
| `wayland-protocols-experimental` | `20250721.0.1` | [crates.io](https://crates.io/crates/wayland-protocols-experimental/20250721.0.1) |
| `wayland-protocols-misc` | `0.3.12` | [crates.io](https://crates.io/crates/wayland-protocols-misc/0.3.12) |
| `wayland-protocols-plasma` | `0.3.12` | [crates.io](https://crates.io/crates/wayland-protocols-plasma/0.3.12) |
| `wayland-protocols-wlr` | `0.3.12` | [crates.io](https://crates.io/crates/wayland-protocols-wlr/0.3.12) |
| `wayland-scanner` | `0.31.11` | [crates.io](https://crates.io/crates/wayland-scanner/0.31.11) |
| `wayland-sys` | `0.31.11` | [crates.io](https://crates.io/crates/wayland-sys/0.31.11) |
| `web-sys` | `0.3.107` | [crates.io](https://crates.io/crates/web-sys/0.3.107) |
| `web-time` | `1.1.0` | [crates.io](https://crates.io/crates/web-time/1.1.0) |
| `web_atoms` | `0.3.0` | [crates.io](https://crates.io/crates/web_atoms/0.3.0) |
| `webdriver` | `0.54.0` | [crates.io](https://crates.io/crates/webdriver/0.54.0) |
| `webpki-root-certs` | `1.0.12` | [crates.io](https://crates.io/crates/webpki-root-certs/1.0.12) |
| `webpki-roots` | `1.0.12` | [crates.io](https://crates.io/crates/webpki-roots/1.0.12) |
| `webrender` | `0.70.1` | [crates.io](https://crates.io/crates/webrender/0.70.1) |
| `webrender_api` | `0.70.0` | [crates.io](https://crates.io/crates/webrender_api/0.70.0) |
| `webrender_build` | `0.70.0` | [crates.io](https://crates.io/crates/webrender_build/0.70.0) |
| `weezl` | `0.1.12` | [crates.io](https://crates.io/crates/weezl/0.1.12) |
| `winapi` | `0.3.9` | [crates.io](https://crates.io/crates/winapi/0.3.9) |
| `winapi-i686-pc-windows-gnu` | `0.4.0` | [crates.io](https://crates.io/crates/winapi-i686-pc-windows-gnu/0.4.0) |
| `winapi-util` | `0.1.11` | [crates.io](https://crates.io/crates/winapi-util/0.1.11) |
| `winapi-x86_64-pc-windows-gnu` | `0.4.0` | [crates.io](https://crates.io/crates/winapi-x86_64-pc-windows-gnu/0.4.0) |
| `windows` | `0.62.2` | [crates.io](https://crates.io/crates/windows/0.62.2) |
| `windows-collections` | `0.3.2` | [crates.io](https://crates.io/crates/windows-collections/0.3.2) |
| `windows-core` | `0.62.2` | [crates.io](https://crates.io/crates/windows-core/0.62.2) |
| `windows-future` | `0.3.2` | [crates.io](https://crates.io/crates/windows-future/0.3.2) |
| `windows-implement` | `0.60.2` | [crates.io](https://crates.io/crates/windows-implement/0.60.2) |
| `windows-interface` | `0.59.3` | [crates.io](https://crates.io/crates/windows-interface/0.59.3) |
| `windows-link` | `0.101.0` | [crates.io](https://crates.io/crates/windows-link/0.101.0) |
| `windows-link` | `0.2.1` | [crates.io](https://crates.io/crates/windows-link/0.2.1) |
| `windows-numerics` | `0.3.1` | [crates.io](https://crates.io/crates/windows-numerics/0.3.1) |
| `windows-result` | `0.4.1` | [crates.io](https://crates.io/crates/windows-result/0.4.1) |
| `windows-strings` | `0.5.1` | [crates.io](https://crates.io/crates/windows-strings/0.5.1) |
| `windows-sys` | `0.101.0` | [crates.io](https://crates.io/crates/windows-sys/0.101.0) |
| `windows-sys` | `0.52.0` | [crates.io](https://crates.io/crates/windows-sys/0.52.0) |
| `windows-sys` | `0.59.0` | [crates.io](https://crates.io/crates/windows-sys/0.59.0) |
| `windows-sys` | `0.61.2` | [crates.io](https://crates.io/crates/windows-sys/0.61.2) |
| `windows-targets` | `0.52.6` | [crates.io](https://crates.io/crates/windows-targets/0.52.6) |
| `windows-threading` | `0.2.1` | [crates.io](https://crates.io/crates/windows-threading/0.2.1) |
| `windows_aarch64_gnullvm` | `0.52.6` | [crates.io](https://crates.io/crates/windows_aarch64_gnullvm/0.52.6) |
| `windows_aarch64_msvc` | `0.52.6` | [crates.io](https://crates.io/crates/windows_aarch64_msvc/0.52.6) |
| `windows_i686_gnu` | `0.52.6` | [crates.io](https://crates.io/crates/windows_i686_gnu/0.52.6) |
| `windows_i686_gnullvm` | `0.52.6` | [crates.io](https://crates.io/crates/windows_i686_gnullvm/0.52.6) |
| `windows_i686_msvc` | `0.52.6` | [crates.io](https://crates.io/crates/windows_i686_msvc/0.52.6) |
| `windows_x86_64_gnu` | `0.52.6` | [crates.io](https://crates.io/crates/windows_x86_64_gnu/0.52.6) |
| `windows_x86_64_gnullvm` | `0.52.6` | [crates.io](https://crates.io/crates/windows_x86_64_gnullvm/0.52.6) |
| `windows_x86_64_msvc` | `0.52.6` | [crates.io](https://crates.io/crates/windows_x86_64_msvc/0.52.6) |
| `winit` | `0.30.13` | [crates.io](https://crates.io/crates/winit/0.30.13) |
| `winnow` | `0.7.15` | [crates.io](https://crates.io/crates/winnow/0.7.15) |
| `winnow` | `1.0.5` | [crates.io](https://crates.io/crates/winnow/1.0.5) |
| `wio` | `0.2.2` | [crates.io](https://crates.io/crates/wio/0.2.2) |
| `wit-bindgen` | `0.57.1` | [crates.io](https://crates.io/crates/wit-bindgen/0.57.1) |
| `wl-clipboard-rs` | `0.9.5` | [crates.io](https://crates.io/crates/wl-clipboard-rs/0.9.5) |
| `wnaf` | `0.14.1` | [crates.io](https://crates.io/crates/wnaf/0.14.1) |
| `wr_glyph_rasterizer` | `0.70.1` | [crates.io](https://crates.io/crates/wr_glyph_rasterizer/0.70.1) |
| `wr_malloc_size_of` | `0.2.2` | [crates.io](https://crates.io/crates/wr_malloc_size_of/0.2.2) |
| `write16` | `1.0.0` | [crates.io](https://crates.io/crates/write16/1.0.0) |
| `writeable` | `0.6.4` | [crates.io](https://crates.io/crates/writeable/0.6.4) |
| `wuff` | `0.2.10` | [crates.io](https://crates.io/crates/wuff/0.2.10) |
| `wuff-capi` | `0.2.0` | [crates.io](https://crates.io/crates/wuff-capi/0.2.0) |
| `x-wing` | `0.1.1` | [crates.io](https://crates.io/crates/x-wing/0.1.1) |
| `x11-dl` | `2.21.0` | [crates.io](https://crates.io/crates/x11-dl/2.21.0) |
| `x11rb` | `0.13.2` | [crates.io](https://crates.io/crates/x11rb/0.13.2) |
| `x11rb-protocol` | `0.13.2` | [crates.io](https://crates.io/crates/x11rb-protocol/0.13.2) |
| `x25519-dalek` | `3.0.0` | [crates.io](https://crates.io/crates/x25519-dalek/3.0.0) |
| `x448` | `0.14.0-pre.12` | [crates.io](https://crates.io/crates/x448/0.14.0-pre.12) |
| `xattr` | `1.7.0` | [crates.io](https://crates.io/crates/xattr/1.7.0) |
| `xcursor` | `0.3.12` | [crates.io](https://crates.io/crates/xcursor/0.3.12) |
| `xkbcommon-dl` | `0.4.2` | [crates.io](https://crates.io/crates/xkbcommon-dl/0.4.2) |
| `xkeysym` | `0.2.1` | [crates.io](https://crates.io/crates/xkeysym/0.2.1) |
| `xml` | `1.4.0` | [crates.io](https://crates.io/crates/xml/1.4.0) |
| `xml-rs` | `0.8.29` | [crates.io](https://crates.io/crates/xml-rs/0.8.29) |
| `xml5ever` | `0.40.0` | [crates.io](https://crates.io/crates/xml5ever/0.40.0) |
| `xmlwriter` | `0.1.0` | [crates.io](https://crates.io/crates/xmlwriter/0.1.0) |
| `y4m` | `0.8.0` | [crates.io](https://crates.io/crates/y4m/0.8.0) |
| `yeslogic-fontconfig-sys` | `6.0.2` | [crates.io](https://crates.io/crates/yeslogic-fontconfig-sys/6.0.2) |
| `yoke` | `0.8.4` | [crates.io](https://crates.io/crates/yoke/0.8.4) |
| `yoke-derive` | `0.8.4` | [crates.io](https://crates.io/crates/yoke-derive/0.8.4) |
| `yuv` | `0.8.21` | [crates.io](https://crates.io/crates/yuv/0.8.21) |
| `zeitstempel` | `0.2.2` | [crates.io](https://crates.io/crates/zeitstempel/0.2.2) |
| `zerocopy` | `0.8.66` | [crates.io](https://crates.io/crates/zerocopy/0.8.66) |
| `zerocopy-derive` | `0.8.66` | [crates.io](https://crates.io/crates/zerocopy-derive/0.8.66) |
| `zerofrom` | `0.1.8` | [crates.io](https://crates.io/crates/zerofrom/0.1.8) |
| `zerofrom-derive` | `0.1.8` | [crates.io](https://crates.io/crates/zerofrom-derive/0.1.8) |
| `zeroize` | `1.9.2` | [crates.io](https://crates.io/crates/zeroize/1.9.2) |
| `zeroize_derive` | `1.5.0` | [crates.io](https://crates.io/crates/zeroize_derive/1.5.0) |
| `zerotrie` | `0.2.5` | [crates.io](https://crates.io/crates/zerotrie/0.2.5) |
| `zerovec` | `0.11.9` | [crates.io](https://crates.io/crates/zerovec/0.11.9) |
| `zerovec-derive` | `0.11.7` | [crates.io](https://crates.io/crates/zerovec-derive/0.11.7) |
| `zlib-rs` | `0.6.9` | [crates.io](https://crates.io/crates/zlib-rs/0.6.9) |
| `zmij` | `1.0.23` | [crates.io](https://crates.io/crates/zmij/1.0.23) |
| `zstd` | `0.14.5` | [crates.io](https://crates.io/crates/zstd/0.14.5) |
| `zstd-safe` | `8.4.0` | [crates.io](https://crates.io/crates/zstd-safe/8.4.0) |
| `zstd-sys` | `2.2.0+zstd.1.6.0` | [crates.io](https://crates.io/crates/zstd-sys/2.2.0+zstd.1.6.0) |
| `zune-core` | `0.5.4` | [crates.io](https://crates.io/crates/zune-core/0.5.4) |
| `zune-inflate` | `0.2.54` | [crates.io](https://crates.io/crates/zune-inflate/0.2.54) |
| `zune-jpeg` | `0.5.15` | [crates.io](https://crates.io/crates/zune-jpeg/0.5.15) |

</details>
