use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dpi::PhysicalSize;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{
    Area, Button, CentralPanel, Color32, Frame, Key, LayerId, Order, PaintCallback, Panel,
    ScrollArea, TextEdit,
};
use egui_glow::CallbackFn;
use euclid::{Point2D, Rect, Size2D};
use servo::OffscreenRenderingContext;
use url::Url;

use crate::delegate::BrowserState;

pub const TOOLBAR_HEIGHT: f32 = 40.0;

pub enum ChromeAction {
    Navigate(String),
    Back,
    Forward,
    Reload,
    Home,
    NewTab,
    OpenNewTab(Url),
    ViewSource(Url),
    PlayMpv(Url),
    SwitchTab(usize),
    CloseTab(usize),
    Resize(PhysicalSize<u32>),
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines
)]
pub fn draw(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    render_ctx: &Rc<OffscreenRenderingContext>,
    scale: f32,
) -> Vec<ChromeAction> {
    let mut actions = Vec::new();
    let (can_back, can_fwd, loading) = state
        .active_tab()
        .map_or((false, false, false), |t| (t.can_back, t.can_forward, t.loading));

    Panel::top("chrome")
        .exact_size(TOOLBAR_HEIGHT)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if ui.add_enabled(can_back, Button::new("<")).clicked() {
                    actions.push(ChromeAction::Back);
                }
                if ui.add_enabled(can_fwd, Button::new(">")).clicked() {
                    actions.push(ChromeAction::Forward);
                }
                if ui.button(if loading { "X" } else { "R" }).clicked() {
                    actions.push(ChromeAction::Reload);
                }
                if ui.button("H").clicked() {
                    actions.push(ChromeAction::Home);
                }

                let url_resp =
                    ui.add(TextEdit::singleline(&mut state.url_input).desired_width(360.0));
                if state.focus_url {
                    url_resp.request_focus();
                    if state.select_url {
                        if let Some(mut ts) = TextEditState::load(ui.ctx(), url_resp.id) {
                            let len = state.url_input.chars().count();
                            ts.cursor.set_char_range(Some(CCursorRange::two(
                                CCursor::new(0),
                                CCursor::new(len),
                            )));
                            ts.store(ui.ctx(), url_resp.id);
                        }
                        state.select_url = false;
                    }
                    state.focus_url = false;
                }
                if url_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    actions.push(ChromeAction::Navigate(state.url_input.clone()));
                }

                ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, tab) in state.tabs.iter().enumerate() {
                            let label: String = tab.title.chars().take(16).collect();
                            if ui.selectable_label(i == state.active, label).clicked() {
                                actions.push(ChromeAction::SwitchTab(i));
                            }
                            if ui.small_button("x").clicked() {
                                actions.push(ChromeAction::CloseTab(i));
                            }
                        }
                        if ui.button("+").clicked() {
                            actions.push(ChromeAction::NewTab);
                        }
                    });
                });
            });
        });

    let webview_rect = CentralPanel::default()
        .frame(Frame::NONE)
        .show(ui, |ui| ui.max_rect())
        .inner;

    let size = Size2D::new(
        (webview_rect.width() * scale).max(1.0),
        (webview_rect.height() * scale).max(1.0),
    );
    if let Some(tab) = state.active_tab() {
        if tab.webview.size() != size {
            actions.push(ChromeAction::Resize(PhysicalSize::new(
                size.width as u32,
                size.height as u32,
            )));
        }
        tab.webview.paint();
        if let Some(render_to_parent) = render_ctx.render_to_parent_callback() {
            ui.ctx()
                .layer_painter(LayerId::background())
                .add(PaintCallback {
                    rect: webview_rect,
                    callback: Arc::new(CallbackFn::new(move |info, painter| {
                        let clip = info.viewport_in_pixels();
                        let rect = Rect::new(
                            Point2D::new(clip.left_px, clip.from_bottom_px),
                            Size2D::new(clip.width_px, clip.height_px),
                        );
                        render_to_parent(painter.gl(), rect);
                    })),
                });
        }

        // Dynamic auto-hiding overlay scrollbar (visible for 1.2s after scrolling).
        if let Some(s) = tab.scroll
            && s.scroll_h > s.view_h + 1.0
        {
            let age = s.updated_at.elapsed().as_secs_f32();
            if age < 1.2 {
                let fade = ((1.2 - age) / 0.3).clamp(0.0, 1.0);
                let alpha = (fade * 170.0) as u8;
                let track_h = webview_rect.height().max(1.0);
                let thumb_h = (track_h * (s.view_h / s.scroll_h)).clamp(24.0, track_h);
                let max_scroll = (s.scroll_h - s.view_h).max(1.0);
                let frac = (s.y / max_scroll).clamp(0.0, 1.0);
                let top = webview_rect.top() + frac * (track_h - thumb_h);
                let bar = egui::Rect::from_min_max(
                    egui::pos2(webview_rect.right() - 8.0, top),
                    egui::pos2(webview_rect.right() - 2.0, top + thumb_h),
                );
                ui.ctx()
                    .layer_painter(LayerId::new(Order::Foreground, ui.make_persistent_id("sb")))
                    .rect_filled(bar, 3.0, Color32::from_rgba_unmultiplied(140, 140, 140, alpha));
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
    }

    // Floating right-click context menu for links and page background.
    if let Some(menu) = &state.context_menu {
        let pos = menu.pos;
        let link_url = menu.link_url.clone();
        let page_url = menu.page_url.clone();
        let mut close_menu = false;
        let area_resp = Area::new(ui.make_persistent_id("ctx_menu"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    if let Some(u) = &link_url {
                        if ui.button("Open link in new tab").clicked() {
                            actions.push(ChromeAction::OpenNewTab(u.clone()));
                            close_menu = true;
                        }
                        if ui.button("Show link source in new tab").clicked() {
                            actions.push(ChromeAction::ViewSource(u.clone()));
                            close_menu = true;
                        }
                        if ui
                            .button("Play link in mpv (RAM-only)")
                            .on_hover_text(
                                "External player (requires mpv + yt-dlp); plays with zero disk cache",
                            )
                            .clicked()
                        {
                            actions.push(ChromeAction::PlayMpv(u.clone()));
                            close_menu = true;
                        }
                    }
                    if ui.button("Show page source in new tab").clicked() {
                        actions.push(ChromeAction::ViewSource(page_url.clone()));
                        close_menu = true;
                    }
                    if ui
                        .button("Play page in mpv (RAM-only)")
                        .on_hover_text(
                            "External player (requires mpv + yt-dlp); plays with zero disk cache",
                        )
                        .clicked()
                    {
                        actions.push(ChromeAction::PlayMpv(page_url.clone()));
                        close_menu = true;
                    }
                });
            });
        if ui.input(|i| i.pointer.any_pressed()) && !area_resp.response.contains_pointer() {
            close_menu = true;
        }
        if close_menu {
            state.context_menu = None;
        }
    }

    actions
}
