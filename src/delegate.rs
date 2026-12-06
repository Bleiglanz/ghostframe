use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use servo::{
    ConsoleLogLevel, ContextMenu, CreateNewWebViewRequest, EmbedderControl, LoadStatus,
    OffscreenRenderingContext, PermissionRequest, ServoDelegate, ServoError, WebResourceLoad,
    WebView, WebViewDelegate,
};
use url::Url;
use winit::window::Window;

use crate::chrome::TOOLBAR_HEIGHT;
use crate::{adblock, vlog};

pub struct GhostServoDelegate;

impl ServoDelegate for GhostServoDelegate {
    fn notify_error(&self, error: ServoError) {
        vlog!("[servo error] {error:?}");
    }

    fn load_web_resource(&self, load: WebResourceLoad) {
        adblock::maybe_block(load);
    }

    fn show_console_message(&self, level: ConsoleLogLevel, message: String) {
        vlog!("[servo console/{level:?}] {message}");
    }
}

#[derive(Clone, Copy)]
pub struct ScrollInfo {
    pub y: f32,
    pub scroll_h: f32,
    pub view_h: f32,
    pub updated_at: Instant,
}

pub struct ContextMenuState {
    pub pos: egui::Pos2,
    pub link_url: Option<Url>,
    pub page_url: Url,
    _control: ContextMenu,
}

#[expect(clippy::struct_excessive_bools)]
pub struct Tab {
    pub webview: WebView,
    pub title: String,
    pub url: Url,
    pub can_back: bool,
    pub can_forward: bool,
    pub loading: bool,
    pub has_frame: bool,
    pub needs_paint: bool,
    pub scroll: Option<ScrollInfo>,
}

pub struct BrowserState {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub url_input: String,
    pub focus_url: bool,
    pub select_url: bool,
    pub find_query: Option<String>,
    pub focus_find: bool,
    pub status_text: Option<String>,
    pub context_menu: Option<ContextMenuState>,
}

impl BrowserState {
    pub fn new(home_url: &str) -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            url_input: home_url.to_owned(),
            focus_url: false,
            select_url: false,
            find_query: None,
            focus_find: false,
            status_text: None,
            context_menu: None,
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    fn sync_visibility(&self) {
        for (i, tab) in self.tabs.iter().enumerate() {
            if i == self.active {
                tab.webview.show();
                tab.webview.set_focused(true);
            } else {
                tab.webview.set_focused(false);
                tab.webview.hide();
            }
        }
    }

    pub fn push_tab(&mut self, webview: WebView, url: Url, title: Option<String>) {
        let title = title.unwrap_or_else(|| url.host_str().unwrap_or("New Tab").to_owned());
        self.url_input = url.to_string();
        self.status_text = None;
        self.context_menu = None;
        self.tabs.push(Tab {
            webview,
            title,
            url,
            can_back: false,
            can_forward: false,
            loading: true,
            has_frame: false,
            needs_paint: true,
            scroll: None,
        });
        self.active = self.tabs.len() - 1;
        self.sync_visibility();
    }

    pub fn switch_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.active = idx;
            self.tabs[idx].needs_paint = true;
            self.url_input = self.tabs[idx].url.to_string();
            self.status_text = None;
            self.context_menu = None;
            self.sync_visibility();
        }
    }

    pub fn close_tab(&mut self, idx: usize) -> bool {
        if idx < self.tabs.len() {
            self.tabs.remove(idx);
            self.status_text = None;
            self.context_menu = None;
            if self.tabs.is_empty() {
                self.active = 0;
                return true;
            }
            if self.active >= self.tabs.len() {
                self.active = self.tabs.len() - 1;
            }
            self.tabs[self.active].needs_paint = true;
            self.url_input = self.tabs[self.active].url.to_string();
            self.sync_visibility();
        }
        false
    }
}

pub struct GhostDelegate {
    pub window: Rc<Window>,
    pub ctx: Rc<OffscreenRenderingContext>,
    pub state: Rc<RefCell<BrowserState>>,
}

impl WebViewDelegate for GhostDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        let mut s = self.state.borrow_mut();
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.webview == webview) {
            tab.has_frame = true;
            tab.needs_paint = true;
        }
        self.window.request_redraw();
    }

    fn notify_url_changed(&self, webview: WebView, url: Url) {
        let mut s = self.state.borrow_mut();
        if let Some(i) = s.tabs.iter().position(|t| t.webview == webview) {
            s.tabs[i].url = url.clone();
            if i == s.active {
                s.url_input = url.to_string();
            }
        }
        self.window.request_redraw();
    }

    fn notify_page_title_changed(&self, webview: WebView, title: Option<String>) {
        let mut s = self.state.borrow_mut();
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.webview == webview)
            && !tab.title.starts_with("source:")
        {
            tab.title = title
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| tab.url.host_str().unwrap_or("Tab").to_owned());
        }
        self.window.request_redraw();
    }

    fn notify_status_text_changed(&self, webview: WebView, text: Option<String>) {
        let mut s = self.state.borrow_mut();
        if s.active_tab().is_some_and(|t| t.webview == webview) {
            s.status_text = text.filter(|t| !t.trim().is_empty());
            self.window.request_redraw();
        }
    }

    fn notify_history_changed(&self, webview: WebView, entries: Vec<Url>, current: usize) {
        let mut s = self.state.borrow_mut();
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.webview == webview) {
            tab.can_back = current > 0;
            tab.can_forward = current + 1 < entries.len();
        }
        self.window.request_redraw();
    }

    fn notify_load_status_changed(&self, webview: WebView, status: LoadStatus) {
        let mut s = self.state.borrow_mut();
        if let Some(tab) = s.tabs.iter_mut().find(|t| t.webview == webview) {
            tab.loading = status != LoadStatus::Complete;
        }
        self.window.request_redraw();
    }

    fn request_create_new(&self, parent: WebView, request: CreateNewWebViewRequest) {
        let mut builder = request
            .builder(self.ctx.clone())
            .delegate(parent.delegate());
        if let Some(ucm) = parent.user_content_manager() {
            builder = builder.user_content_manager(ucm);
        }
        let wv = builder.build();
        let url = wv
            .url()
            .unwrap_or_else(|| Url::parse("about:blank").expect("valid URL"));
        self.state.borrow_mut().push_tab(wv, url, None);
        self.window.request_redraw();
    }

    fn notify_closed(&self, webview: WebView) {
        let mut s = self.state.borrow_mut();
        if let Some(i) = s.tabs.iter().position(|t| t.webview == webview) {
            s.close_tab(i);
        }
        self.window.request_redraw();
    }

    fn notify_crashed(&self, webview: WebView, reason: String, backtrace: Option<String>) {
        vlog!("[webview crash] url={:?} reason={reason}", webview.url());
        if let Some(bt) = backtrace {
            vlog!("[webview backtrace]\n{bt}");
        }
    }

    fn notify_fullscreen_state_changed(&self, _: WebView, is_fullscreen: bool) {
        self.window.set_fullscreen(if is_fullscreen {
            Some(winit::window::Fullscreen::Borderless(None))
        } else {
            None
        });
    }

    fn request_permission(&self, _: WebView, request: PermissionRequest) {
        vlog!("[permission] denied {:?}", request.feature());
        request.deny();
    }

    fn show_console_message(&self, _: WebView, level: ConsoleLogLevel, message: String) {
        vlog!("[console/{level:?}] {message}");
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn show_embedder_control(&self, webview: WebView, control: EmbedderControl) {
        if let EmbedderControl::ContextMenu(menu) = control {
            let scale = self.window.scale_factor() as f32;
            let p = menu.position().min;
            let pos = egui::pos2(p.x as f32 / scale, p.y as f32 / scale + TOOLBAR_HEIGHT);
            let link_url = menu.element_info().link_url.clone();
            let page_url = webview
                .url()
                .unwrap_or_else(|| Url::parse("about:blank").expect("valid URL"));
            self.state.borrow_mut().context_menu = Some(ContextMenuState {
                pos,
                link_url,
                page_url,
                _control: menu,
            });
            self.window.request_redraw();
        } else {
            vlog!("[control] dropped non-menu embedder control");
        }
        // Drop file pickers/dialogs immediately: zero disk access or download history.
    }

    fn load_web_resource(&self, _: WebView, load: WebResourceLoad) {
        adblock::maybe_block(load);
    }
}
