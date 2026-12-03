#![windows_subsystem = "windows"]

use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Application, Bounds, Context, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, StatefulInteractiveElement, Styled, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, px, rgb, size,
};

struct RtlSpikeApp {
    is_rtl: bool,
    is_dark: bool,
    toggle_enabled: bool,
    input_text: String,
    focus_handle: FocusHandle,
}

impl RtlSpikeApp {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            is_rtl: true,
            is_dark: true,
            toggle_enabled: true,
            input_text: String::new(),
            focus_handle: cx.focus_handle(),
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl_or_cmd = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;

        if ctrl_or_cmd && key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                self.input_text.push_str(&text);
                cx.notify();
            }
            return;
        }

        if ctrl_or_cmd && key.eq_ignore_ascii_case("a") {
            return;
        }

        match key {
            "backspace" => {
                self.input_text.pop();
                cx.notify();
            }
            "escape" => {
                self.input_text.clear();
                cx.notify();
            }
            "space" => {
                self.input_text.push(' ');
                cx.notify();
            }
            _ => {
                if let Some(ch) = &event.keystroke.key_char {
                    if !ch.chars().any(|c| c.is_control()) {
                        self.input_text.push_str(ch);
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl Render for RtlSpikeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_rtl = self.is_rtl;
        let is_dark = self.is_dark;
        let is_focused = self.focus_handle.is_focused(window);

        let bg = if is_dark { rgb(0x18181b) } else { rgb(0xf4f4f5) };
        let card_bg = if is_dark { rgb(0x27272a) } else { rgb(0xffffff) };
        let border = if is_dark { rgb(0x3f3f46) } else { rgb(0xd4d4d8) };
        let text_primary = if is_dark { rgb(0xfafafa) } else { rgb(0x18181b) };
        let text_muted = if is_dark { rgb(0xa1a1aa) } else { rgb(0x52525b) };
        let accent = if is_dark { rgb(0xe04f44) } else { rgb(0xc93b31) };
        let input_bg = if is_dark { rgb(0x111113) } else { rgb(0xfafafa) };
        let track_bg = if is_dark { rgb(0x3f3f46) } else { rgb(0xd4d4d8) };

        let row_dir = |container: gpui::Div| -> gpui::Div {
            if is_rtl {
                container.flex_row_reverse()
            } else {
                container.flex_row()
            }
        };

        let align_text = |container: gpui::Div| -> gpui::Div {
            if is_rtl {
                container.items_end()
            } else {
                container.items_start()
            }
        };

        let heading = if is_rtl {
            "مرحبًا بك في BearDL — واجهة أصلية سريعة وخفيفة لتنزيل الوسائط"
        } else {
            "Welcome to BearDL — Fast Native Media Downloader"
        };

        let shaping_sample = if is_rtl {
            "اختبار ربط الحروف العربية والتشكيل والمسافات في محرك GPUI: تنزيل، قائمة الانتظار، الإعدادات."
        } else {
            "Testing text rendering and layout spacing in the GPUI engine: Downloads, Queue, Settings."
        };

        let bidi_status = if is_rtl {
            "اكتمل \u{2066}65%\u{2069} • \u{2066}14.2 MB/s\u{2069} • المتبقي \u{2066}00:42\u{2069}"
        } else {
            "65% Complete • 14.2 MB/s • 00:42 Remaining"
        };

        let bidi_url = if is_rtl {
            "الرابط: \u{2066}https://www.youtube.com/watch?v=dQw4w9WgXcQ\u{2069}"
        } else {
            "URL: https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        };

        let placeholder = if is_rtl {
            "أدخل رابط الوسائط (انقر هنا واكتب أو الصق بـ Ctrl+V)"
        } else {
            "Enter media URL (click here and type or paste with Ctrl+V)"
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .bg(bg)
            .text_color(text_primary)
            // Top bar: Title + Direction/Theme toggles
            .child(
                row_dir(div().flex().items_center().justify_between().gap_3())
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(accent)
                            .child("BearDL — GPUI RTL Spike"),
                    )
                    .child(
                        row_dir(div().flex().items_center().gap_2())
                            .child(
                                div()
                                    .id("toggle-dir")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(accent)
                                    .text_color(rgb(0xffffff))
                                    .text_sm()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.is_rtl = !this.is_rtl;
                                        cx.notify();
                                    }))
                                    .child(if is_rtl {
                                        "الاتجاه: RTL (تبديل إلى LTR)"
                                    } else {
                                        "Direction: LTR (Switch to RTL)"
                                    }),
                            )
                            .child(
                                div()
                                    .id("toggle-theme")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .bg(card_bg)
                                    .border_1()
                                    .border_color(border)
                                    .text_sm()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.is_dark = !this.is_dark;
                                        cx.notify();
                                    }))
                                    .child(if is_dark {
                                        if is_rtl { "الوضع: داكن" } else { "Theme: Dark" }
                                    } else {
                                        if is_rtl { "الوضع: فاتح" } else { "Theme: Light" }
                                    }),
                            ),
                    ),
            )
            // Test 1: Connected Arabic Shaping
            .child(
                align_text(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_4()
                        .rounded_lg()
                        .bg(card_bg)
                        .border_1()
                        .border_color(border),
                )
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(heading),
                )
                .child(div().text_sm().text_color(text_muted).child(shaping_sample)),
            )
            // Test 2: Mixed BiDi Text
            .child(
                align_text(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .p_4()
                        .rounded_lg()
                        .bg(card_bg)
                        .border_1()
                        .border_color(border),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(if is_rtl {
                            "اختبار النصوص المختلطة (BiDi):"
                        } else {
                            "Mixed BiDi Text Test:"
                        }),
                )
                .child(div().text_sm().text_color(text_primary).child(bidi_status))
                .child(div().text_sm().text_color(text_muted).child(bidi_url)),
            )
            // Test 3: Interactive Text Input
            .child(
                align_text(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_4()
                        .rounded_lg()
                        .bg(card_bg)
                        .border_1()
                        .border_color(border),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(if is_rtl {
                            "اختبار مربع الإدخال (اكتب بالعربية/الإنجليزية أو الصق بـ Ctrl+V، وEsc للمسح):"
                        } else {
                            "Input Box Test (type or paste with Ctrl+V, Esc to clear):"
                        }),
                )
                .child(
                    div()
                        .id("url-input")
                        .w_full()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(input_bg)
                        .border_1()
                        .border_color(if is_focused { accent } else { border })
                        .cursor_text()
                        .track_focus(&self.focus_handle)
                        .on_key_down(cx.listener(Self::handle_key_down))
                        .on_click(cx.listener(|this, _, window, cx| {
                            window.focus(&this.focus_handle);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .text_sm()
                                .text_color(if self.input_text.is_empty() {
                                    text_muted
                                } else {
                                    text_primary
                                })
                                .child(if self.input_text.is_empty() {
                                    placeholder.to_string()
                                } else {
                                    self.input_text.clone()
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(text_muted)
                        .child(format!(
                            "{} {}",
                            if is_rtl { "النص الحالي:" } else { "Current text:" },
                            if self.input_text.is_empty() { "—" } else { &self.input_text }
                        )),
                ),
            )
            // Test 4: RTL Row Mirroring
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .rounded_lg()
                    .bg(card_bg)
                    .border_1()
                    .border_color(border)
                    .child(
                        row_dir(div().flex().items_center().justify_between())
                            .child(
                                div()
                                    .text_sm()
                                    .child(if is_rtl {
                                        "مثال صف إعدادات (النص يمينًا والمفتاح يسارًا)"
                                    } else {
                                        "Sample settings row (label left, toggle right)"
                                    }),
                            )
                            .child(
                                div()
                                    .id("sample-toggle")
                                    .w(px(44.))
                                    .h(px(24.))
                                    .rounded_full()
                                    .bg(if self.toggle_enabled { accent } else { track_bg })
                                    .p(px(2.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_end()
                                    .when(
                                        (is_rtl && self.toggle_enabled)
                                            || (!is_rtl && !self.toggle_enabled),
                                        |el| el.justify_start(),
                                    )
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_enabled = !this.toggle_enabled;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .size(px(20.))
                                            .rounded_full()
                                            .bg(rgb(0xffffff)),
                                    ),
                            ),
                    )
                    .child(
                        row_dir(div().flex().items_center().justify_between().gap_3())
                            .child(
                                div()
                                    .text_sm()
                                    .child(if is_rtl {
                                        "تنزيل تجريبي • 65%"
                                    } else {
                                        "Sample download • 65%"
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(240.))
                                    .h(px(8.))
                                    .rounded_full()
                                    .bg(track_bg)
                                    .overflow_hidden()
                                    .flex()
                                    .flex_row()
                                    .when(is_rtl, |el| el.justify_end())
                                    .child(div().w(px(156.)).h_full().bg(accent)),
                            ),
                    ),
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(800.), px(600.)), cx);
        if let Ok(handle) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("BearDL — تجربة العربية وRTL (GPUI Spike)".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(RtlSpikeApp::new),
        ) {
            let _ = handle.update(cx, |_, window, _| {
                window.activate_window();
            });
        }
        cx.activate(true);
    });
}
