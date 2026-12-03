use crate::app::{BearDlApp, SettingsFileTarget};
use crate::i18n::{Strings, history_length_label};
use crate::input::{TextKeyAction, apply_text_keystroke};
use crate::rtl;
use crate::theme::ThemePalette;
use crate::views::queue_list::open_folder_path;
use crate::widgets;
use beardl_core::models::{
    AppSettings, AudioCodec, Browser, FrameRate, HistoryLength, Language, LayoutMode,
    PostProcessor, PostProcessorArgument, PpExecutable, SubtitleFormat, ThemeMode, VideoCodec,
};
use beardl_core::process::resolve_executable;
use gpui::{
    Context, CursorStyle, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    UserInterface,
    Downloads,
    Downloader,
    Converter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    DownloadDir,
    YtdlpPath,
    FfmpegPath,
    DenoPath,
    Aria2cPath,
    ProxyUrl,
    SpeedLimitKib,
    YtdlpDiscoveryArgs,
    YtdlpDownloadArgs,
    PpName,
    PpArgs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolAvailability {
    pub ytdlp_found: bool,
    pub ffmpeg_found: bool,
    pub deno_found: bool,
    pub aria2c_found: bool,
}

pub struct SettingsViewState {
    pub active_tab: SettingsTab,
    pub draft: AppSettings,
    pub download_dir_input: String,
    pub ytdlp_path_input: String,
    pub ffmpeg_path_input: String,
    pub deno_path_input: String,
    pub aria2c_path_input: String,
    pub proxy_url_input: String,
    pub speed_limit_input: String,
    pub ytdlp_discovery_args_input: String,
    pub ytdlp_download_args_input: String,
    pub language: Language,
    pub theme: ThemeMode,
    pub max_concurrent: usize,
    pub download_dir_focus: FocusHandle,
    pub ytdlp_focus: FocusHandle,
    pub ffmpeg_focus: FocusHandle,
    pub deno_focus: FocusHandle,
    pub aria2c_focus: FocusHandle,
    pub proxy_url_focus: FocusHandle,
    pub speed_limit_focus: FocusHandle,
    pub discovery_args_focus: FocusHandle,
    pub download_args_focus: FocusHandle,
    pub pp_form_open: bool,
    pub pp_editing_index: Option<usize>,
    pub pp_name_input: String,
    pub pp_processor: PostProcessor,
    pub pp_executable: PpExecutable,
    pub pp_args_input: String,
    pub pp_name_focus: FocusHandle,
    pub pp_args_focus: FocusHandle,
    pub availability: ToolAvailability,
    pub status_message: Option<(bool, String)>,
}

fn trimmed_optional_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

pub fn max_postprocessing_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .max(1)
}

pub fn build_app_settings_from_draft(
    draft: &AppSettings,
    download_dir_input: &str,
    ytdlp_path_input: &str,
    ffmpeg_path_input: &str,
    deno_path_input: &str,
    aria2c_path_input: &str,
    proxy_url_input: &str,
    speed_limit_input: &str,
    ytdlp_discovery_args_input: &str,
    ytdlp_download_args_input: &str,
    language: Language,
    theme: ThemeMode,
    max_concurrent: usize,
) -> AppSettings {
    let mut next = draft.clone();
    next.download_dir = trimmed_optional_path(download_dir_input)
        .unwrap_or_else(|| AppSettings::default().download_dir);
    next.ytdlp_path = trimmed_optional_path(ytdlp_path_input);
    next.ffmpeg_path = trimmed_optional_path(ffmpeg_path_input);
    next.deno_path = trimmed_optional_path(deno_path_input);
    next.aria2c_path = trimmed_optional_path(aria2c_path_input);
    next.proxy_url = proxy_url_input.trim().to_string();
    if let Ok(parsed_speed) = speed_limit_input.trim().parse::<u32>() {
        next.speed_limit_kib = parsed_speed.clamp(512, 10240);
    }
    next.ytdlp_discovery_args = ytdlp_discovery_args_input.trim().to_string();
    next.ytdlp_download_args = ytdlp_download_args_input.trim().to_string();
    next.language = language;
    next.theme = theme;
    next.max_concurrent_downloads = max_concurrent.clamp(1, 10);
    next.normalized()
}

pub fn save_post_processor_arg(
    base: &AppSettings,
    editing_index: Option<usize>,
    name_input: &str,
    post_processor: PostProcessor,
    executable: PpExecutable,
    args_input: &str,
) -> Option<AppSettings> {
    let name = name_input.trim().to_string();
    let args = args_input.trim().to_string();
    if name.is_empty() || args.is_empty() {
        return None;
    }
    let item = PostProcessorArgument {
        name,
        post_processor,
        executable,
        args,
    };
    let mut next = base.clone();
    if let Some(ix) = editing_index
        && ix < next.post_processor_arguments.len()
    {
        next.post_processor_arguments[ix] = item;
    } else {
        next.post_processor_arguments.push(item);
    }
    Some(next.normalized())
}

pub fn delete_post_processor_arg(base: &AppSettings, ix: usize) -> Option<AppSettings> {
    if ix >= base.post_processor_arguments.len() {
        return None;
    }
    let mut next = base.clone();
    next.post_processor_arguments.remove(ix);
    Some(next.normalized())
}

#[cfg(test)]
pub fn build_app_settings(
    download_dir_input: &str,
    ytdlp_path_input: &str,
    ffmpeg_path_input: &str,
    language: Language,
    theme: ThemeMode,
    max_concurrent: usize,
) -> AppSettings {
    let download_dir = trimmed_optional_path(download_dir_input)
        .unwrap_or_else(|| AppSettings::default().download_dir);

    AppSettings {
        download_dir,
        language,
        theme,
        max_concurrent_downloads: max_concurrent.clamp(1, 10),
        ytdlp_path: trimmed_optional_path(ytdlp_path_input),
        ffmpeg_path: trimmed_optional_path(ffmpeg_path_input),
        ..AppSettings::default()
    }
}

pub fn probe_tool_availability(
    ytdlp_path_input: &str,
    ffmpeg_path_input: &str,
    deno_path_input: &str,
    aria2c_path_input: &str,
) -> ToolAvailability {
    let ytdlp_cfg = trimmed_optional_path(ytdlp_path_input);
    let ffmpeg_cfg = trimmed_optional_path(ffmpeg_path_input);
    let deno_cfg = trimmed_optional_path(deno_path_input);
    let aria2c_cfg = trimmed_optional_path(aria2c_path_input);
    ToolAvailability {
        ytdlp_found: resolve_executable(ytdlp_cfg.as_deref(), "yt-dlp").is_some(),
        ffmpeg_found: resolve_executable(ffmpeg_cfg.as_deref(), "ffmpeg").is_some(),
        deno_found: resolve_executable(deno_cfg.as_deref(), "deno").is_some(),
        aria2c_found: resolve_executable(aria2c_cfg.as_deref(), "aria2c").is_some(),
    }
}

impl SettingsViewState {
    pub fn from_settings(settings: &AppSettings, cx: &mut Context<BearDlApp>) -> Self {
        let mut state = Self {
            active_tab: SettingsTab::UserInterface,
            draft: settings.clone(),
            download_dir_input: String::new(),
            ytdlp_path_input: String::new(),
            ffmpeg_path_input: String::new(),
            deno_path_input: String::new(),
            aria2c_path_input: String::new(),
            proxy_url_input: String::new(),
            speed_limit_input: String::new(),
            ytdlp_discovery_args_input: String::new(),
            ytdlp_download_args_input: String::new(),
            language: settings.language,
            theme: settings.theme,
            max_concurrent: 3,
            download_dir_focus: cx.focus_handle(),
            ytdlp_focus: cx.focus_handle(),
            ffmpeg_focus: cx.focus_handle(),
            deno_focus: cx.focus_handle(),
            aria2c_focus: cx.focus_handle(),
            proxy_url_focus: cx.focus_handle(),
            speed_limit_focus: cx.focus_handle(),
            discovery_args_focus: cx.focus_handle(),
            download_args_focus: cx.focus_handle(),
            pp_form_open: false,
            pp_editing_index: None,
            pp_name_input: String::new(),
            pp_processor: PostProcessor::None,
            pp_executable: PpExecutable::None,
            pp_args_input: String::new(),
            pp_name_focus: cx.focus_handle(),
            pp_args_focus: cx.focus_handle(),
            availability: ToolAvailability {
                ytdlp_found: false,
                ffmpeg_found: false,
                deno_found: false,
                aria2c_found: false,
            },
            status_message: None,
        };
        state.sync_from_settings(settings);
        state.recheck_tools();
        state
    }

    pub fn sync_from_settings(&mut self, settings: &AppSettings) {
        self.draft = settings.clone();
        self.download_dir_input = settings.download_dir.to_string_lossy().into_owned();
        self.ytdlp_path_input = settings
            .ytdlp_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.ffmpeg_path_input = settings
            .ffmpeg_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.deno_path_input = settings
            .deno_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.aria2c_path_input = settings
            .aria2c_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.proxy_url_input = settings.proxy_url.clone();
        self.speed_limit_input = settings.speed_limit_kib.to_string();
        self.ytdlp_discovery_args_input = settings.ytdlp_discovery_args.clone();
        self.ytdlp_download_args_input = settings.ytdlp_download_args.clone();
        self.language = settings.language;
        self.theme = settings.theme;
        self.max_concurrent = settings.max_concurrent_downloads.clamp(1, 10);
    }

    pub fn to_settings(&self) -> AppSettings {
        build_app_settings_from_draft(
            &self.draft,
            &self.download_dir_input,
            &self.ytdlp_path_input,
            &self.ffmpeg_path_input,
            &self.deno_path_input,
            &self.aria2c_path_input,
            &self.proxy_url_input,
            &self.speed_limit_input,
            &self.ytdlp_discovery_args_input,
            &self.ytdlp_download_args_input,
            self.language,
            self.theme,
            self.max_concurrent,
        )
    }

    pub fn recheck_tools(&mut self) {
        self.availability = probe_tool_availability(
            &self.ytdlp_path_input,
            &self.ffmpeg_path_input,
            &self.deno_path_input,
            &self.aria2c_path_input,
        );
    }

    pub fn effective_download_dir(&self) -> PathBuf {
        trimmed_optional_path(&self.download_dir_input)
            .unwrap_or_else(|| AppSettings::default().download_dir)
    }

    pub fn focus_handle_for(&self, field: SettingsField) -> &FocusHandle {
        match field {
            SettingsField::DownloadDir => &self.download_dir_focus,
            SettingsField::YtdlpPath => &self.ytdlp_focus,
            SettingsField::FfmpegPath => &self.ffmpeg_focus,
            SettingsField::DenoPath => &self.deno_focus,
            SettingsField::Aria2cPath => &self.aria2c_focus,
            SettingsField::ProxyUrl => &self.proxy_url_focus,
            SettingsField::SpeedLimitKib => &self.speed_limit_focus,
            SettingsField::YtdlpDiscoveryArgs => &self.discovery_args_focus,
            SettingsField::YtdlpDownloadArgs => &self.download_args_focus,
            SettingsField::PpName => &self.pp_name_focus,
            SettingsField::PpArgs => &self.pp_args_focus,
        }
    }

    pub fn field_mut(&mut self, field: SettingsField) -> &mut String {
        match field {
            SettingsField::DownloadDir => &mut self.download_dir_input,
            SettingsField::YtdlpPath => &mut self.ytdlp_path_input,
            SettingsField::FfmpegPath => &mut self.ffmpeg_path_input,
            SettingsField::DenoPath => &mut self.deno_path_input,
            SettingsField::Aria2cPath => &mut self.aria2c_path_input,
            SettingsField::ProxyUrl => &mut self.proxy_url_input,
            SettingsField::SpeedLimitKib => &mut self.speed_limit_input,
            SettingsField::YtdlpDiscoveryArgs => &mut self.ytdlp_discovery_args_input,
            SettingsField::YtdlpDownloadArgs => &mut self.ytdlp_download_args_input,
            SettingsField::PpName => &mut self.pp_name_input,
            SettingsField::PpArgs => &mut self.pp_args_input,
        }
    }

    pub fn open_new_pp_form(&mut self) {
        self.pp_editing_index = None;
        self.pp_name_input.clear();
        self.pp_processor = PostProcessor::None;
        self.pp_executable = PpExecutable::None;
        self.pp_args_input.clear();
        self.pp_form_open = true;
    }

    pub fn open_edit_pp_form(&mut self, ix: usize) {
        let Some(arg) = self.draft.post_processor_arguments.get(ix).cloned() else {
            return;
        };
        self.pp_editing_index = Some(ix);
        self.pp_name_input = arg.name;
        self.pp_processor = arg.post_processor;
        self.pp_executable = arg.executable;
        self.pp_args_input = arg.args;
        self.pp_form_open = true;
    }

    pub fn cancel_pp_form(&mut self) {
        self.pp_form_open = false;
        self.pp_editing_index = None;
    }

    pub fn is_any_input_focused(&self, window: &Window) -> bool {
        self.download_dir_focus.is_focused(window)
            || self.ytdlp_focus.is_focused(window)
            || self.ffmpeg_focus.is_focused(window)
            || self.deno_focus.is_focused(window)
            || self.aria2c_focus.is_focused(window)
            || self.proxy_url_focus.is_focused(window)
            || self.speed_limit_focus.is_focused(window)
            || self.discovery_args_focus.is_focused(window)
            || self.download_args_focus.is_focused(window)
            || self.pp_name_focus.is_focused(window)
            || self.pp_args_focus.is_focused(window)
    }

    pub fn build_settings_with_saved_pp(&mut self) -> Option<AppSettings> {
        let base = self.to_settings();
        let next = save_post_processor_arg(
            &base,
            self.pp_editing_index,
            &self.pp_name_input,
            self.pp_processor,
            self.pp_executable,
            &self.pp_args_input,
        )?;
        self.pp_form_open = false;
        self.pp_editing_index = None;
        Some(next)
    }

    pub fn build_settings_without_pp(&mut self, ix: usize) -> Option<AppSettings> {
        let base = self.to_settings();
        let next = delete_post_processor_arg(&base, ix)?;
        if self.pp_editing_index == Some(ix) {
            self.cancel_pp_form();
        }
        Some(next)
    }
}

pub fn apply_field_keystroke(
    text: &mut String,
    event: &KeyDownEvent,
    pasted: Option<&str>,
) -> bool {
    matches!(
        apply_text_keystroke(text, &event.keystroke, pasted, false),
        TextKeyAction::Changed | TextKeyAction::Cleared
    )
}

pub fn open_download_folder(path: &Path) {
    open_folder_path(path);
}

fn render_stacked_card_with_icon(
    icon: Option<&'static str>,
    is_rtl: bool,
    palette: &ThemePalette,
    label: &'static str,
    subtitle: Option<&'static str>,
    control: impl IntoElement,
) -> gpui::Div {
    let mut text_col = rtl::align_start(
        is_rtl,
        div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(2.)),
    )
    .child(
        rtl::text_dir(
            is_rtl,
            div()
                .w_full()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.text),
        )
        .child(label),
    );

    if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
        text_col = text_col.child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted)).child(sub),
        );
    }

    let mut header = rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_3());
    if let Some(glyph) = icon {
        header = header.child(widgets::fluent_icon(glyph, 16.0, palette.muted));
    }
    header = header.child(text_col);

    rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(8.))
            .px(px(16.))
            .py(px(12.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border),
    )
    .child(header)
    .child(div().w_full().child(control))
}

fn render_text_input(
    id: &'static str,
    field: SettingsField,
    value: &str,
    placeholder: &'static str,
    focus_handle: &FocusHandle,
    is_ltr_content: bool,
    enabled: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let is_focused = enabled && focus_handle.is_focused(window);

    div()
        .id(id)
        .track_focus(focus_handle)
        .flex_1()
        .min_w(px(0.))
        .min_h(px(34.))
        .px_3()
        .py_1p5()
        .rounded(px(8.))
        .bg(palette.input_bg)
        .border_1()
        .border_color(if is_focused {
            palette.accent
        } else {
            palette.border
        })
        .flex()
        .items_center()
        .when(enabled, |el| {
            el.cursor(CursorStyle::IBeam)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        window.focus(this.settings_view.focus_handle_for(field));
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    let ks = &event.keystroke;
                    let is_paste = ((ks.modifiers.control && !ks.modifiers.alt)
                        || ks.modifiers.platform)
                        && ks.key.eq_ignore_ascii_case("v");
                    let pasted = if is_paste {
                        cx.read_from_clipboard().and_then(|item| item.text())
                    } else {
                        None
                    };

                    let target = this.settings_view.field_mut(field);
                    if apply_field_keystroke(target, event, pasted.as_deref()) {
                        if field == SettingsField::SpeedLimitKib {
                            target.retain(|c| c.is_ascii_digit());
                        }
                        cx.stop_propagation();
                        this.settings_view.status_message = None;
                        cx.notify();
                    }
                }))
        })
        .when(!enabled, |el| el.opacity(0.45))
        .child(if value.is_empty() {
            if is_ltr_content && placeholder.is_ascii() {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_sm()
                    .child(rtl::ltr_chip(placeholder, palette.muted))
                    .into_any_element()
            } else {
                rtl::text_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .text_sm()
                        .text_color(palette.muted)
                        .overflow_hidden()
                        .whitespace_nowrap(),
                )
                .child(placeholder)
                .into_any_element()
            }
        } else if is_ltr_content {
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_sm()
                .child(rtl::ltr_chip(value.to_string(), palette.text))
                .into_any_element()
        } else {
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_sm()
                    .text_color(palette.text)
                    .overflow_hidden()
                    .whitespace_nowrap(),
            )
            .child(value.to_string())
            .into_any_element()
        })
}

fn render_tool_badge(
    found: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
) -> impl IntoElement {
    let (label, fg, bg) = if found {
        (
            strings.tool_available,
            palette.status_success_fg,
            palette.status_success_bg,
        )
    } else {
        (
            strings.tool_missing,
            palette.status_error_fg,
            palette.status_error_bg,
        )
    };
    widgets::status_pill(label, fg, bg)
}

fn render_stepper(
    dec_id: &'static str,
    inc_id: &'static str,
    display_value: String,
    can_dec: bool,
    can_inc: bool,
    enabled: bool,
    palette: &ThemePalette,
    on_dec: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_inc: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .when(!enabled, |el| el.opacity(0.45))
        .child(widgets::secondary_button(
            dec_id,
            "-",
            palette,
            enabled && can_dec,
            on_dec,
        ))
        .child(
            div()
                .min_w(px(52.))
                .min_h(px(34.))
                .px_3()
                .py_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(palette.input_bg)
                .border_1()
                .border_color(palette.border)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(rtl::ltr_chip(display_value, palette.text)),
        )
        .child(widgets::secondary_button(
            inc_id,
            "+",
            palette,
            enabled && can_inc,
            on_inc,
        ))
}

fn render_settings_tab_item(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let hover_bg = palette.subtle_hover;
    div()
        .id(id)
        .px_3()
        .pt_2()
        .pb(px(0.))
        .rounded_t(px(6.))
        .flex()
        .flex_col()
        .items_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            rtl::row_dir(
                is_rtl,
                div().pb(px(7.)).flex().items_center().gap_2(),
            )
            .child(widgets::fluent_icon(
                icon,
                14.0,
                if active {
                    palette.accent
                } else {
                    palette.muted
                },
            ))
            .child(
                div()
                    .text_sm()
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active { palette.text } else { palette.muted })
                    .whitespace_nowrap()
                    .child(label),
            ),
        )
        .child(
            div()
                .w_full()
                .h(px(2.5))
                .rounded_full()
                .bg(if active {
                    palette.accent
                } else {
                    gpui::rgba(0x00000000)
                }),
        )
}

fn render_ui_tab(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.settings_view;
    let viewport = window.viewport_size();
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };

    let theme_variants = [
        (ThemeMode::System, strings.theme_system),
        (ThemeMode::Light, strings.theme_light),
        (ThemeMode::Dark, strings.theme_dark),
    ];
    let theme_idx = theme_variants
        .iter()
        .position(|(m, _)| *m == state.theme)
        .unwrap_or(0);
    let theme_selected_label: SharedString = theme_variants[theme_idx].1.into();
    let theme_items: Vec<widgets::ComboItem> = theme_variants
        .into_iter()
        .map(|(mode, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    this.set_theme(mode, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let layout_variants = [
        (LayoutMode::Modern, strings.layout_modern),
        (LayoutMode::Classic, strings.layout_classic),
    ];
    let layout_idx = layout_variants
        .iter()
        .position(|(m, _)| *m == state.draft.layout_mode)
        .unwrap_or(0);
    let layout_selected_label: SharedString = layout_variants[layout_idx].1.into();
    let layout_items: Vec<widgets::ComboItem> = layout_variants
        .into_iter()
        .map(|(mode, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.layout_mode = mode;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let lang_variants = [
        (Language::Arabic, "العربية"),
        (Language::English, "English"),
    ];
    let lang_idx = lang_variants
        .iter()
        .position(|(l, _)| *l == state.language)
        .unwrap_or(0);
    let lang_selected_label: SharedString = lang_variants[lang_idx].1.into();
    let lang_items: Vec<widgets::ComboItem> = lang_variants
        .into_iter()
        .map(|(lang_val, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    this.set_language(lang_val, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let history_variants = [
        HistoryLength::Never,
        HistoryLength::OneDay,
        HistoryLength::OneWeek,
        HistoryLength::OneMonth,
        HistoryLength::ThreeMonths,
        HistoryLength::SixMonths,
        HistoryLength::OneYear,
        HistoryLength::Forever,
    ];
    let history_idx = history_variants
        .iter()
        .position(|h| *h == state.draft.history_length)
        .unwrap_or(0);
    let history_selected_label: SharedString =
        history_length_label(history_variants[history_idx], lang).into();
    let history_items: Vec<widgets::ComboItem> = history_variants
        .into_iter()
        .map(|hl| {
            widgets::ComboItem::new(
                history_length_label(hl, lang),
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.history_length = hl;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::COLOR_PALETTE),
            strings.theme_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-theme",
                theme_selected_label,
                theme_items,
                Some(theme_idx),
                app.open_dropdown == Some("settings-theme"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-theme", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::MORE),
            strings.layout_mode_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-layout",
                layout_selected_label,
                layout_items,
                Some(layout_idx),
                app.open_dropdown == Some("settings-layout"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-layout", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::GLOBE),
            strings.interface_language,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-language",
                lang_selected_label,
                lang_items,
                Some(lang_idx),
                app.open_dropdown == Some("settings-language"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-language", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-prevent-suspend",
            Some(widgets::icons::SHIELD),
            strings.prevent_suspend,
            Some(strings.prevent_suspend_desc),
            state.draft.prevent_suspend,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.prevent_suspend = !next.prevent_suspend;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-preview-updates",
            Some(widgets::icons::REFRESH),
            strings.allow_preview_updates,
            Some(strings.allow_preview_updates_desc),
            state.draft.allow_preview_updates,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.allow_preview_updates = !next.allow_preview_updates;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::HISTORY),
            strings.history_length_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-history-length",
                history_selected_label,
                history_items,
                Some(history_idx),
                app.open_dropdown == Some("settings-history-length"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-history-length", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
}

fn render_downloads_tab(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.settings_view;
    let viewport = window.viewport_size();

    let vcodec_options = [
        (VideoCodec::Any, strings.codec_any),
        (VideoCodec::Vp9, "VP9"),
        (VideoCodec::Av01, "AV01"),
        (VideoCodec::H264, "H264"),
        (VideoCodec::H265, "H265"),
    ];
    let vcodec_idx = vcodec_options
        .iter()
        .position(|(c, _)| *c == state.draft.preferred_video_codec)
        .unwrap_or(0);
    let vcodec_selected: SharedString = vcodec_options[vcodec_idx].1.into();
    let vcodec_items: Vec<widgets::ComboItem> = vcodec_options
        .into_iter()
        .map(|(codec, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.preferred_video_codec = codec;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let acodec_options = [
        (AudioCodec::Any, strings.codec_any),
        (AudioCodec::Flac, "FLAC"),
        (AudioCodec::Wav, "WAV"),
        (AudioCodec::Opus, "OPUS"),
        (AudioCodec::Aac, "AAC"),
        (AudioCodec::Mp4a, "MP4A"),
        (AudioCodec::Mp3, "MP3"),
        (AudioCodec::Vorbis, "Vorbis"),
    ];
    let acodec_idx = acodec_options
        .iter()
        .position(|(c, _)| *c == state.draft.preferred_audio_codec)
        .unwrap_or(0);
    let acodec_selected: SharedString = acodec_options[acodec_idx].1.into();
    let acodec_items: Vec<widgets::ComboItem> = acodec_options
        .into_iter()
        .map(|(codec, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.preferred_audio_codec = codec;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let sub_options = [
        (SubtitleFormat::Any, strings.codec_any),
        (SubtitleFormat::Vtt, "VTT"),
        (SubtitleFormat::Srt, "SRT"),
        (SubtitleFormat::Ass, "ASS"),
        (SubtitleFormat::Lrc, "LRC"),
    ];
    let sub_idx = sub_options
        .iter()
        .position(|(c, _)| *c == state.draft.preferred_subtitle_format)
        .unwrap_or(0);
    let sub_selected: SharedString = sub_options[sub_idx].1.into();
    let sub_items: Vec<widgets::ComboItem> = sub_options
        .into_iter()
        .map(|(fmt, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.preferred_subtitle_format = fmt;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let fps_options = [
        (FrameRate::Any, strings.codec_any),
        (FrameRate::Fps24, "24fps"),
        (FrameRate::Fps30, "30fps"),
        (FrameRate::Fps60, "60fps"),
    ];
    let fps_idx = fps_options
        .iter()
        .position(|(c, _)| *c == state.draft.preferred_frame_rate)
        .unwrap_or(0);
    let fps_selected: SharedString = fps_options[fps_idx].1.into();
    let fps_items: Vec<widgets::ComboItem> = fps_options
        .into_iter()
        .map(|(fps, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.preferred_frame_rate = fps;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(render_stacked_card_with_icon(
            Some(widgets::icons::FOLDER),
            is_rtl,
            &palette,
            strings.default_download_folder,
            None,
            rtl::row_dir(
                is_rtl,
                div().w_full().flex().items_center().gap_2(),
            )
            .child(render_text_input(
                "settings-download-dir-input",
                SettingsField::DownloadDir,
                &state.download_dir_input,
                strings.download_folder_placeholder,
                &state.download_dir_focus,
                true,
                true,
                is_rtl,
                &palette,
                window,
                cx,
            ))
            .child(widgets::secondary_button(
                "settings-browse-folder-btn",
                strings.browse_label,
                &palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.pick_folder_for_settings(cx);
                }),
            ))
            .child(widgets::secondary_button(
                "settings-open-folder-btn",
                strings.action_open_folder,
                &palette,
                true,
                cx.listener(|this, _, _, _| {
                    this.open_settings_download_folder();
                }),
            )),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-fast-download",
            Some(widgets::icons::SPEED),
            strings.fast_download_label,
            Some(strings.fast_download_desc),
            state.draft.fast_download,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.fast_download = !next.fast_download;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-warn-duplicate",
            Some(widgets::icons::WARNING),
            strings.warn_duplicate_label,
            Some(strings.warn_duplicate_desc),
            state.draft.warn_before_duplicate_download,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.warn_before_duplicate_download = !next.warn_before_duplicate_download;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::DOWNLOAD),
            strings.max_concurrent_downloads,
            None,
            is_rtl,
            &palette,
            render_stepper(
                "settings-concurrent-dec",
                "settings-concurrent-inc",
                state.max_concurrent.to_string(),
                state.max_concurrent > 1,
                state.max_concurrent < 10,
                true,
                &palette,
                cx.listener(|this, _, _, cx| {
                    let next = this.settings_view.max_concurrent.saturating_sub(1).max(1);
                    this.set_max_concurrent(next, cx);
                }),
                cx.listener(|this, _, _, cx| {
                    let next = (this.settings_view.max_concurrent + 1).min(10);
                    this.set_max_concurrent(next, cx);
                }),
            ),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-overwrite-existing",
            Some(widgets::icons::DOCUMENT),
            strings.overwrite_existing_label,
            None,
            state.draft.overwrite_existing_files,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.overwrite_existing_files = !next.overwrite_existing_files;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-limit-characters",
            Some(widgets::icons::TAG),
            strings.limit_characters_label,
            Some(strings.limit_characters_desc),
            state.draft.limit_characters,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.limit_characters = !next.limit_characters;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-include-media-id",
            Some(widgets::icons::LINK),
            strings.include_media_id_label,
            None,
            state.draft.include_media_id_in_title,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.include_media_id_in_title = !next.include_media_id_in_title;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-include-auto-subs",
            Some(widgets::icons::CAPTION),
            strings.include_auto_subtitles_label,
            None,
            state.draft.include_auto_generated_subtitles,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.include_auto_generated_subtitles = !next.include_auto_generated_subtitles;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-include-super-res",
            Some(widgets::icons::IMAGE),
            strings.include_super_resolutions_label,
            None,
            state.draft.include_super_resolutions,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.include_super_resolutions = !next.include_super_resolutions;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::VIDEO),
            strings.preferred_video_codec_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-vcodec",
                vcodec_selected,
                vcodec_items,
                Some(vcodec_idx),
                app.open_dropdown == Some("settings-vcodec"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-vcodec", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::AUDIO),
            strings.preferred_audio_codec_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-acodec",
                acodec_selected,
                acodec_items,
                Some(acodec_idx),
                app.open_dropdown == Some("settings-acodec"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-acodec", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::CAPTION),
            strings.preferred_subtitle_format_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-subfmt",
                sub_selected,
                sub_items,
                Some(sub_idx),
                app.open_dropdown == Some("settings-subfmt"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-subfmt", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::SPEED),
            strings.preferred_frame_rate_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-fps",
                fps_selected,
                fps_items,
                Some(fps_idx),
                app.open_dropdown == Some("settings-fps"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-fps", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
}

fn render_tool_path_card(
    id_prefix: &'static str,
    label: &'static str,
    field: SettingsField,
    value: &str,
    placeholder: &'static str,
    focus_handle: &FocusHandle,
    found: bool,
    is_rtl: bool,
    palette: &ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
    on_browse: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_clear: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let input_id: SharedString = format!("{id_prefix}-input").into();
    let browse_id: SharedString = format!("{id_prefix}-browse").into();
    let clear_id: SharedString = format!("{id_prefix}-clear").into();
    let is_focused = focus_handle.is_focused(window);
    let has_value = !value.trim().is_empty();

    let input_box = div()
        .id(input_id)
        .track_focus(focus_handle)
        .flex_1()
        .min_w(px(0.))
        .min_h(px(34.))
        .px_3()
        .py_1p5()
        .rounded(px(8.))
        .bg(palette.input_bg)
        .border_1()
        .border_color(if is_focused {
            palette.accent
        } else {
            palette.border
        })
        .flex()
        .items_center()
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                window.focus(this.settings_view.focus_handle_for(field));
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
            let ks = &event.keystroke;
            let is_paste = ((ks.modifiers.control && !ks.modifiers.alt) || ks.modifiers.platform)
                && ks.key.eq_ignore_ascii_case("v");
            let pasted = if is_paste {
                cx.read_from_clipboard().and_then(|item| item.text())
            } else {
                None
            };
            let target = this.settings_view.field_mut(field);
            if apply_field_keystroke(target, event, pasted.as_deref()) {
                cx.stop_propagation();
                this.settings_view.status_message = None;
                cx.notify();
            }
        }))
        .child(if value.is_empty() {
            if placeholder.is_ascii() {
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_sm()
                    .child(rtl::ltr_chip(placeholder, palette.muted))
                    .into_any_element()
            } else {
                rtl::text_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .text_sm()
                        .text_color(palette.muted)
                        .overflow_hidden()
                        .whitespace_nowrap(),
                )
                .child(placeholder)
                .into_any_element()
            }
        } else {
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_sm()
                .child(rtl::ltr_chip(value.to_string(), palette.text))
                .into_any_element()
        });

    rtl::align_start(
        is_rtl,
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(12.))
            .px(px(16.))
            .py(px(12.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border),
    )
    .child(
        rtl::row_dir(
            is_rtl,
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_2(),
        )
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.text),
            )
            .child(label),
        )
        .child(render_tool_badge(found, palette, strings)),
    )
    .child(
        rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
            .child(input_box)
            .child(widgets::secondary_button(
                browse_id,
                strings.browse_label,
                palette,
                true,
                on_browse,
            ))
            .child(widgets::secondary_button(
                clear_id,
                strings.action_clear,
                palette,
                has_value,
                on_clear,
            )),
    )
}

fn render_downloader_tab(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.settings_view;
    let viewport = window.viewport_size();
    let speed_enabled = state.draft.limit_speed;
    let current_speed = state.draft.speed_limit_kib.clamp(512, 10240);
    let aria_enabled = state.draft.use_aria;
    let aria_conns = state.draft.aria_max_connections_per_server.clamp(1, 16);
    let aria_split = state.draft.aria_min_split_size_mib.clamp(1, 1024);

    let browser_options = [
        (Browser::None, strings.browser_none),
        (Browser::Chrome, "Chrome"),
        (Browser::Edge, "Edge"),
        (Browser::Firefox, "Firefox"),
        (Browser::Brave, "Brave"),
        (Browser::Chromium, "Chromium"),
        (Browser::Opera, "Opera"),
        (Browser::Vivaldi, "Vivaldi"),
        (Browser::Whale, "Whale"),
    ];
    let browser_idx = browser_options
        .iter()
        .position(|(b, _)| *b == state.draft.cookies_browser)
        .unwrap_or(0);
    let browser_selected: SharedString = browser_options[browser_idx].1.into();
    let browser_items: Vec<widgets::ComboItem> = browser_options
        .into_iter()
        .map(|(browser, lbl)| {
            widgets::ComboItem::new(
                lbl,
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.cookies_browser = browser;
                    this.update_app_settings(next, cx);
                    this.close_dropdown(cx);
                }),
            )
        })
        .collect();

    let speed_control = rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
        .child(widgets::secondary_button(
            "settings-speed-dec",
            "-",
            &palette,
            speed_enabled && current_speed > 512,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.speed_limit_kib = next.speed_limit_kib.saturating_sub(512).max(512);
                this.update_app_settings(next, cx);
            }),
        ))
        .child(
            div().w(px(96.)).child(render_text_input(
                "settings-speed-limit-input",
                SettingsField::SpeedLimitKib,
                &state.speed_limit_input,
                "1024",
                &state.speed_limit_focus,
                true,
                speed_enabled,
                is_rtl,
                &palette,
                window,
                cx,
            )),
        )
        .child(widgets::secondary_button(
            "settings-speed-inc",
            "+",
            &palette,
            speed_enabled && current_speed < 10240,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.speed_limit_kib = (next.speed_limit_kib + 512).min(10240);
                this.update_app_settings(next, cx);
            }),
        ));

    let cookies_display = match &state.draft.cookies_path {
        Some(path) => div()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_sm()
            .child(rtl::ltr_chip(
                path.to_string_lossy().into_owned(),
                palette.text,
            ))
            .into_any_element(),
        None => rtl::text_dir(
            is_rtl,
            div()
                .flex_1()
                .min_w(px(0.))
                .text_sm()
                .text_color(palette.muted),
        )
        .child(strings.no_file_selected)
        .into_any_element(),
    };

    let aria_children = vec![
        widgets::expander_item_row(
            strings.aria_max_connections_label,
            None,
            is_rtl,
            &palette,
            render_stepper(
                "settings-aria-conn-dec",
                "settings-aria-conn-inc",
                aria_conns.to_string(),
                aria_conns > 1,
                aria_conns < 16,
                aria_enabled,
                &palette,
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.aria_max_connections_per_server =
                        next.aria_max_connections_per_server.saturating_sub(1).max(1);
                    this.update_app_settings(next, cx);
                }),
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.aria_max_connections_per_server =
                        (next.aria_max_connections_per_server + 1).min(16);
                    this.update_app_settings(next, cx);
                }),
            ),
        )
        .when(!aria_enabled, |el| el.opacity(0.6))
        .into_any_element(),
        widgets::expander_item_row(
            strings.aria_min_split_size_label,
            None,
            is_rtl,
            &palette,
            render_stepper(
                "settings-aria-split-dec",
                "settings-aria-split-inc",
                aria_split.to_string(),
                aria_split > 1,
                aria_split < 1024,
                aria_enabled,
                &palette,
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.aria_min_split_size_mib =
                        next.aria_min_split_size_mib.saturating_sub(1).max(1);
                    this.update_app_settings(next, cx);
                }),
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.aria_min_split_size_mib =
                        (next.aria_min_split_size_mib + 1).min(1024);
                    this.update_app_settings(next, cx);
                }),
            ),
        )
        .when(!aria_enabled, |el| el.opacity(0.6))
        .into_any_element(),
    ];

    let advanced_title = if is_rtl {
        "الإعدادات المتقدمة ومسارات الأدوات"
    } else {
        "Advanced & Executable Paths"
    };
    let advanced_subtitle = if is_rtl {
        "وسائط yt-dlp المخصصة ومسارات yt-dlp وFFmpeg وDeno وaria2c"
    } else {
        "Custom yt-dlp arguments and tool executable paths"
    };
    let advanced_children = vec![
        rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1p5())
            .child(
                rtl::text_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text),
                )
                .child(strings.ytdlp_discovery_args_label),
            )
            .child(render_text_input(
                "settings-discovery-args-input",
                SettingsField::YtdlpDiscoveryArgs,
                &state.ytdlp_discovery_args_input,
                "--no-warnings",
                &state.discovery_args_focus,
                true,
                true,
                is_rtl,
                &palette,
                window,
                cx,
            ))
            .into_any_element(),
        rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1p5())
            .child(
                rtl::text_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text),
                )
                .child(strings.ytdlp_download_args_label),
            )
            .child(render_text_input(
                "settings-download-args-input",
                SettingsField::YtdlpDownloadArgs,
                &state.ytdlp_download_args_input,
                "--retries 10",
                &state.download_args_focus,
                true,
                true,
                is_rtl,
                &palette,
                window,
                cx,
            ))
            .into_any_element(),
        render_tool_path_card(
            "settings-ytdlp-path",
            strings.ytdlp_path_label,
            SettingsField::YtdlpPath,
            &state.ytdlp_path_input,
            strings.ytdlp_path_placeholder,
            &state.ytdlp_focus,
            state.availability.ytdlp_found,
            is_rtl,
            &palette,
            strings,
            window,
            cx,
            cx.listener(|this, _, _, cx| {
                this.pick_file_for_settings(SettingsFileTarget::Ytdlp, cx);
            }),
            cx.listener(|this, _, _, cx| {
                this.settings_view.ytdlp_path_input.clear();
                let mut next = this.settings_view.to_settings();
                next.ytdlp_path = None;
                this.update_app_settings(next, cx);
            }),
        )
        .into_any_element(),
        render_tool_path_card(
            "settings-ffmpeg-path",
            strings.ffmpeg_path_label,
            SettingsField::FfmpegPath,
            &state.ffmpeg_path_input,
            strings.ffmpeg_path_placeholder,
            &state.ffmpeg_focus,
            state.availability.ffmpeg_found,
            is_rtl,
            &palette,
            strings,
            window,
            cx,
            cx.listener(|this, _, _, cx| {
                this.pick_file_for_settings(SettingsFileTarget::Ffmpeg, cx);
            }),
            cx.listener(|this, _, _, cx| {
                this.settings_view.ffmpeg_path_input.clear();
                let mut next = this.settings_view.to_settings();
                next.ffmpeg_path = None;
                this.update_app_settings(next, cx);
            }),
        )
        .into_any_element(),
        render_tool_path_card(
            "settings-deno-path",
            strings.deno_path_label,
            SettingsField::DenoPath,
            &state.deno_path_input,
            "deno",
            &state.deno_focus,
            state.availability.deno_found,
            is_rtl,
            &palette,
            strings,
            window,
            cx,
            cx.listener(|this, _, _, cx| {
                this.pick_file_for_settings(SettingsFileTarget::Deno, cx);
            }),
            cx.listener(|this, _, _, cx| {
                this.settings_view.deno_path_input.clear();
                let mut next = this.settings_view.to_settings();
                next.deno_path = None;
                this.update_app_settings(next, cx);
            }),
        )
        .into_any_element(),
        render_tool_path_card(
            "settings-aria2c-path",
            strings.aria2c_path_label,
            SettingsField::Aria2cPath,
            &state.aria2c_path_input,
            "aria2c",
            &state.aria2c_focus,
            state.availability.aria2c_found,
            is_rtl,
            &palette,
            strings,
            window,
            cx,
            cx.listener(|this, _, _, cx| {
                this.pick_file_for_settings(SettingsFileTarget::Aria2c, cx);
            }),
            cx.listener(|this, _, _, cx| {
                this.settings_view.aria2c_path_input.clear();
                let mut next = this.settings_view.to_settings();
                next.aria2c_path = None;
                this.update_app_settings(next, cx);
            }),
        )
        .into_any_element(),
        rtl::row_dir(is_rtl, div().w_full().flex().items_center())
            .child(widgets::secondary_button(
                "settings-recheck-btn",
                strings.recheck,
                &palette,
                true,
                cx.listener(|this, _, _, cx| {
                    this.recheck_settings_tools(cx);
                }),
            ))
            .into_any_element(),
    ];

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(widgets::settings_toggle_card_with_icon(
            "settings-use-part-files",
            Some(widgets::icons::DOCUMENT),
            strings.use_part_files_label,
            None,
            state.draft.use_part_files,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.use_part_files = !next.use_part_files;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-sponsor-block",
            Some(widgets::icons::SHIELD),
            strings.sponsor_block_label,
            Some(strings.sponsor_block_desc),
            state.draft.youtube_sponsor_block,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.youtube_sponsor_block = !next.youtube_sponsor_block;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-limit-speed",
            Some(widgets::icons::SPEED),
            strings.limit_speed_label,
            None,
            speed_enabled,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.limit_speed = !next.limit_speed;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(
            widgets::settings_card_with_icon(
                Some(widgets::icons::SPEED),
                strings.speed_limit_kib_label,
                None,
                is_rtl,
                &palette,
                speed_control,
            )
            .when(!speed_enabled, |el| el.opacity(0.6)),
        )
        .child(render_stacked_card_with_icon(
            Some(widgets::icons::LINK),
            is_rtl,
            &palette,
            strings.proxy_url_label,
            None,
            render_text_input(
                "settings-proxy-url-input",
                SettingsField::ProxyUrl,
                &state.proxy_url_input,
                strings.proxy_url_placeholder,
                &state.proxy_url_focus,
                true,
                true,
                is_rtl,
                &palette,
                window,
                cx,
            ),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::GLOBE),
            strings.cookies_browser_label,
            None,
            is_rtl,
            &palette,
            widgets::combo_box(
                "settings-browser",
                browser_selected,
                browser_items,
                Some(browser_idx),
                app.open_dropdown == Some("settings-browser"),
                is_rtl,
                true,
                180.0,
                viewport,
                &palette,
                cx.listener(|this, _, _, cx| {
                    this.toggle_dropdown("settings-browser", cx);
                }),
                cx.listener(|this, _, _, cx| {
                    this.close_dropdown(cx);
                }),
            ),
        ))
        .child(render_stacked_card_with_icon(
            Some(widgets::icons::DOCUMENT),
            is_rtl,
            &palette,
            strings.cookies_file_label,
            None,
            rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(34.))
                        .px_3()
                        .py_1p5()
                        .rounded(px(8.))
                        .bg(palette.input_bg)
                        .border_1()
                        .border_color(palette.border)
                        .flex()
                        .items_center()
                        .child(cookies_display),
                )
                .child(widgets::secondary_button(
                    "settings-cookies-browse",
                    strings.select_cookies_file,
                    &palette,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.pick_file_for_settings(SettingsFileTarget::Cookies, cx);
                    }),
                ))
                .child(widgets::secondary_button(
                    "settings-cookies-clear",
                    strings.clear_cookies_file,
                    &palette,
                    state.draft.cookies_path.is_some(),
                    cx.listener(|this, _, _, cx| {
                        let mut next = this.settings_view.to_settings();
                        next.cookies_path = None;
                        this.update_app_settings(next, cx);
                    }),
                )),
        ))
        .child(widgets::settings_expander_card(
            "aria",
            Some(widgets::icons::CLOUD_DOWNLOAD),
            strings.use_aria_label,
            Some(strings.use_aria_desc),
            app.settings_exp_aria,
            is_rtl,
            &palette,
            Some(
                widgets::toggle_pill(
                    "settings-use-aria",
                    aria_enabled,
                    is_rtl,
                    &palette,
                    true,
                    cx.listener(|this, _, _, cx| {
                        let mut next = this.settings_view.to_settings();
                        next.use_aria = !next.use_aria;
                        if next.use_aria {
                            this.settings_exp_aria = true;
                        }
                        this.update_app_settings(next, cx);
                    }),
                )
                .into_any_element(),
            ),
            cx.listener(|this, _, _, cx| {
                this.settings_exp_aria = !this.settings_exp_aria;
                cx.notify();
            }),
            aria_children,
        ))
        .child(widgets::settings_expander_card(
            "downloader-advanced",
            Some(widgets::icons::CODE),
            advanced_title,
            Some(advanced_subtitle),
            app.settings_exp_advanced,
            is_rtl,
            &palette,
            None,
            cx.listener(|this, _, _, cx| {
                this.settings_exp_advanced = !this.settings_exp_advanced;
                cx.notify();
            }),
            advanced_children,
        ))
}

fn render_converter_tab(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.settings_view;
    let viewport = window.viewport_size();
    let max_threads = max_postprocessing_threads();
    let threads = state.draft.postprocessing_threads.clamp(1, max_threads);
    let embed_metadata = state.draft.embed_metadata;
    let embed_thumbnails = state.draft.embed_thumbnails;

    let metadata_children = vec![widgets::expander_item_row(
        strings.remove_source_data_label,
        None,
        is_rtl,
        &palette,
        widgets::toggle_pill(
            "settings-remove-source-data",
            state.draft.remove_source_data,
            is_rtl,
            &palette,
            embed_metadata,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.remove_source_data = !next.remove_source_data;
                this.update_app_settings(next, cx);
            }),
        ),
    )
    .when(!embed_metadata, |el| el.opacity(0.6))
    .into_any_element()];

    let thumbnail_children = vec![widgets::expander_item_row(
        strings.crop_audio_thumbnails_label,
        None,
        is_rtl,
        &palette,
        widgets::toggle_pill(
            "settings-crop-audio-thumbs",
            state.draft.crop_audio_thumbnails,
            is_rtl,
            &palette,
            embed_thumbnails,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.crop_audio_thumbnails = !next.crop_audio_thumbnails;
                this.update_app_settings(next, cx);
            }),
        ),
    )
    .when(!embed_thumbnails, |el| el.opacity(0.6))
    .into_any_element()];

    let mut col = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(widgets::settings_toggle_card_with_icon(
            "settings-translate-metadata",
            Some(widgets::icons::GLOBE),
            strings.translate_metadata_label,
            None,
            state.draft.translate_metadata_and_chapters,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.translate_metadata_and_chapters = !next.translate_metadata_and_chapters;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_expander_card(
            "metadata",
            Some(widgets::icons::TAG),
            strings.embed_metadata_label,
            None,
            app.settings_exp_metadata,
            is_rtl,
            &palette,
            Some(
                widgets::toggle_pill(
                    "settings-embed-metadata",
                    embed_metadata,
                    is_rtl,
                    &palette,
                    true,
                    cx.listener(|this, _, _, cx| {
                        let mut next = this.settings_view.to_settings();
                        next.embed_metadata = !next.embed_metadata;
                        if next.embed_metadata {
                            this.settings_exp_metadata = true;
                        }
                        this.update_app_settings(next, cx);
                    }),
                )
                .into_any_element(),
            ),
            cx.listener(|this, _, _, cx| {
                this.settings_exp_metadata = !this.settings_exp_metadata;
                cx.notify();
            }),
            metadata_children,
        ))
        .child(widgets::settings_expander_card(
            "thumbnails",
            Some(widgets::icons::IMAGE),
            strings.embed_thumbnails_label,
            None,
            app.settings_exp_thumbnails,
            is_rtl,
            &palette,
            Some(
                widgets::toggle_pill(
                    "settings-embed-thumbnails",
                    embed_thumbnails,
                    is_rtl,
                    &palette,
                    true,
                    cx.listener(|this, _, _, cx| {
                        let mut next = this.settings_view.to_settings();
                        next.embed_thumbnails = !next.embed_thumbnails;
                        if next.embed_thumbnails {
                            this.settings_exp_thumbnails = true;
                        }
                        this.update_app_settings(next, cx);
                    }),
                )
                .into_any_element(),
            ),
            cx.listener(|this, _, _, cx| {
                this.settings_exp_thumbnails = !this.settings_exp_thumbnails;
                cx.notify();
            }),
            thumbnail_children,
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-embed-chapters",
            Some(widgets::icons::DOCUMENT),
            strings.embed_chapters_label,
            None,
            state.draft.embed_chapters,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.embed_chapters = !next.embed_chapters;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_toggle_card_with_icon(
            "settings-embed-subtitles",
            Some(widgets::icons::CAPTION),
            strings.embed_subtitles_label,
            None,
            state.draft.embed_subtitles,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.embed_subtitles = !next.embed_subtitles;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(widgets::settings_card_with_icon(
            Some(widgets::icons::SPEED),
            strings.postprocessing_threads_label,
            None,
            is_rtl,
            &palette,
            render_stepper(
                "settings-pp-threads-dec",
                "settings-pp-threads-inc",
                threads.to_string(),
                threads > 1,
                threads < max_threads,
                true,
                &palette,
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.postprocessing_threads =
                        next.postprocessing_threads.saturating_sub(1).max(1);
                    this.update_app_settings(next, cx);
                }),
                cx.listener(move |this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.postprocessing_threads = (next.postprocessing_threads + 1).min(max_threads);
                    this.update_app_settings(next, cx);
                }),
            ),
        ))
        .child(
            rtl::row_dir(
                is_rtl,
                div()
                    .w_full()
                    .pt_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2(),
            )
            .child(
                rtl::row_dir(is_rtl, div().flex().items_center().gap_2())
                    .child(widgets::fluent_icon(
                        widgets::icons::CODE,
                        15.0,
                        palette.muted,
                    ))
                    .child(
                        rtl::text_dir(
                            is_rtl,
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.text),
                        )
                        .child(strings.post_processor_args_label),
                    ),
            )
            .child(widgets::secondary_button(
                "settings-pp-add-btn",
                format!("+ {}", strings.pp_add_arg),
                &palette,
                true,
                cx.listener(|this, _, window, cx| {
                    this.close_dropdown(cx);
                    if this.settings_view.pp_form_open && this.settings_view.pp_editing_index.is_none()
                    {
                        this.settings_view.cancel_pp_form();
                    } else {
                        this.settings_view.open_new_pp_form();
                        window.focus(&this.settings_view.pp_name_focus);
                    }
                    cx.notify();
                }),
            )),
        );

    if state.pp_form_open {
        let processors = [
            (PostProcessor::None, strings.browser_none),
            (PostProcessor::Merger, "Merger"),
            (PostProcessor::ModifyChapters, "ModifyChapters"),
            (PostProcessor::SplitChapters, "SplitChapters"),
            (PostProcessor::ExtractAudio, "ExtractAudio"),
            (PostProcessor::VideoRemuxer, "VideoRemuxer"),
            (PostProcessor::VideoConverter, "VideoConverter"),
            (PostProcessor::Metadata, "Metadata"),
            (PostProcessor::EmbedSubtitle, "EmbedSubtitle"),
            (PostProcessor::EmbedThumbnail, "EmbedThumbnail"),
            (PostProcessor::SubtitlesConverter, "SubtitlesConverter"),
            (PostProcessor::ThumbnailsConverter, "ThumbnailsConverter"),
            (PostProcessor::FixupStretched, "FixupStretched"),
            (PostProcessor::FixupM4a, "FixupM4a"),
            (PostProcessor::FixupM3u8, "FixupM3u8"),
            (PostProcessor::FixupTimestamp, "FixupTimestamp"),
            (PostProcessor::FixupDuration, "FixupDuration"),
        ];
        let proc_idx = processors
            .iter()
            .position(|(p, _)| *p == state.pp_processor)
            .unwrap_or(0);
        let proc_selected: SharedString = processors[proc_idx].1.into();
        let proc_items: Vec<widgets::ComboItem> = processors
            .into_iter()
            .map(|(proc_val, lbl)| {
                widgets::ComboItem::new(
                    lbl,
                    cx.listener(move |this, _, _, cx| {
                        this.settings_view.pp_processor = proc_val;
                        this.close_dropdown(cx);
                        cx.notify();
                    }),
                )
            })
            .collect();

        let executables = [
            (PpExecutable::None, strings.browser_none),
            (PpExecutable::AtomicParsley, "AtomicParsley"),
            (PpExecutable::FFmpeg, "ffmpeg"),
            (PpExecutable::FFprobe, "ffprobe"),
        ];
        let exe_idx = executables
            .iter()
            .position(|(e, _)| *e == state.pp_executable)
            .unwrap_or(0);
        let exe_selected: SharedString = executables[exe_idx].1.into();
        let exe_items: Vec<widgets::ComboItem> = executables
            .into_iter()
            .map(|(exe_val, lbl)| {
                widgets::ComboItem::new(
                    lbl,
                    cx.listener(move |this, _, _, cx| {
                        this.settings_view.pp_executable = exe_val;
                        this.close_dropdown(cx);
                        cx.notify();
                    }),
                )
            })
            .collect();

        let can_save_pp = !state.pp_name_input.trim().is_empty()
            && !state.pp_args_input.trim().is_empty();

        col = col.child(
            rtl::align_start(
                is_rtl,
                div()
                    .w_full()
                    .p_4()
                    .rounded(px(8.))
                    .bg(palette.card_bg)
                    .border_1()
                    .border_color(palette.accent_subtle_border)
                    .flex()
                    .flex_col()
                    .gap_3(),
            )
            .child(
                rtl::text_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text),
                )
                .child(if state.pp_editing_index.is_some() {
                    strings.pp_edit_arg
                } else {
                    strings.pp_add_arg
                }),
            )
            .child(
                rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
                    .child(
                        rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                            .child(strings.pp_name_label),
                    )
                    .child(
                        div().w_full().child(render_text_input(
                            "settings-pp-name-input",
                            SettingsField::PpName,
                            &state.pp_name_input,
                            strings.pp_name_label,
                            &state.pp_name_focus,
                            false,
                            true,
                            is_rtl,
                            &palette,
                            window,
                            cx,
                        )),
                    ),
            )
            .child(widgets::settings_card_with_icon(
                Some(widgets::icons::CODE),
                strings.pp_processor_label,
                None,
                is_rtl,
                &palette,
                widgets::combo_box(
                    "settings-pp-processor",
                    proc_selected,
                    proc_items,
                    Some(proc_idx),
                    app.open_dropdown == Some("settings-pp-processor"),
                    is_rtl,
                    true,
                    200.0,
                    viewport,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_dropdown("settings-pp-processor", cx);
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.close_dropdown(cx);
                    }),
                ),
            ))
            .child(widgets::settings_card_with_icon(
                Some(widgets::icons::SETTINGS),
                strings.pp_executable_label,
                None,
                is_rtl,
                &palette,
                widgets::combo_box(
                    "settings-pp-executable",
                    exe_selected,
                    exe_items,
                    Some(exe_idx),
                    app.open_dropdown == Some("settings-pp-executable"),
                    is_rtl,
                    true,
                    200.0,
                    viewport,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_dropdown("settings-pp-executable", cx);
                    }),
                    cx.listener(|this, _, _, cx| {
                        this.close_dropdown(cx);
                    }),
                ),
            ))
            .child(
                rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
                    .child(
                        rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                            .child(strings.pp_args_label),
                    )
                    .child(
                        div().w_full().child(render_text_input(
                            "settings-pp-args-input",
                            SettingsField::PpArgs,
                            &state.pp_args_input,
                            "-c:v copy",
                            &state.pp_args_focus,
                            true,
                            true,
                            is_rtl,
                            &palette,
                            window,
                            cx,
                        )),
                    ),
            )
            .child(
                rtl::row_dir(is_rtl, div().w_full().flex().items_center().gap_2())
                    .child(widgets::primary_button(
                        "settings-pp-save-btn",
                        strings.action_save,
                        &palette,
                        can_save_pp,
                        cx.listener(|this, _, _, cx| {
                            if let Some(next) = this.settings_view.build_settings_with_saved_pp() {
                                this.update_app_settings(next, cx);
                            }
                        }),
                    ))
                    .child(widgets::secondary_button(
                        "settings-pp-cancel-btn",
                        strings.action_cancel,
                        &palette,
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.settings_view.cancel_pp_form();
                            this.close_dropdown(cx);
                            cx.notify();
                        }),
                    )),
            ),
        );
    }

    if state.draft.post_processor_arguments.is_empty() {
        col = col.child(
            rtl::align_start(
                is_rtl,
                div()
                    .w_full()
                    .p_4()
                    .rounded(px(8.))
                    .bg(palette.card_bg)
                    .border_1()
                    .border_color(palette.border),
            )
            .child(
                rtl::text_dir(is_rtl, div().w_full().text_sm().text_color(palette.muted))
                    .child(strings.pp_empty),
            ),
        );
    } else {
        for (ix, arg) in state.draft.post_processor_arguments.iter().enumerate() {
            let preview = arg.to_ytdlp_arg();
            col = col.child(
                rtl::row_dir(
                    is_rtl,
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .p_3()
                        .rounded(px(8.))
                        .bg(palette.card_bg)
                        .border_1()
                        .border_color(palette.border),
                )
                .id(("settings-pp-item", ix))
                .child(
                    rtl::align_start(
                        is_rtl,
                        div().flex_1().min_w(px(0.)).flex().flex_col().gap_1(),
                    )
                    .child(
                        rtl::text_dir(
                            is_rtl,
                            div()
                                .w_full()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.text),
                        )
                        .child(arg.name.clone()),
                    )
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_xs()
                            .child(rtl::ltr_chip(preview, palette.muted)),
                    ),
                )
                .child(
                    rtl::row_dir(is_rtl, div().flex().items_center().gap_2().flex_shrink_0())
                        .child(widgets::secondary_button(
                            ("settings-pp-edit", ix),
                            strings.action_edit,
                            &palette,
                            true,
                            cx.listener(move |this, _, window, cx| {
                                this.settings_view.open_edit_pp_form(ix);
                                window.focus(&this.settings_view.pp_name_focus);
                                cx.notify();
                            }),
                        ))
                        .child(widgets::icon_button_glyph(
                            ("settings-pp-delete", ix),
                            widgets::icons::DELETE,
                            14.0,
                            &palette,
                            true,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(next) = this.settings_view.build_settings_without_pp(ix) {
                                    this.update_app_settings(next, cx);
                                }
                            }),
                        )),
                ),
            );
        }
    }

    col
}

pub fn render_settings_view(
    app: &BearDlApp,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let state = &app.settings_view;
    let active_subtitle = match state.active_tab {
        SettingsTab::UserInterface => strings.settings_tab_ui,
        SettingsTab::Downloads => strings.settings_tab_downloads,
        SettingsTab::Downloader => strings.settings_tab_downloader,
        SettingsTab::Converter => strings.settings_tab_converter,
    };

    let header_banner = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .px(px(18.))
            .py(px(14.))
            .rounded(px(8.))
            .bg(palette.card_bg)
            .border_1()
            .border_color(palette.border)
            .flex()
            .items_center()
            .gap_3(),
    )
    .child(
        div()
            .w(px(38.))
            .h(px(38.))
            .rounded(px(8.))
            .bg(palette.accent_subtle)
            .border_1()
            .border_color(palette.accent_subtle_border)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(widgets::fluent_icon(
                widgets::icons::SETTINGS,
                19.0,
                palette.accent,
            )),
    )
    .child(
        rtl::align_start(
            is_rtl,
            div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(2.)),
        )
        .child(
            rtl::text_dir(
                is_rtl,
                div()
                    .w_full()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text),
            )
            .child(strings.nav_settings),
        )
        .child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                .child(active_subtitle),
        ),
    );

    let tabs_bar = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .border_b_1()
            .border_color(palette.divider),
    )
    .child(render_settings_tab_item(
        "settings-tab-ui",
        widgets::icons::COLOR_PALETTE,
        strings.settings_tab_ui,
        state.active_tab == SettingsTab::UserInterface,
        is_rtl,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.close_dropdown(cx);
            this.settings_view.active_tab = SettingsTab::UserInterface;
            cx.notify();
        }),
    ))
    .child(render_settings_tab_item(
        "settings-tab-downloads",
        widgets::icons::DOWNLOAD,
        strings.settings_tab_downloads,
        state.active_tab == SettingsTab::Downloads,
        is_rtl,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.close_dropdown(cx);
            this.settings_view.active_tab = SettingsTab::Downloads;
            cx.notify();
        }),
    ))
    .child(render_settings_tab_item(
        "settings-tab-downloader",
        widgets::icons::CLOUD_DOWNLOAD,
        strings.settings_tab_downloader,
        state.active_tab == SettingsTab::Downloader,
        is_rtl,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.close_dropdown(cx);
            this.settings_view.active_tab = SettingsTab::Downloader;
            cx.notify();
        }),
    ))
    .child(render_settings_tab_item(
        "settings-tab-converter",
        widgets::icons::CODE,
        strings.settings_tab_converter,
        state.active_tab == SettingsTab::Converter,
        is_rtl,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.close_dropdown(cx);
            this.settings_view.active_tab = SettingsTab::Converter;
            cx.notify();
        }),
    ));

    let tab_content = match state.active_tab {
        SettingsTab::UserInterface => {
            render_ui_tab(app, is_rtl, palette, strings, window, cx).into_any_element()
        }
        SettingsTab::Downloads => {
            render_downloads_tab(app, is_rtl, palette, strings, window, cx).into_any_element()
        }
        SettingsTab::Downloader => {
            render_downloader_tab(app, is_rtl, palette, strings, window, cx).into_any_element()
        }
        SettingsTab::Converter => {
            render_converter_tab(app, is_rtl, palette, strings, window, cx).into_any_element()
        }
    };

    let status_pill = state.status_message.as_ref().map(|(is_ok, message)| {
        let (fg, bg) = if *is_ok {
            (palette.status_success_fg, palette.status_success_bg)
        } else {
            (palette.status_error_fg, palette.status_error_bg)
        };
        widgets::status_pill(message.clone(), fg, bg)
    });

    let footer_bar = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .pt_2()
            .border_t_1()
            .border_color(palette.divider)
            .flex()
            .items_center()
            .justify_between()
            .gap_3(),
    )
    .child(div().flex_1().min_w(px(0.)).when_some(status_pill, |d, p| d.child(p)))
    .child(widgets::primary_button(
        "settings-save-btn",
        strings.save_settings,
        &palette,
        true,
        cx.listener(|this, _, _, cx| {
            this.save_settings_form(cx);
        }),
    ));

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(header_banner)
        .child(tabs_bar)
        .child(
            div()
                .id("settings-scroll")
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(tab_content),
        )
        .child(footer_bar)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Keystroke, Modifiers};

    fn key_event(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke {
                modifiers,
                key: key.to_string(),
                key_char: key_char.map(ToString::to_string),
            },
            is_held: false,
        }
    }

    #[test]
    fn to_settings_clamps_concurrency_and_trims_empty_tool_paths() {
        let low = build_app_settings(
            "  C:\\Users\\مستخدم\\تنزيلات الفيديو  ",
            "   ",
            "  C:\\tools\\ffmpeg.exe  ",
            Language::Arabic,
            ThemeMode::Dark,
            0,
        );
        assert_eq!(low.max_concurrent_downloads, 1);
        assert_eq!(
            low.download_dir,
            PathBuf::from("C:\\Users\\مستخدم\\تنزيلات الفيديو")
        );
        assert_eq!(low.ytdlp_path, None);
        assert_eq!(
            low.ffmpeg_path,
            Some(PathBuf::from("C:\\tools\\ffmpeg.exe"))
        );
        assert_eq!(low.language, Language::Arabic);
        assert_eq!(low.theme, ThemeMode::Dark);

        let high = build_app_settings(
            "   ",
            "  D:\\bin\\yt-dlp.exe ",
            "\t  ",
            Language::English,
            ThemeMode::Light,
            99,
        );
        assert_eq!(high.max_concurrent_downloads, 10);
        assert_eq!(high.download_dir, AppSettings::default().download_dir);
        assert_eq!(high.ytdlp_path, Some(PathBuf::from("D:\\bin\\yt-dlp.exe")));
        assert_eq!(high.ffmpeg_path, None);
    }

    #[test]
    fn draft_preserves_all_forty_plus_settings_fields_and_normalizes_bounds() {
        let pp_arg = PostProcessorArgument {
            name: "Remux".to_string(),
            post_processor: PostProcessor::VideoConverter,
            executable: PpExecutable::FFmpeg,
            args: "-c:v copy".to_string(),
        };
        let original = AppSettings {
            language: Language::English,
            theme: ThemeMode::Dark,
            layout_mode: LayoutMode::Classic,
            prevent_suspend: true,
            allow_preview_updates: true,
            history_length: HistoryLength::ThreeMonths,
            history_sort_newest: false,
            download_dir: PathBuf::from("D:\\Media"),
            fast_download: true,
            warn_before_duplicate_download: false,
            max_concurrent_downloads: 7,
            overwrite_existing_files: false,
            limit_characters: false,
            include_media_id_in_title: false,
            include_auto_generated_subtitles: false,
            include_super_resolutions: false,
            preferred_video_codec: VideoCodec::Av01,
            preferred_audio_codec: AudioCodec::Opus,
            preferred_subtitle_format: SubtitleFormat::Srt,
            preferred_frame_rate: FrameRate::Fps60,
            use_part_files: false,
            youtube_sponsor_block: true,
            limit_speed: true,
            speed_limit_kib: 4096,
            proxy_url: "socks5://127.0.0.1:9050".to_string(),
            cookies_path: Some(PathBuf::from("C:\\cookies.txt")),
            cookies_browser: Browser::Firefox,
            use_aria: true,
            aria_max_connections_per_server: 8,
            aria_min_split_size_mib: 32,
            ytdlp_discovery_args: "--flat-playlist".to_string(),
            ytdlp_download_args: "--retries 5".to_string(),
            ytdlp_path: Some(PathBuf::from("C:\\tools\\yt-dlp.exe")),
            ffmpeg_path: Some(PathBuf::from("C:\\tools\\ffmpeg.exe")),
            deno_path: Some(PathBuf::from("C:\\tools\\deno.exe")),
            aria2c_path: Some(PathBuf::from("C:\\tools\\aria2c.exe")),
            translate_metadata_and_chapters: false,
            embed_metadata: false,
            remove_source_data: true,
            embed_thumbnails: true,
            crop_audio_thumbnails: true,
            embed_chapters: true,
            embed_subtitles: false,
            postprocessing_threads: 1,
            post_processor_arguments: vec![pp_arg.clone()],
            ..AppSettings::default()
        };

        let normalized = original.clone().normalized();
        assert_eq!(normalized.language, Language::English);
        assert_eq!(normalized.theme, ThemeMode::Dark);
        assert_eq!(normalized.layout_mode, LayoutMode::Classic);
        assert!(normalized.prevent_suspend);
        assert!(normalized.allow_preview_updates);
        assert_eq!(normalized.history_length, HistoryLength::ThreeMonths);
        assert!(!normalized.history_sort_newest);
        assert_eq!(normalized.download_dir, PathBuf::from("D:\\Media"));
        assert!(normalized.fast_download);
        assert!(!normalized.warn_before_duplicate_download);
        assert_eq!(normalized.max_concurrent_downloads, 7);
        assert!(!normalized.overwrite_existing_files);
        assert!(!normalized.limit_characters);
        assert!(!normalized.include_media_id_in_title);
        assert!(!normalized.include_auto_generated_subtitles);
        assert!(!normalized.include_super_resolutions);
        assert_eq!(normalized.preferred_video_codec, VideoCodec::Av01);
        assert_eq!(normalized.preferred_audio_codec, AudioCodec::Opus);
        assert_eq!(normalized.preferred_subtitle_format, SubtitleFormat::Srt);
        assert_eq!(normalized.preferred_frame_rate, FrameRate::Fps60);
        assert!(!normalized.use_part_files);
        assert!(normalized.youtube_sponsor_block);
        assert!(normalized.limit_speed);
        assert_eq!(normalized.speed_limit_kib, 4096);
        assert_eq!(normalized.proxy_url, "socks5://127.0.0.1:9050");
        assert_eq!(normalized.cookies_path, Some(PathBuf::from("C:\\cookies.txt")));
        assert_eq!(normalized.cookies_browser, Browser::Firefox);
        assert!(normalized.use_aria);
        assert_eq!(normalized.aria_max_connections_per_server, 8);
        assert_eq!(normalized.aria_min_split_size_mib, 32);
        assert_eq!(normalized.ytdlp_discovery_args, "--flat-playlist");
        assert_eq!(normalized.ytdlp_download_args, "--retries 5");
        assert_eq!(
            normalized.ytdlp_path,
            Some(PathBuf::from("C:\\tools\\yt-dlp.exe"))
        );
        assert_eq!(
            normalized.ffmpeg_path,
            Some(PathBuf::from("C:\\tools\\ffmpeg.exe"))
        );
        assert_eq!(
            normalized.deno_path,
            Some(PathBuf::from("C:\\tools\\deno.exe"))
        );
        assert_eq!(
            normalized.aria2c_path,
            Some(PathBuf::from("C:\\tools\\aria2c.exe"))
        );
        assert!(!normalized.translate_metadata_and_chapters);
        assert!(!normalized.embed_metadata);
        assert!(normalized.remove_source_data);
        assert!(normalized.embed_thumbnails);
        assert!(normalized.crop_audio_thumbnails);
        assert!(normalized.embed_chapters);
        assert!(!normalized.embed_subtitles);
        assert_eq!(normalized.postprocessing_threads, 1);
        assert_eq!(normalized.post_processor_arguments, vec![pp_arg]);
    }

    #[test]
    fn build_app_settings_from_draft_preserves_all_fields_and_pp_crud() {
        let initial = AppSettings {
            language: Language::English,
            theme: ThemeMode::Dark,
            layout_mode: LayoutMode::Classic,
            prevent_suspend: true,
            allow_preview_updates: true,
            history_length: HistoryLength::SixMonths,
            history_sort_newest: false,
            fast_download: true,
            warn_before_duplicate_download: false,
            max_concurrent_downloads: 6,
            overwrite_existing_files: false,
            limit_characters: false,
            include_media_id_in_title: false,
            include_auto_generated_subtitles: false,
            include_super_resolutions: false,
            preferred_video_codec: VideoCodec::Vp9,
            preferred_audio_codec: AudioCodec::Flac,
            preferred_subtitle_format: SubtitleFormat::Vtt,
            preferred_frame_rate: FrameRate::Fps30,
            use_part_files: false,
            youtube_sponsor_block: true,
            limit_speed: true,
            speed_limit_kib: 2048,
            proxy_url: "http://127.0.0.1:8888".to_string(),
            cookies_path: Some(PathBuf::from("C:\\tmp\\cookies.txt")),
            cookies_browser: Browser::Brave,
            use_aria: true,
            aria_max_connections_per_server: 12,
            aria_min_split_size_mib: 64,
            ytdlp_discovery_args: "--no-playlist".to_string(),
            ytdlp_download_args: "--geo-bypass".to_string(),
            ytdlp_path: Some(PathBuf::from("C:\\bin\\yt-dlp.exe")),
            ffmpeg_path: Some(PathBuf::from("C:\\bin\\ffmpeg.exe")),
            deno_path: Some(PathBuf::from("C:\\bin\\deno.exe")),
            aria2c_path: Some(PathBuf::from("C:\\bin\\aria2c.exe")),
            translate_metadata_and_chapters: false,
            embed_metadata: true,
            remove_source_data: true,
            embed_thumbnails: true,
            crop_audio_thumbnails: true,
            embed_chapters: true,
            embed_subtitles: false,
            postprocessing_threads: 1,
            ..AppSettings::default()
        };

        let roundtrip = build_app_settings_from_draft(
            &initial,
            "D:\\Videos",
            "C:\\bin\\yt-dlp.exe",
            "C:\\bin\\ffmpeg.exe",
            "C:\\bin\\deno.exe",
            "C:\\bin\\aria2c.exe",
            "  http://127.0.0.1:8888  ",
            "4096",
            " --no-playlist ",
            " --geo-bypass ",
            Language::English,
            ThemeMode::Dark,
            6,
        );
        assert_eq!(roundtrip.download_dir, PathBuf::from("D:\\Videos"));
        assert_eq!(roundtrip.proxy_url, "http://127.0.0.1:8888");
        assert!(roundtrip.youtube_sponsor_block);
        assert_eq!(roundtrip.cookies_browser, Browser::Brave);
        assert_eq!(
            roundtrip.cookies_path,
            Some(PathBuf::from("C:\\tmp\\cookies.txt"))
        );
        assert_eq!(roundtrip.deno_path, Some(PathBuf::from("C:\\bin\\deno.exe")));
        assert_eq!(
            roundtrip.aria2c_path,
            Some(PathBuf::from("C:\\bin\\aria2c.exe"))
        );
        assert_eq!(roundtrip.preferred_video_codec, VideoCodec::Vp9);
        assert_eq!(roundtrip.preferred_audio_codec, AudioCodec::Flac);
        assert_eq!(roundtrip.preferred_subtitle_format, SubtitleFormat::Vtt);
        assert_eq!(roundtrip.preferred_frame_rate, FrameRate::Fps30);
        assert_eq!(roundtrip.history_length, HistoryLength::SixMonths);
        assert!(!roundtrip.history_sort_newest);
        assert_eq!(roundtrip.speed_limit_kib, 4096);
        assert!(roundtrip.use_aria);
        assert_eq!(roundtrip.aria_max_connections_per_server, 12);
        assert_eq!(roundtrip.aria_min_split_size_mib, 64);
        assert_eq!(roundtrip.ytdlp_discovery_args, "--no-playlist");
        assert_eq!(roundtrip.ytdlp_download_args, "--geo-bypass");
        assert!(roundtrip.embed_metadata);
        assert!(roundtrip.remove_source_data);
        assert!(roundtrip.embed_thumbnails);
        assert!(roundtrip.crop_audio_thumbnails);
        assert!(roundtrip.embed_chapters);
        assert!(!roundtrip.embed_subtitles);
        assert_eq!(roundtrip.postprocessing_threads, 1);

        // Dependent option flags & bounds clamping
        let clamped = build_app_settings_from_draft(
            &roundtrip,
            "D:\\Videos",
            "",
            "",
            "",
            "",
            "",
            "999999",
            "",
            "",
            Language::Arabic,
            ThemeMode::System,
            0,
        );
        assert_eq!(clamped.speed_limit_kib, 10240);
        assert_eq!(clamped.max_concurrent_downloads, 1);
        assert_eq!(clamped.ytdlp_path, None);
        assert_eq!(clamped.deno_path, None);
        assert_eq!(clamped.aria2c_path, None);

        // PostProcessorArgument CRUD
        assert!(
            save_post_processor_arg(
                &roundtrip,
                None,
                "   ",
                PostProcessor::None,
                PpExecutable::FFmpeg,
                "-c:a copy"
            )
            .is_none()
        );
        let after_add = save_post_processor_arg(
            &roundtrip,
            None,
            "  Fast Remux  ",
            PostProcessor::VideoRemuxer,
            PpExecutable::FFmpeg,
            "  -movflags +faststart  ",
        )
        .unwrap();
        assert_eq!(after_add.post_processor_arguments.len(), 1);
        assert_eq!(
            after_add.post_processor_arguments[0].to_ytdlp_arg(),
            "VideoRemuxer+ffmpeg:-movflags +faststart"
        );

        let after_edit = save_post_processor_arg(
            &after_add,
            Some(0),
            "Audio Copy",
            PostProcessor::None,
            PpExecutable::FFmpeg,
            "-c:a copy",
        )
        .unwrap();
        assert_eq!(after_edit.post_processor_arguments.len(), 1);
        assert_eq!(after_edit.post_processor_arguments[0].name, "Audio Copy");
        assert_eq!(
            after_edit.post_processor_arguments[0].to_ytdlp_arg(),
            "ffmpeg:-c:a copy"
        );

        let after_del = delete_post_processor_arg(&after_edit, 0).unwrap();
        assert!(after_del.post_processor_arguments.is_empty());
        assert!(delete_post_processor_arg(&after_del, 0).is_none());
    }

    #[test]
    fn recheck_tools_detects_present_and_missing_paths() {
        let base =
            std::env::temp_dir().join(format!("beardl-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let stub_ytdlp = base.join("stub-yt-dlp.exe");
        let stub_deno = base.join("stub-deno.exe");
        std::fs::write(&stub_ytdlp, b"stub").unwrap();
        std::fs::write(&stub_deno, b"stub").unwrap();
        let missing_ytdlp = base.join("missing-yt-dlp.exe");
        let missing_ffmpeg = base.join("missing-ffmpeg.exe");
        let missing_deno = base.join("missing-deno.exe");
        let missing_aria2c = base.join("missing-aria2c.exe");

        let present = probe_tool_availability(
            &stub_ytdlp.to_string_lossy(),
            &missing_ffmpeg.to_string_lossy(),
            &stub_deno.to_string_lossy(),
            &missing_aria2c.to_string_lossy(),
        );
        assert!(present.ytdlp_found);
        assert!(!present.ffmpeg_found);
        assert!(present.deno_found);
        assert!(!present.aria2c_found);

        let missing = probe_tool_availability(
            &missing_ytdlp.to_string_lossy(),
            &missing_ffmpeg.to_string_lossy(),
            &missing_deno.to_string_lossy(),
            &missing_aria2c.to_string_lossy(),
        );
        assert!(!missing.ytdlp_found);
        assert!(!missing.ffmpeg_found);
        assert!(!missing.deno_found);
        assert!(!missing.aria2c_found);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn apply_field_keystroke_handles_paste_editing_and_altgr() {
        let mut text = String::from("C:");

        // AltGr (control + alt on Windows) inserts characters such as '\\' or '@'
        let alt_gr = Modifiers {
            control: true,
            alt: true,
            ..Modifiers::none()
        };
        assert!(apply_field_keystroke(
            &mut text,
            &key_event("\\", Some("\\"), alt_gr),
            None,
        ));
        assert_eq!(text, "C:\\");

        // Regular typing + space + backspace
        assert!(apply_field_keystroke(
            &mut text,
            &key_event("a", Some("a"), Modifiers::none()),
            None,
        ));
        assert!(apply_field_keystroke(
            &mut text,
            &key_event("space", Some(" "), Modifiers::none()),
            None,
        ));
        assert_eq!(text, "C:\\a ");
        assert!(apply_field_keystroke(
            &mut text,
            &key_event("backspace", Some("\x08"), Modifiers::none()),
            None,
        ));
        assert_eq!(text, "C:\\a");

        // Ctrl+V paste strips newlines
        let ctrl_only = Modifiers {
            control: true,
            ..Modifiers::none()
        };
        assert!(apply_field_keystroke(
            &mut text,
            &key_event("v", None, ctrl_only),
            Some("bc\r\n"),
        ));
        assert_eq!(text, "C:\\abc");

        // Unhandled Ctrl shortcut is ignored
        assert!(!apply_field_keystroke(
            &mut text,
            &key_event("c", Some("\x03"), ctrl_only),
            None,
        ));

        // Escape clears
        assert!(apply_field_keystroke(
            &mut text,
            &key_event("escape", Some("\x1b"), Modifiers::none()),
            None,
        ));
        assert!(text.is_empty());
        assert!(!apply_field_keystroke(
            &mut text,
            &key_event("escape", Some("\x1b"), Modifiers::none()),
            None,
        ));
    }
}
