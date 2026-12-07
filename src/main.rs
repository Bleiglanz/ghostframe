#![deny(clippy::all)]
#![warn(clippy::pedantic)]

mod adblock;
mod chrome;
mod delegate;
mod persona;

use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arboard::{Clipboard, ImageData};
use dpi::PhysicalSize;
use egui_glow::EguiGlow;
use euclid::Scale;
use http_body_util::{BodyExt as _, Empty, Limited};
use hyper::body::Bytes;
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use servo::{
    Code, DevicePoint, EventLoopWaker, InputEvent, JSValue, Key, KeyState, KeyboardEvent, Location,
    Modifiers, MouseButton as ServoMouseButton, MouseButtonAction, MouseButtonEvent,
    MouseMoveEvent, NamedKey, OffscreenRenderingContext, Preferences, RenderingContext, RgbaImage,
    Servo, ServoBuilder, UserContentManager, UserScript, WebViewBuilder, WheelDelta, WheelEvent,
    WheelMode, WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamedKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

use crate::chrome::{ChromeAction, TOOLBAR_HEIGHT};
use crate::delegate::{BrowserState, GhostDelegate, GhostServoDelegate, ScrollInfo};
use crate::persona::Persona;

const HOME_URL: &str = "https://duckduckgo.com";
const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;

static VERBOSE: AtomicBool = AtomicBool::new(false);

pub(crate) fn is_verbose() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

#[macro_export]
macro_rules! vlog {
    ($($arg:tt)*) => {
        if $crate::is_verbose() {
            eprintln!($($arg)*);
        }
    };
}

fn harden_process() {
    // SAFETY: Called once at process startup before spawning any threads.
    unsafe {
        std::env::set_var("TMPDIR", "/dev/shm");
        std::env::set_var("MESA_SHADER_CACHE_DIR", "/dev/shm/ghostframe-mesa");
        std::env::set_var("__GL_SHADER_DISK_CACHE", "0");
        std::env::set_var("LANG", "en_US.UTF-8");
        std::env::set_var("LC_ALL", "en_US.UTF-8");
        std::env::remove_var("LANGUAGE");
        std::env::set_var("TZ", "UTC");
    }
    #[cfg(unix)]
    unsafe {
        let zero = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        let rc_core = libc::setrlimit(libc::RLIMIT_CORE, &raw const zero);
        #[cfg(target_os = "linux")]
        let rc_dump = libc::prctl(libc::PR_SET_DUMPABLE, 0);
        let mut lim = zero;
        let unlimited = libc::getrlimit(libc::RLIMIT_MEMLOCK, &raw mut lim) == 0
            && lim.rlim_cur == libc::RLIM_INFINITY;
        let flags = if unlimited {
            libc::MCL_CURRENT | libc::MCL_FUTURE
        } else {
            libc::MCL_CURRENT
        };
        let rc_mlock = libc::mlockall(flags);
        #[cfg(target_os = "linux")]
        vlog!(
            "[harden] RLIMIT_CORE={rc_core} PR_SET_DUMPABLE={rc_dump} mlockall(unlimited={unlimited})={rc_mlock}"
        );
        #[cfg(not(target_os = "linux"))]
        vlog!("[harden] RLIMIT_CORE={rc_core} mlockall(unlimited={unlimited})={rc_mlock}");
    }
    #[cfg(target_os = "linux")]
    restrict_fontconfig();
}

#[cfg(target_os = "linux")]
fn restrict_fontconfig() {
    #[repr(C)]
    struct FcFontSet {
        nfont: libc::c_int,
        sfont: libc::c_int,
        fonts: *mut *mut libc::c_void,
    }
    #[link(name = "fontconfig")]
    unsafe extern "C" {
        fn FcConfigCreate() -> *mut libc::c_void;
        fn FcConfigParseAndLoadFromMemory(
            config: *mut libc::c_void,
            buffer: *const u8,
            complain: libc::c_int,
        ) -> libc::c_int;
        fn FcConfigBuildFonts(config: *mut libc::c_void) -> libc::c_int;
        fn FcConfigGetFonts(config: *mut libc::c_void, set: libc::c_int) -> *const FcFontSet;
        fn FcConfigSetCurrent(config: *mut libc::c_void) -> libc::c_int;
        fn FcConfigDestroy(config: *mut libc::c_void);
    }
    const FC_XML: &[u8] = concat!(
        r#"<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd"><fontconfig>"#,
        "<dir>/usr/share/fonts</dir><cachedir>/dev/shm/ghostframe-fc-cache</cachedir>",
        "<selectfont><acceptfont>",
        r#"<pattern><patelt name="family"><string>DejaVu Sans</string></patelt></pattern>"#,
        r#"<pattern><patelt name="family"><string>DejaVu Serif</string></patelt></pattern>"#,
        r#"<pattern><patelt name="family"><string>DejaVu Sans Mono</string></patelt></pattern>"#,
        "</acceptfont><rejectfont>",
        r#"<pattern><patelt name="scalable"><bool>true</bool></patelt></pattern>"#,
        r#"<pattern><patelt name="scalable"><bool>false</bool></patelt></pattern>"#,
        "</rejectfont></selectfont>",
        "<alias><family>sans-serif</family><prefer><family>DejaVu Sans</family></prefer></alias>",
        "<alias><family>serif</family><prefer><family>DejaVu Serif</family></prefer></alias>",
        "<alias><family>monospace</family><prefer><family>DejaVu Sans Mono</family></prefer></alias>",
        "</fontconfig>\0"
    )
    .as_bytes();
    unsafe {
        let cfg = FcConfigCreate();
        if cfg.is_null() {
            return;
        }
        let loaded = FcConfigParseAndLoadFromMemory(cfg, FC_XML.as_ptr(), 0) != 0
            && FcConfigBuildFonts(cfg) != 0;
        let fs = if loaded { FcConfigGetFonts(cfg, 0) } else { std::ptr::null() };
        let nfont = if fs.is_null() { 0 } else { (*fs).nfont };
        if nfont > 0 && FcConfigSetCurrent(cfg) != 0 {
            vlog!("[fonts] in-memory Fontconfig allowlist active ({nfont} DejaVu faces)");
        } else {
            vlog!("[fonts] DejaVu allowlist fallback (nfont={nfont}), using system Fontconfig");
            FcConfigDestroy(cfg);
        }
    }
}

fn zero_string(s: &mut String) {
    // SAFETY: Overwriting UTF-8 bytes with ASCII NUL (0x00) preserves valid UTF-8,
    // and write_volatile prevents dead-store elimination before clearing.
    unsafe {
        for b in s.as_bytes_mut() {
            std::ptr::write_volatile(b, 0);
        }
    }
    s.clear();
}

fn percent_encode(bytes: &[u8], space_plus: bool) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else if space_plus && b == b' ' {
            out.push('+');
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn parse_input(raw: &str) -> Url {
    let s = raw.trim();
    if s.is_empty() {
        return Url::parse(HOME_URL).expect("valid home URL");
    }
    if let Ok(mut u) = Url::parse(s) {
        if u.scheme() == "http" {
            let _ = u.set_scheme("https");
            return adblock::strip_tracking(u);
        }
        if matches!(u.scheme(), "https" | "about" | "data") {
            return adblock::strip_tracking(u);
        }
    }
    if !s.contains(char::is_whitespace)
        && (s.contains('.') || s == "localhost")
        && let Ok(u) = Url::parse(&format!("https://{s}"))
    {
        return adblock::strip_tracking(u);
    }
    let encoded = percent_encode(s.as_bytes(), true);
    Url::parse(&format!("https://duckduckgo.com/?q={encoded}")).expect("valid search URL")
}

fn build_servo(waker: Waker) -> (Servo, Rc<UserContentManager>, Persona) {
    let p = persona::pick_random();
    let prefs = Preferences {
        dom_adoptedstylesheet_enabled: true,
        dom_cookiestore_enabled: true,
        dom_indexeddb_enabled: true,
        dom_intersection_observer_enabled: true,
        dom_offscreen_canvas_enabled: true,
        dom_storage_manager_api_enabled: true,
        dom_visual_viewport_enabled: true,
        dom_web_animations_enabled: true,
        dom_webgl2_enabled: true,
        intl_locale_override: "en-US".to_owned(),
        network_use_webpki_roots: true,
        network_enforce_tls_enabled: true,
        network_enforce_tls_localhost: true,
        network_enforce_tls_onion: true,
        user_agent: p.user_agent.to_owned(),
        ..Preferences::default()
    };
    let servo = ServoBuilder::default()
        .preferences(prefs)
        .event_loop_waker(Box::new(waker))
        .build();
    if is_verbose() {
        servo.setup_logging();
    }
    servo.set_delegate(Rc::new(GhostServoDelegate));
    let ucm = Rc::new(UserContentManager::new(&servo));
    ucm.add_script(Rc::new(UserScript::new(p.spoof_script(), None)));
    vlog!("[persona] UA={} | GPU={}", p.user_agent, p.webgl_renderer);
    (servo, ucm, p)
}

fn fetch_source_https(url: &Url, user_agent: &str) -> Result<Vec<u8>, String> {
    if url.scheme() != "https" {
        return Err("Blocked: HTTPS-only mode refuses non-HTTPS source fetch.".into());
    }
    if url.host_str().is_some_and(adblock::is_blocked) {
        return Err("Blocked by built-in adblocker.".into());
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("runtime error: {e}"))?;
    rt.block_on(async {
        let https = HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_only()
            .enable_http1()
            .enable_http2()
            .build();
        let client: Client<_, Empty<Bytes>> = Client::builder(TokioExecutor::new()).build(https);
        let req = hyper::Request::builder()
            .uri(url.as_str())
            .header("user-agent", user_agent)
            .header("accept-language", "en-US")
            .body(Empty::new())
            .map_err(|e| format!("bad request: {e}"))?;
        let resp = client.request(req).await.map_err(|e| format!("fetch failed: {e}"))?;
        let collected = Limited::new(resp.into_body(), MAX_SOURCE_BYTES)
            .collect()
            .await
            .map_err(|e| format!("read failed (2 MiB limit): {e}"))?;
        Ok(collected.to_bytes().to_vec())
    })
}

enum AppEvent {
    Wake,
    OpenSource { title: String, data_url: Url },
    Screenshot(RgbaImage),
}

#[derive(Clone)]
struct Waker(EventLoopProxy<AppEvent>);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }
    fn wake(&self) {
        let _ = self.0.send_event(AppEvent::Wake);
    }
}

// Field order ensures safe reverse GPU teardown: WebViews -> UCM -> Servo -> EguiGlow -> GL ctx -> Window.
struct Running {
    delegate: Rc<GhostDelegate>,
    state: Rc<RefCell<BrowserState>>,
    ucm: Rc<UserContentManager>,
    servo: Servo,
    egui: EguiGlow,
    ctx: Rc<OffscreenRenderingContext>,
    window: Rc<Window>,
    waker: Waker,
    persona: Persona,
    clipboard: Option<Clipboard>,
    last_scroll_probe: Option<Instant>,
    mods: ModifiersState,
    mouse: DevicePoint,
    cursor_x: f64,
    cursor_y: f64,
}

impl Running {
    #[expect(clippy::cast_possible_truncation)]
    fn spawn_tab(&self, url: Url, title: Option<String>) {
        let wv = WebViewBuilder::new(&self.servo, self.ctx.clone())
            .url(url.clone())
            .hidpi_scale_factor(Scale::new(self.window.scale_factor() as f32))
            .user_content_manager(self.ucm.clone())
            .delegate(self.delegate.clone())
            .build();
        self.state.borrow_mut().push_tab(wv, url, title);
        self.window.request_redraw();
    }

    fn spawn_source_tab(&self, url: Url) {
        let proxy = self.waker.0.clone();
        let ua = self.persona.user_agent;
        let title = format!("source: {}", url.host_str().unwrap_or("page"));
        vlog!("[source] fetching {url}");
        std::thread::spawn(move || {
            let body = match fetch_source_https(&url, ua) {
                Ok(bytes) => bytes,
                Err(msg) => {
                    vlog!("[source] error: {msg}");
                    msg.into_bytes()
                }
            };
            let encoded = percent_encode(&body, false);
            if let Ok(data_url) = Url::parse(&format!("data:text/plain;charset=utf-8,{encoded}")) {
                let _ = proxy.send_event(AppEvent::OpenSource { title, data_url });
            }
        });
    }

    fn launch_mpv(&self, url: &Url) {
        let help = |reason: &str| {
            let text = format!(
                "GhostFrame — External Media Playback (mpv)\n\
                 ==========================================\n\n\
                 Could not launch mpv: {reason}\n\n\
                 To keep GhostFrame a zero-dependency single binary with minimal attack surface,\n\
                 audio and video playback are delegated to an external mpv process running in\n\
                 RAM-only mode (no config, no resume history, no disk cache).\n\n\
                 Install mpv (and yt-dlp for YouTube/streams):\n\
                 - Debian / Ubuntu:  sudo apt install mpv yt-dlp\n\
                 - Fedora:           sudo dnf install mpv yt-dlp\n\
                 - Arch Linux:       sudo pacman -S mpv yt-dlp\n\n\
                 Then right-click any video page or link and choose \"Play in mpv (RAM-only)\".\n"
            );
            let encoded = percent_encode(text.as_bytes(), false);
            if let Ok(data_url) = Url::parse(&format!("data:text/plain;charset=utf-8,{encoded}")) {
                self.spawn_tab(data_url, Some("mpv help".into()));
            }
        };
        if url.scheme() != "https" {
            help("HTTPS-only mode refuses non-HTTPS media URLs.");
            return;
        }
        if url.host_str().is_some_and(adblock::is_blocked) {
            help("Blocked by built-in adblocker.");
            return;
        }
        vlog!("[mpv] spawning for {url}");
        let mpv_stderr = if is_verbose() { Stdio::inherit() } else { Stdio::null() };
        let res = Command::new("mpv")
            .args([
                "--no-config",
                "--no-resume-playback",
                "--cache=yes",
                "--cache-on-disk=no",
                "--ytdl-raw-options=no-cache-dir=",
                &format!("--user-agent={}", self.persona.user_agent),
                "--",
                url.as_str(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(mpv_stderr)
            .spawn();
        if let Err(err) = res {
            vlog!("[mpv] spawn failed: {err}");
            help(&err.to_string());
        }
    }

    #[expect(clippy::cast_possible_truncation)]
    fn probe_scroll(&mut self) {
        let now = Instant::now();
        if self
            .last_scroll_probe
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(100))
        {
            return;
        }
        self.last_scroll_probe = Some(now);
        let Some(wv) = self.state.borrow().active_tab().map(|t| t.webview.clone()) else {
            return;
        };
        let state = self.state.clone();
        let window = self.window.clone();
        let target = wv.clone();
        wv.evaluate_javascript(
            "[window.scrollY, document.documentElement.scrollHeight, window.innerHeight]",
            move |res| {
                if let Ok(JSValue::Array(vals)) = res
                    && let [JSValue::Number(y), JSValue::Number(sh), JSValue::Number(vh)] =
                        vals.as_slice()
                {
                    let mut s = state.borrow_mut();
                    if let Some(tab) = s.tabs.iter_mut().find(|t| t.webview == target) {
                        tab.scroll = Some(ScrollInfo {
                            y: *y as f32,
                            scroll_h: *sh as f32,
                            view_h: *vh as f32,
                            updated_at: Instant::now(),
                        });
                    }
                    window.request_redraw();
                }
            },
        );
    }

    fn take_screenshot_to_clipboard(&self) {
        let Some(wv) = self.state.borrow().active_tab().map(|t| t.webview.clone()) else {
            return;
        };
        let proxy = self.waker.0.clone();
        wv.take_screenshot(None, move |res| match res {
            Ok(img) => {
                let _ = proxy.send_event(AppEvent::Screenshot(img));
            }
            Err(err) => vlog!("[screenshot] capture failed: {err:?}"),
        });
    }

    fn wipe_buffers(&mut self) {
        vlog!("[nuke] wiping all tabs, RAM buffers, clipboard, and tearing down Servo for clean re-exec");
        let mut s = self.state.borrow_mut();
        s.context_menu = None;
        s.status_text = None;
        if let Some(mut q) = s.find_query.take() {
            zero_string(&mut q);
        }
        zero_string(&mut s.url_input);
        s.tabs.clear();
        if let Some(cb) = &mut self.clipboard {
            let _ = cb.clear();
        }
        adblock::reset_blocked_count();
    }

    fn apply_actions(&mut self, actions: Vec<ChromeAction>) -> bool {
        let mut nuke = false;
        for action in actions {
            match action {
                ChromeAction::Navigate(raw) => {
                    let url = parse_input(&raw);
                    let mut s = self.state.borrow_mut();
                    let idx = s.active;
                    if let Some(tab) = s.tabs.get_mut(idx) {
                        tab.url = url.clone();
                        tab.webview.load(url);
                    }
                }
                ChromeAction::Back => {
                    if let Some(t) = self.state.borrow().active_tab() {
                        t.webview.go_back(1);
                    }
                }
                ChromeAction::Forward => {
                    if let Some(t) = self.state.borrow().active_tab() {
                        t.webview.go_forward(1);
                    }
                }
                ChromeAction::Reload => {
                    if let Some(t) = self.state.borrow().active_tab() {
                        t.webview.reload();
                    }
                }
                ChromeAction::Home => {
                    if let Some(t) = self.state.borrow().active_tab() {
                        t.webview.load(parse_input(HOME_URL));
                    }
                }
                ChromeAction::NewTab => self.spawn_tab(parse_input(HOME_URL), None),
                ChromeAction::OpenNewTab(url) => self.spawn_tab(url, None),
                ChromeAction::ViewSource(url) => self.spawn_source_tab(url),
                ChromeAction::PlayMpv(url) => self.launch_mpv(&url),
                ChromeAction::Find { query, backwards } => {
                    if !query.is_empty()
                        && let Some(t) = self.state.borrow().active_tab()
                    {
                        let script = format!("window.find({query:?}, false, {backwards}, true)");
                        t.webview.evaluate_javascript(script, |_| {});
                    }
                }
                ChromeAction::PanicNuke => nuke = true,
                ChromeAction::SwitchTab(i) => {
                    self.state.borrow_mut().switch_tab(i);
                    self.window.request_redraw();
                }
                ChromeAction::CloseTab(i) => {
                    if self.state.borrow_mut().close_tab(i) {
                        self.spawn_tab(parse_input(HOME_URL), None);
                    }
                    self.window.request_redraw();
                }
                ChromeAction::Resize(size) => {
                    let mut s = self.state.borrow_mut();
                    let idx = s.active;
                    if let Some(t) = s.tabs.get_mut(idx) {
                        t.webview.resize(size);
                        t.needs_paint = true;
                    }
                }
            }
        }
        nuke
    }

    fn handle_shortcut(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }
        if matches!(event.logical_key, WinitKey::Named(WinitNamedKey::Escape)) {
            let mut s = self.state.borrow_mut();
            if s.context_menu.take().is_some() || s.find_query.take().is_some() {
                self.window.request_redraw();
                return true;
            }
        }
        let cmd = self.mods.control_key() || self.mods.super_key();
        match &event.logical_key {
            WinitKey::Character(c) if cmd && c.eq_ignore_ascii_case("l") => {
                let mut s = self.state.borrow_mut();
                s.focus_url = true;
                s.select_url = true;
            }
            WinitKey::Character(c) if cmd && c.eq_ignore_ascii_case("f") => {
                let mut s = self.state.borrow_mut();
                if s.find_query.is_none() {
                    s.find_query = Some(String::new());
                }
                s.focus_find = true;
            }
            WinitKey::Character(c) if cmd && c.eq_ignore_ascii_case("t") => {
                self.spawn_tab(parse_input(HOME_URL), None);
            }
            WinitKey::Character(c) if cmd && c.eq_ignore_ascii_case("w") => {
                let idx = self.state.borrow().active;
                if self.state.borrow_mut().close_tab(idx) {
                    self.spawn_tab(parse_input(HOME_URL), None);
                }
            }
            WinitKey::Character(c) if cmd && c.eq_ignore_ascii_case("r") => {
                let _ = self.apply_actions(vec![ChromeAction::Reload]);
            }
            WinitKey::Character(c) if cmd && self.mods.shift_key() && c.eq_ignore_ascii_case("s") => {
                self.take_screenshot_to_clipboard();
            }
            WinitKey::Character(c) if cmd && matches!(c.as_str(), "+" | "=") => {
                if let Some(t) = self.state.borrow().active_tab() {
                    t.webview.set_page_zoom((t.webview.page_zoom() + 0.1).min(3.0));
                }
            }
            WinitKey::Character(c) if cmd && c.as_str() == "-" => {
                if let Some(t) = self.state.borrow().active_tab() {
                    t.webview.set_page_zoom((t.webview.page_zoom() - 0.1).max(0.3));
                }
            }
            WinitKey::Character(c) if cmd && c.as_str() == "0" => {
                if let Some(t) = self.state.borrow().active_tab() {
                    t.webview.set_page_zoom(1.0);
                }
            }
            WinitKey::Character(c)
                if cmd && c.len() == 1 && c.as_bytes()[0].is_ascii_digit() && c.as_str() != "0" =>
            {
                let mut s = self.state.borrow_mut();
                if !s.tabs.is_empty() {
                    let n = usize::from(c.as_bytes()[0] - b'1');
                    let idx = if n == 8 { s.tabs.len() - 1 } else { n.min(s.tabs.len() - 1) };
                    s.switch_tab(idx);
                }
            }
            WinitKey::Named(WinitNamedKey::Tab) if cmd => {
                let mut s = self.state.borrow_mut();
                let len = s.tabs.len();
                if len > 1 {
                    let next = if self.mods.shift_key() {
                        (s.active + len - 1) % len
                    } else {
                        (s.active + 1) % len
                    };
                    s.switch_tab(next);
                }
            }
            WinitKey::Named(WinitNamedKey::F5) => {
                let _ = self.apply_actions(vec![ChromeAction::Reload]);
            }
            WinitKey::Named(WinitNamedKey::F11) => {
                let next = if self.window.fullscreen().is_some() {
                    None
                } else {
                    Some(winit::window::Fullscreen::Borderless(None))
                };
                self.window.set_fullscreen(next);
            }
            WinitKey::Named(WinitNamedKey::ArrowLeft) if self.mods.alt_key() => {
                let _ = self.apply_actions(vec![ChromeAction::Back]);
            }
            WinitKey::Named(WinitNamedKey::ArrowRight) if self.mods.alt_key() => {
                let _ = self.apply_actions(vec![ChromeAction::Forward]);
            }
            _ => return false,
        }
        self.window.request_redraw();
        true
    }
}

fn to_servo_key(event: &KeyEvent, mods: ModifiersState) -> KeyboardEvent {
    let key = match &event.logical_key {
        WinitKey::Character(s) => Key::Character(s.to_string()),
        WinitKey::Named(WinitNamedKey::Space) => Key::Character(" ".into()),
        WinitKey::Named(n) => Key::Named(match n {
            WinitNamedKey::Enter => NamedKey::Enter,
            WinitNamedKey::Backspace => NamedKey::Backspace,
            WinitNamedKey::Tab => NamedKey::Tab,
            WinitNamedKey::Escape => NamedKey::Escape,
            WinitNamedKey::Delete => NamedKey::Delete,
            WinitNamedKey::Home => NamedKey::Home,
            WinitNamedKey::End => NamedKey::End,
            WinitNamedKey::PageUp => NamedKey::PageUp,
            WinitNamedKey::PageDown => NamedKey::PageDown,
            WinitNamedKey::ArrowUp => NamedKey::ArrowUp,
            WinitNamedKey::ArrowDown => NamedKey::ArrowDown,
            WinitNamedKey::ArrowLeft => NamedKey::ArrowLeft,
            WinitNamedKey::ArrowRight => NamedKey::ArrowRight,
            _ => NamedKey::Unidentified,
        }),
        _ => Key::Named(NamedKey::Unidentified),
    };
    let mut m = Modifiers::empty();
    m.set(Modifiers::CONTROL, mods.control_key());
    m.set(Modifiers::SHIFT, mods.shift_key());
    m.set(Modifiers::ALT, mods.alt_key());
    m.set(Modifiers::META, mods.super_key());
    let state = if event.state == ElementState::Pressed {
        KeyState::Down
    } else {
        KeyState::Up
    };
    KeyboardEvent::new_without_event(state, key, Code::Unidentified, Location::Standard, m, false, false)
}

enum App {
    Initial(Waker, Vec<Url>),
    Running(Box<Running>),
    Closed { reexec: bool },
}

impl App {
    fn shutdown(&mut self, event_loop: &ActiveEventLoop, reexec: bool) {
        if let Self::Running(r) = self {
            r.wipe_buffers();
            let _ = r.ctx.make_current();
            r.egui.destroy();
        }
        *self = Self::Closed { reexec };
        event_loop.exit();
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Self::Initial(waker, initial_urls) = self else { return };
        let initial_urls = std::mem::take(initial_urls);
        let window = Rc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("GhostFrame [RAM-ONLY]")
                        .with_inner_size(PhysicalSize::new(1280, 800)),
                )
                .expect("window"),
        );
        let win_ctx = Rc::new(
            WindowRenderingContext::new(
                event_loop.display_handle().expect("display"),
                window.window_handle().expect("handle"),
                window.inner_size(),
            )
            .expect("rendering context"),
        );
        let _ = win_ctx.make_current();
        let ctx = Rc::new(win_ctx.offscreen_context(window.inner_size()));
        let egui = EguiGlow::new(event_loop, ctx.glow_gl_api(), None, None, false);
        let (servo, ucm, persona) = build_servo(waker.clone());
        let state = Rc::new(RefCell::new(BrowserState::new(HOME_URL)));
        let delegate = Rc::new(GhostDelegate {
            window: window.clone(),
            ctx: ctx.clone(),
            state: state.clone(),
        });
        let running = Running {
            delegate,
            state,
            ucm,
            servo,
            egui,
            ctx,
            window,
            waker: waker.clone(),
            persona,
            clipboard: None,
            last_scroll_probe: None,
            mods: ModifiersState::empty(),
            mouse: DevicePoint::zero(),
            cursor_x: 0.0,
            cursor_y: 0.0,
        };
        if initial_urls.is_empty() {
            running.spawn_tab(parse_input(HOME_URL), None);
        } else {
            for url in initial_urls {
                running.spawn_tab(url, None);
            }
        }
        *self = Self::Running(Box::new(running));
    }

    fn user_event(&mut self, _: &ActiveEventLoop, event: AppEvent) {
        let Self::Running(r) = self else { return };
        match event {
            AppEvent::Wake => r.servo.spin_event_loop(),
            AppEvent::OpenSource { title, data_url } => r.spawn_tab(data_url, Some(title)),
            AppEvent::Screenshot(img) => {
                let (w, h) = (img.width() as usize, img.height() as usize);
                if r.clipboard.is_none() {
                    r.clipboard = Clipboard::new().ok();
                }
                if let Some(cb) = &mut r.clipboard {
                    let data = ImageData {
                        width: w,
                        height: h,
                        bytes: Cow::Owned(img.into_raw()),
                    };
                    match cb.set_image(data) {
                        Ok(()) => vlog!("[screenshot] copied {w}x{h} to clipboard (RAM-only)"),
                        Err(err) => vlog!("[screenshot] clipboard error: {err}"),
                    }
                } else {
                    vlog!("[screenshot] clipboard unavailable");
                }
            }
        }
    }

    #[expect(clippy::cast_possible_truncation, clippy::too_many_lines)]
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Self::Running(r) = self else { return };
        r.servo.spin_event_loop();

        match event {
            WindowEvent::CloseRequested => {
                self.shutdown(event_loop, false);
                return;
            }
            WindowEvent::ModifiersChanged(m) => {
                r.mods = m.state();
                let _ = r.egui.on_window_event(&r.window, &event);
                return;
            }
            WindowEvent::RedrawRequested => {
                if r.state.borrow().tabs.is_empty() {
                    r.spawn_tab(parse_input(HOME_URL), None);
                }
                let scale = r.window.scale_factor() as f32;
                let mut actions = Vec::new();
                r.egui.run(&r.window, |ui| {
                    actions = chrome::draw(ui, &mut r.state.borrow_mut(), &r.ctx, scale);
                });
                if r.apply_actions(actions) {
                    self.shutdown(event_loop, true);
                    return;
                }
                let _ = r.ctx.make_current();
                r.ctx.parent_context().prepare_for_rendering();
                r.egui.paint(&r.window);
                r.ctx.parent_context().present();
                if r.egui.egui_ctx.has_requested_repaint() {
                    r.window.request_redraw();
                }
                return;
            }
            WindowEvent::KeyboardInput { ref event, .. }
                if event.state == ElementState::Pressed
                    && r.mods.control_key()
                    && r.mods.shift_key()
                    && matches!(event.logical_key, WinitKey::Named(WinitNamedKey::Delete)) =>
            {
                self.shutdown(event_loop, true);
                return;
            }
            WindowEvent::KeyboardInput { ref event, .. } if r.handle_shortcut(event) => return,
            WindowEvent::Resized(new_size) if new_size.width > 0 && new_size.height > 0 => {
                r.ctx.parent_context().resize(new_size);
                r.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let scale = Scale::new(scale_factor as f32);
                for tab in &r.state.borrow().tabs {
                    tab.webview.set_hidpi_scale_factor(scale);
                }
                r.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                r.cursor_x = position.x;
                r.cursor_y = position.y;
            }
            _ => {}
        }

        let scale = r.window.scale_factor();
        let top_px = f64::from(TOOLBAR_HEIGHT) * scale;
        let (menu_open, find_open) = {
            let s = r.state.borrow();
            (s.context_menu.is_some(), s.find_query.is_some())
        };
        let in_find_bar = find_open
            && r.cursor_y < top_px + 60.0 * scale
            && r.cursor_x > f64::from(r.window.inner_size().width) - 300.0 * scale;
        let is_pointer = matches!(
            event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
        );
        let is_key = matches!(event, WindowEvent::KeyboardInput { .. });

        let send_to_egui = if is_pointer {
            r.cursor_y < top_px || menu_open || in_find_bar
        } else if is_key {
            r.egui.egui_ctx.egui_wants_keyboard_input()
        } else {
            true
        };

        if send_to_egui {
            let resp = r.egui.on_window_event(&r.window, &event);
            if resp.repaint || menu_open {
                r.window.request_redraw();
            }
            if is_pointer || is_key {
                return;
            }
        }

        let Some(tab) = r.state.borrow().active_tab().map(|t| t.webview.clone()) else {
            return;
        };
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                r.mouse = DevicePoint::new(position.x as f32, (position.y - top_px) as f32);
                if r.mouse.y >= 0.0 {
                    tab.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                        r.mouse.into(),
                    )));
                }
            }
            WindowEvent::MouseInput { state, button, .. } if r.mouse.y >= 0.0 => {
                if state == ElementState::Pressed {
                    r.egui.egui_ctx.memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                    tab.set_focused(true);
                }
                let btn = match button {
                    MouseButton::Left => ServoMouseButton::Primary,
                    MouseButton::Right => ServoMouseButton::Secondary,
                    MouseButton::Middle => ServoMouseButton::Auxiliary,
                    MouseButton::Back => ServoMouseButton::Back,
                    MouseButton::Forward => ServoMouseButton::Forward,
                    MouseButton::Other(v) => ServoMouseButton::Other(v),
                };
                let act = if state == ElementState::Pressed {
                    MouseButtonAction::Down
                } else {
                    MouseButtonAction::Up
                };
                tab.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                    act,
                    btn,
                    r.mouse.into(),
                )));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y, mode) = match delta {
                    MouseScrollDelta::LineDelta(dx, dy) => (
                        f64::from(dx) * 76.0,
                        f64::from(dy) * 76.0,
                        WheelMode::DeltaLine,
                    ),
                    MouseScrollDelta::PixelDelta(p) => (p.x, p.y, WheelMode::DeltaPixel),
                };
                tab.notify_input_event(InputEvent::Wheel(WheelEvent::new(
                    WheelDelta { x, y, z: 0.0, mode },
                    r.mouse.into(),
                    Modifiers::default(),
                )));
                r.probe_scroll();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let is_scroll_key = event.state == ElementState::Pressed
                    && matches!(
                        event.logical_key,
                        WinitKey::Named(
                            WinitNamedKey::PageUp
                                | WinitNamedKey::PageDown
                                | WinitNamedKey::ArrowUp
                                | WinitNamedKey::ArrowDown
                                | WinitNamedKey::Home
                                | WinitNamedKey::End
                                | WinitNamedKey::Space
                        )
                    );
                tab.notify_input_event(InputEvent::Keyboard(to_servo_key(&event, r.mods)));
                if is_scroll_key {
                    r.probe_scroll();
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let mut initial_urls = Vec::new();
    for arg in std::env::args().skip(1) {
        if arg == "--verbose" || arg == "-v" {
            VERBOSE.store(true, Ordering::Relaxed);
        } else if !arg.starts_with('-') {
            initial_urls.push(parse_input(&arg));
        }
    }
    harden_process();
    if let Err(err) = rustls::crypto::aws_lc_rs::default_provider().install_default() {
        vlog!("[tls] crypto provider install note: {err:?}");
    }
    let event_loop = EventLoop::with_user_event().build().expect("event loop");
    let mut app = App::Initial(Waker(event_loop.create_proxy()), initial_urls);
    if let Err(err) = event_loop.run_app(&mut app) {
        vlog!("[event_loop] exited with error: {err}");
    }
    if matches!(app, App::Closed { reexec: true }) {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            let mut cmd = Command::new("/proc/self/exe");
            if is_verbose() {
                cmd.arg("--verbose");
            }
            let err = cmd.exec();
            vlog!("[nuke] exec failed: {err}");
        }
    }
}
