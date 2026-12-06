#![deny(clippy::all)]
#![warn(clippy::pedantic)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use dpi::PhysicalSize;
use euclid::Size2D;
use servo::{
    OffscreenRenderingContext, RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder,
    WebViewDelegate, WindowRenderingContext,
};
use surfman::{Connection, SurfaceType};
use url::Url;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const HOME_URL: &str = "https://duckduckgo.com";

/// Enforce OS-level guarantees before any heap allocations or network calls occur.
#[cfg(unix)]
fn harden_process_memory() {
    unsafe {
        // 1. Prevent core dumps from ever writing process RAM to disk on crash.
        let zero_limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        libc::setrlimit(libc::RLIMIT_CORE, &zero_limit);

        // 2. Lock current and future memory pages in RAM (prevents swapfile leaks).
        // Fails gracefully if unprivileged RLIMIT_MEMLOCK is too low; verify via /proc/self/status.
        libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE);
    }
}

#[cfg(not(unix))]
fn harden_process_memory() {}

struct Tab {
    id: usize,
    webview: WebView,
    current_url: Url,
    can_go_back: bool,
    can_go_forward: bool,
}

struct EphemeralDelegate;

impl WebViewDelegate for EphemeralDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }
}

struct BrowserApp {
    servo: Option<Servo>,
    window: Option<Arc<Window>>,
    rendering_context: Option<Rc<WindowRenderingContext>>,
    tabs: Vec<Tab>,
    active_tab: usize,
    next_tab_id: usize,
    url_input: String,
    url_bar_focused: bool,
}

impl BrowserApp {
    fn new() -> Self {
        Self {
            servo: None,
            window: None,
            rendering_context: None,
            tabs: Vec::new(),
            active_tab: 0,
            next_tab_id: 1,
            url_input: HOME_URL.to_string(),
            url_bar_focused: false,
        }
    }

    fn spawn_tab(&mut self, url_str: &str) {
        let (Some(servo), Some(ctx)) = (&self.servo, &self.rendering_context) else {
            return;
        };

        let parsed_url = Url::parse(url_str)
            .or_else(|_| Url::parse(&format!("https://{url_str}")))
            .unwrap_or_else(|_| Url::parse(HOME_URL).expect("valid home URL"));

        let delegate = Rc::new(EphemeralDelegate);
        let webview = WebViewBuilder::new(servo, ctx.clone())
            .url(parsed_url.clone())
            .delegate(delegate)
            .build();

        let id = self.next_tab_id;
        self.next_tab_id += 1;

        self.tabs.push(Tab {
            id,
            webview,
            current_url: parsed_url.clone(),
            can_go_back: false,
            can_go_forward: false,
        });
        self.active_tab = self.tabs.len() - 1;
        self.url_input = parsed_url.to_string();
    }

    fn close_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            // Dropping the WebView immediately frees its page state from RAM.
            self.tabs.remove(index);
            if self.tabs.is_empty() {
                self.spawn_tab(HOME_URL);
            } else if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }
        }
    }

    fn navigate_active(&mut self, raw_input: &str) {
        let target = Url::parse(raw_input.trim())
            .or_else(|_| Url::parse(&format!("https://{}", raw_input.trim())))
            .unwrap_or_else(|_| Url::parse(HOME_URL).expect("valid home URL"));

        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.current_url = target.clone();
            tab.webview.load(target);
        }
    }
}

impl ApplicationHandler for BrowserApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("GhostFrame [RAM-ONLY]")
            .with_inner_size(PhysicalSize::new(1280, 800));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create OS window"),
        );

        let size = window.inner_size();
        let connection = Connection::new().expect("failed to open surfman connection");
        let adapter = connection
            .create_adapter()
            .expect("failed to create graphics adapter");
        let surface_type = SurfaceType::Widget {
            native_widget: connection
                .create_native_widget_from_winit_window(&window)
                .expect("failed to bind native widget"),
        };

        let rendering_context = Rc::new(
            WindowRenderingContext::new(&connection, &adapter, surface_type)
                .expect("failed to create WindowRenderingContext"),
        );
        let _ = rendering_context.make_current();

        // Initialize Servo with strictly default/in-memory config (no config_dir on disk).
        let servo = ServoBuilder::default().build();

        self.window = Some(window);
        self.rendering_context = Some(rendering_context);
        self.servo = Some(servo);

        // Open initial Home tab
        self.spawn_tab(HOME_URL);
        let _ = size;
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                // Drop all tabs and Servo engine cleanly so zero state persists.
                self.tabs.clear();
                self.servo.take();
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if let Some(servo) = &self.servo {
                    servo.spin_event_loop();
                }
                if let Some(ctx) = &self.rendering_context {
                    let _ = ctx.present();
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => match logical_key {
                Key::Named(NamedKey::F5) => {
                    if let Some(tab) = self.tabs.get(self.active_tab) {
                        tab.webview.reload();
                    }
                }
                Key::Named(NamedKey::Escape) => {
                    self.url_bar_focused = false;
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn main() {
    harden_process_memory();
    let event_loop = EventLoop::new().expect("failed to initialize event loop");
    let mut app = BrowserApp::new();
    let _ = event_loop.run_app(&mut app);
}