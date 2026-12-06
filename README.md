# GhostFrame

**A single-binary, zero-disk, paranoid-grade ephemeral web browser written in ~1,044 lines of auditable Rust.**

Backed by the [Servo](https://servo.org) engine (`v0.9.0`), `winit`, and an `egui` + `egui_glow` 40px top bar — built so a human can read the entire browser source in ten minutes and verify every claim with `strace`.

---

## Why It's a Flex

| Invariant | Implementation |
|---|---|
| **Zero Disk Writes** | Never passes a persistent path to Servo (`storage_directory: None`, `cache_directory: None`). Redirects `TMPDIR=/dev/shm` (`tmpfs` RAM) and disables GPU shader disk caches (`MESA_SHADER_CACHE_DISABLE=true`, `__GL_SHADER_DISK_CACHE=0`) before any thread spawns. Zero `File::create`, `OpenOptions`, or database code in `src/`. Verified with `strace`. |
| **Process Memory Hardening** | Sets `RLIMIT_CORE = 0`, Linux `prctl(PR_SET_DUMPABLE, 0)` (blocks core dumps and `ptrace` inspection), and calls `mlockall` at startup (`MCL_CURRENT \| MCL_FUTURE` when `RLIMIT_MEMLOCK` is unlimited, safely falling back to `MCL_CURRENT` when finite so SpiderMonkey's `PROT_NONE` guard arenas don't `EAGAIN`). |
| **Hardened TLS & HTTPS-Only** | Pure-Rust `rustls` + `aws-lc-rs` (TLS 1.2 & TLS 1.3 only, AEAD + forward secrecy). Trusts **only the 112 baked-in Mozilla NSS root CAs** (`network_use_webpki_roots = true`) — immune to host `/etc/ssl/certs` or `$SSL_CERT_FILE` MITM injection, with zero CA disk reads. Strict HTTPS-only (`network_enforce_tls_enabled = true`, including `localhost` and `.onion`). |
| **Invisible Pi-Hole Adblocker** | **80,608** deduplicated StevenBlack ad/tracker/malware domains compiled directly into the binary via `include_str!("blocklist.txt")`. Intercepted in both `WebViewDelegate` and `ServoDelegate` (even after Panic Nuke) and answered with an empty `403 Forbidden` before a single packet leaves the machine. Zero UI, zero config, zero runtime fetches. |
| **Safe Raw Source Viewer** | Right-click any link or page → **Show source in new tab**. Fetches raw bytes over HTTPS-only using baked-in `webpki-roots` (2 MiB RAM cap, respects adblocker, **zero JS execution**, zero disk I/O) and opens it in a new tab as `data:text/plain`. |
| **Panic Nuke (`Ctrl+Shift+Delete`)** | Instantly drops all `WebView`s, destroys and re-instantiates a brand-new `Servo` engine in RAM, and opens a fresh DuckDuckGo tab. |
| **Zero Bloat** | No settings menu, no profiles, no history, no bookmarks, no extensions, no telemetry, no devtools, no GStreamer, no multiprocess sprawl, no download folder writes. |
| **Human-Auditable Codebase** | **1,044 lines of Rust** (Edition 2024) across 4 files, passing `#![deny(clippy::all)]` and `#![warn(clippy::pedantic)]` with zero warnings. |

---

## Codebase Layout

```text
src/
├── main.rs        (596 lines)  Hardening, HTTPS-only Servo builder, event loop, shortcuts, raw source fetch
├── delegate.rs    (212 lines)  Tab/BrowserState, WebViewDelegate & ServoDelegate, right-click context menu
├── chrome.rs      (202 lines)  40px egui top bar, floating context menu, auto-hiding overlay scrollbar
├── adblock.rs      (34 lines)  O(1) suffix-matching Pi-hole domain blocker
└── blocklist.txt (80,608 domains)  Deduplicated StevenBlack hosts baked into the binary
```

---

## Controls & Shortcuts

- **Top 40px bar:** `<` Back · `>` Forward · `R`/`X` Reload/Stop · `H` Home (`https://duckduckgo.com`) · URL / DuckDuckGo search input · Tab strip (`x` close, `+` new tab)
- **Right-click menu:** Open link in new tab · Show link source in new tab · Show page source in new tab
- **Dynamic scrollbar:** Thin 6px auto-hiding `egui` overlay thumb on the right edge (fades out after 1.2s)

| Shortcut | Action |
|---|---|
| `Ctrl+L` / `Cmd+L` | Focus and select URL bar |
| `Ctrl+T` / `Cmd+T` | New Home tab (`https://duckduckgo.com`) |
| `Ctrl+W` / `Cmd+W` | Close active tab (spawns fresh Home tab if last) |
| `Alt+Left` / `Alt+Right` | Back / Forward |
| `F5` / `Ctrl+R` | Reload active tab |
| `Ctrl+Shift+Delete` | **Panic Nuke** — wipe all tabs & re-instantiate Servo |
| `Escape` | Dismiss context menu / unfocus URL bar |

---

## Build & Verify (Linux)

> Requires Rust (Edition 2024), `clang`, `cmake`, `ninja`, `pkg-config`, and standard OpenGL/EGL/Wayland/X11 dev headers. No GStreamer needed (`media-gstreamer` is disabled).

```bash
# Lint (pedantic, zero warnings)
cargo clippy --release --no-deps -- -D warnings

# Build stripped single binary (~94 MiB, ThinLTO, opt-level = "z")
cargo build --release -j 4

# Run
./target/release/ghostframe
```

### Zero-Disk `strace` Audit

```bash
strace -f -e trace=openat,creat,mkdir,mkdirat,rename,renameat,renameat2,unlink,unlinkat \
  -o /dev/shm/ghostframe-strace.log \
  ./target/release/ghostframe
```

All temporary Servo runtime state stays strictly inside RAM-only `/dev/shm/.tmp*` and is removed automatically on clean window close (leaving zero forensic artifacts on disk).
