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

fn render_stacked_card(
    is_rtl: bool,
    palette: &ThemePalette,
    label: &'static str,
    subtitle: Option<&'static str>,
    control: impl IntoElement,
) -> gpui::Div {
    let mut header = rtl::align_start(
        is_rtl,
        div().w_full().flex().flex_col().gap(px(2.)),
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
        header = header.child(
            rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted)).child(sub),
        );
    }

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

fn render_section_heading(
    title: impl Into<SharedString>,
    is_rtl: bool,
    palette: &ThemePalette,
) -> impl IntoElement {
    rtl::text_dir(
        is_rtl,
        div()
            .w_full()
            .pt_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.muted),
    )
    .child(title.into())
}

fn render_ui_tab(
    state: &SettingsViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let history_options = [
        (HistoryLength::Never, "settings-hl-never"),
        (HistoryLength::OneDay, "settings-hl-1d"),
        (HistoryLength::OneWeek, "settings-hl-1w"),
        (HistoryLength::OneMonth, "settings-hl-1m"),
        (HistoryLength::ThreeMonths, "settings-hl-3m"),
        (HistoryLength::SixMonths, "settings-hl-6m"),
        (HistoryLength::OneYear, "settings-hl-1y"),
        (HistoryLength::Forever, "settings-hl-forever"),
    ];
    let lang = if is_rtl {
        Language::Arabic
    } else {
        Language::English
    };

    let mut history_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_2());
    for (hl, id) in history_options {
        history_chips = history_chips.child(widgets::chip_button(
            id,
            history_length_label(hl, lang),
            state.draft.history_length == hl,
            &palette,
            cx.listener(move |this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.history_length = hl;
                this.update_app_settings(next, cx);
            }),
        ));
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(widgets::settings_card_row(
            strings.theme_label,
            None,
            is_rtl,
            &palette,
            rtl::row_dir(is_rtl, div().flex().flex_wrap().items_center().gap_2())
                .child(widgets::chip_button(
                    "settings-theme-system",
                    strings.theme_system,
                    state.theme == ThemeMode::System,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_theme(ThemeMode::System, cx);
                    }),
                ))
                .child(widgets::chip_button(
                    "settings-theme-light",
                    strings.theme_light,
                    state.theme == ThemeMode::Light,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_theme(ThemeMode::Light, cx);
                    }),
                ))
                .child(widgets::chip_button(
                    "settings-theme-dark",
                    strings.theme_dark,
                    state.theme == ThemeMode::Dark,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_theme(ThemeMode::Dark, cx);
                    }),
                )),
        ))
        .child(widgets::settings_card_row(
            strings.layout_mode_label,
            None,
            is_rtl,
            &palette,
            rtl::row_dir(is_rtl, div().flex().flex_wrap().items_center().gap_2())
                .child(widgets::chip_button(
                    "settings-layout-modern",
                    strings.layout_modern,
                    state.draft.layout_mode == LayoutMode::Modern,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        let mut next = this.settings_view.to_settings();
                        next.layout_mode = LayoutMode::Modern;
                        this.update_app_settings(next, cx);
                    }),
                ))
                .child(widgets::chip_button(
                    "settings-layout-classic",
                    strings.layout_classic,
                    state.draft.layout_mode == LayoutMode::Classic,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        let mut next = this.settings_view.to_settings();
                        next.layout_mode = LayoutMode::Classic;
                        this.update_app_settings(next, cx);
                    }),
                )),
        ))
        .child(widgets::settings_card_row(
            strings.interface_language,
            None,
            is_rtl,
            &palette,
            rtl::row_dir(is_rtl, div().flex().flex_wrap().items_center().gap_2())
                .child(widgets::chip_button(
                    "settings-lang-ar",
                    "العربية",
                    state.language == Language::Arabic,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_language(Language::Arabic, cx);
                    }),
                ))
                .child(widgets::chip_button(
                    "settings-lang-en",
                    "English",
                    state.language == Language::English,
                    &palette,
                    cx.listener(|this, _, _, cx| {
                        this.set_language(Language::English, cx);
                    }),
                )),
        ))
        .child(widgets::settings_toggle_row(
            "settings-prevent-suspend",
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
        .child(widgets::settings_toggle_row(
            "settings-preview-updates",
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
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.history_length_label,
            None,
            history_chips,
        ))
}

fn render_downloads_tab(
    state: &SettingsViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let vcodec_options = [
        (VideoCodec::Any, "settings-vcodec-any", strings.codec_any),
        (VideoCodec::Vp9, "settings-vcodec-vp9", "VP9"),
        (VideoCodec::Av01, "settings-vcodec-av01", "AV01"),
        (VideoCodec::H264, "settings-vcodec-h264", "H264"),
        (VideoCodec::H265, "settings-vcodec-h265", "H265"),
    ];
    let mut vcodec_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_2());
    for (codec, id, label) in vcodec_options {
        vcodec_chips = vcodec_chips.child(widgets::chip_button(
            id,
            label,
            state.draft.preferred_video_codec == codec,
            &palette,
            cx.listener(move |this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.preferred_video_codec = codec;
                this.update_app_settings(next, cx);
            }),
        ));
    }

    let acodec_options = [
        (AudioCodec::Any, "settings-acodec-any", strings.codec_any),
        (AudioCodec::Flac, "settings-acodec-flac", "FLAC"),
        (AudioCodec::Wav, "settings-acodec-wav", "WAV"),
        (AudioCodec::Opus, "settings-acodec-opus", "OPUS"),
        (AudioCodec::Aac, "settings-acodec-aac", "AAC"),
        (AudioCodec::Mp4a, "settings-acodec-mp4a", "MP4A"),
        (AudioCodec::Mp3, "settings-acodec-mp3", "MP3"),
        (AudioCodec::Vorbis, "settings-acodec-vorbis", "Vorbis"),
    ];
    let mut acodec_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_2());
    for (codec, id, label) in acodec_options {
        acodec_chips = acodec_chips.child(widgets::chip_button(
            id,
            label,
            state.draft.preferred_audio_codec == codec,
            &palette,
            cx.listener(move |this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.preferred_audio_codec = codec;
                this.update_app_settings(next, cx);
            }),
        ));
    }

    let sub_options = [
        (SubtitleFormat::Any, "settings-subfmt-any", strings.codec_any),
        (SubtitleFormat::Vtt, "settings-subfmt-vtt", "VTT"),
        (SubtitleFormat::Srt, "settings-subfmt-srt", "SRT"),
        (SubtitleFormat::Ass, "settings-subfmt-ass", "ASS"),
        (SubtitleFormat::Lrc, "settings-subfmt-lrc", "LRC"),
    ];
    let mut sub_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_2());
    for (fmt, id, label) in sub_options {
        sub_chips = sub_chips.child(widgets::chip_button(
            id,
            label,
            state.draft.preferred_subtitle_format == fmt,
            &palette,
            cx.listener(move |this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.preferred_subtitle_format = fmt;
                this.update_app_settings(next, cx);
            }),
        ));
    }

    let fps_options = [
        (FrameRate::Any, "settings-fps-any", strings.codec_any),
        (FrameRate::Fps24, "settings-fps-24", "24fps"),
        (FrameRate::Fps30, "settings-fps-30", "30fps"),
        (FrameRate::Fps60, "settings-fps-60", "60fps"),
    ];
    let mut fps_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_2());
    for (fps, id, label) in fps_options {
        fps_chips = fps_chips.child(widgets::chip_button(
            id,
            label,
            state.draft.preferred_frame_rate == fps,
            &palette,
            cx.listener(move |this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.preferred_frame_rate = fps;
                this.update_app_settings(next, cx);
            }),
        ));
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(render_stacked_card(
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
        .child(widgets::settings_toggle_row(
            "settings-fast-download",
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
        .child(widgets::settings_toggle_row(
            "settings-warn-duplicate",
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
        .child(widgets::settings_card_row(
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
        .child(widgets::settings_toggle_row(
            "settings-overwrite-existing",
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
        .child(widgets::settings_toggle_row(
            "settings-limit-characters",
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
        .child(widgets::settings_toggle_row(
            "settings-include-media-id",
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
        .child(widgets::settings_toggle_row(
            "settings-include-auto-subs",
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
        .child(widgets::settings_toggle_row(
            "settings-include-super-res",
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
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.preferred_video_codec_label,
            None,
            vcodec_chips,
        ))
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.preferred_audio_codec_label,
            None,
            acodec_chips,
        ))
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.preferred_subtitle_format_label,
            None,
            sub_chips,
        ))
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.preferred_frame_rate_label,
            None,
            fps_chips,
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
    state: &SettingsViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let speed_enabled = state.draft.limit_speed;
    let current_speed = state.draft.speed_limit_kib.clamp(512, 10240);
    let aria_enabled = state.draft.use_aria;
    let aria_conns = state.draft.aria_max_connections_per_server.clamp(1, 16);
    let aria_split = state.draft.aria_min_split_size_mib.clamp(1, 1024);

    let browser_options = [
        (Browser::None, "settings-browser-none", strings.browser_none),
        (Browser::Chrome, "settings-browser-chrome", "Chrome"),
        (Browser::Edge, "settings-browser-edge", "Edge"),
        (Browser::Firefox, "settings-browser-firefox", "Firefox"),
        (Browser::Brave, "settings-browser-brave", "Brave"),
        (Browser::Chromium, "settings-browser-chromium", "Chromium"),
        (Browser::Opera, "settings-browser-opera", "Opera"),
        (Browser::Vivaldi, "settings-browser-vivaldi", "Vivaldi"),
        (Browser::Whale, "settings-browser-whale", "Whale"),
    ];
    let mut browser_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_2());
    for (browser, id, label) in browser_options {
        browser_chips = browser_chips.child(widgets::chip_button(
            id,
            label,
            state.draft.cookies_browser == browser,
            &palette,
            cx.listener(move |this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.cookies_browser = browser;
                this.update_app_settings(next, cx);
            }),
        ));
    }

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

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(widgets::settings_toggle_row(
            "settings-use-part-files",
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
        .child(widgets::settings_toggle_row(
            "settings-sponsor-block",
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
        .child(widgets::settings_toggle_row(
            "settings-limit-speed",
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
            widgets::settings_card_row(
                strings.speed_limit_kib_label,
                None,
                is_rtl,
                &palette,
                speed_control,
            )
            .when(!speed_enabled, |el| el.opacity(0.6)),
        )
        .child(render_stacked_card(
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
        .child(render_stacked_card(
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
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.cookies_browser_label,
            None,
            browser_chips,
        ))
        .child(render_section_heading("aria2c", is_rtl, &palette))
        .child(widgets::settings_toggle_row(
            "settings-use-aria",
            strings.use_aria_label,
            Some(strings.use_aria_desc),
            aria_enabled,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.use_aria = !next.use_aria;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(
            widgets::settings_card_row(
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
            .when(!aria_enabled, |el| el.opacity(0.6)),
        )
        .child(
            widgets::settings_card_row(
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
            .when(!aria_enabled, |el| el.opacity(0.6)),
        )
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.ytdlp_discovery_args_label,
            None,
            render_text_input(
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
            ),
        ))
        .child(render_stacked_card(
            is_rtl,
            &palette,
            strings.ytdlp_download_args_label,
            None,
            render_text_input(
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
            ),
        ))
        .child(render_tool_path_card(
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
        ))
        .child(render_tool_path_card(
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
        ))
        .child(render_tool_path_card(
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
        ))
        .child(render_tool_path_card(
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
        ))
        .child(
            rtl::row_dir(is_rtl, div().w_full().flex().items_center()).child(
                widgets::secondary_button(
                    "settings-recheck-btn",
                    strings.recheck,
                    &palette,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.recheck_settings_tools(cx);
                    }),
                ),
            ),
        )
}

fn render_converter_tab(
    state: &SettingsViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let max_threads = max_postprocessing_threads();
    let threads = state.draft.postprocessing_threads.clamp(1, max_threads);
    let embed_metadata = state.draft.embed_metadata;
    let embed_thumbnails = state.draft.embed_thumbnails;

    let mut col = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(widgets::settings_toggle_row(
            "settings-translate-metadata",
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
        .child(widgets::settings_toggle_row(
            "settings-embed-metadata",
            strings.embed_metadata_label,
            None,
            embed_metadata,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.embed_metadata = !next.embed_metadata;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(
            widgets::settings_toggle_row(
                "settings-remove-source-data",
                strings.remove_source_data_label,
                None,
                state.draft.remove_source_data,
                is_rtl,
                embed_metadata,
                &palette,
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.remove_source_data = !next.remove_source_data;
                    this.update_app_settings(next, cx);
                }),
            )
            .when(!embed_metadata, |el| el.opacity(0.6)),
        )
        .child(widgets::settings_toggle_row(
            "settings-embed-thumbnails",
            strings.embed_thumbnails_label,
            None,
            embed_thumbnails,
            is_rtl,
            true,
            &palette,
            cx.listener(|this, _, _, cx| {
                let mut next = this.settings_view.to_settings();
                next.embed_thumbnails = !next.embed_thumbnails;
                this.update_app_settings(next, cx);
            }),
        ))
        .child(
            widgets::settings_toggle_row(
                "settings-crop-audio-thumbs",
                strings.crop_audio_thumbnails_label,
                None,
                state.draft.crop_audio_thumbnails,
                is_rtl,
                embed_thumbnails,
                &palette,
                cx.listener(|this, _, _, cx| {
                    let mut next = this.settings_view.to_settings();
                    next.crop_audio_thumbnails = !next.crop_audio_thumbnails;
                    this.update_app_settings(next, cx);
                }),
            )
            .when(!embed_thumbnails, |el| el.opacity(0.6)),
        )
        .child(widgets::settings_toggle_row(
            "settings-embed-chapters",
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
        .child(widgets::settings_toggle_row(
            "settings-embed-subtitles",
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
        .child(widgets::settings_card_row(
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
                rtl::text_dir(
                    is_rtl,
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text),
                )
                .child(strings.post_processor_args_label),
            )
            .child(widgets::secondary_button(
                "settings-pp-add-btn",
                format!("+ {}", strings.pp_add_arg),
                &palette,
                true,
                cx.listener(|this, _, window, cx| {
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
            (PostProcessor::None, "pp-proc-none", strings.browser_none),
            (PostProcessor::Merger, "pp-proc-merger", "Merger"),
            (
                PostProcessor::ModifyChapters,
                "pp-proc-modify-chapters",
                "ModifyChapters",
            ),
            (
                PostProcessor::SplitChapters,
                "pp-proc-split-chapters",
                "SplitChapters",
            ),
            (
                PostProcessor::ExtractAudio,
                "pp-proc-extract-audio",
                "ExtractAudio",
            ),
            (
                PostProcessor::VideoRemuxer,
                "pp-proc-video-remuxer",
                "VideoRemuxer",
            ),
            (
                PostProcessor::VideoConverter,
                "pp-proc-video-converter",
                "VideoConverter",
            ),
            (PostProcessor::Metadata, "pp-proc-metadata", "Metadata"),
            (
                PostProcessor::EmbedSubtitle,
                "pp-proc-embed-subtitle",
                "EmbedSubtitle",
            ),
            (
                PostProcessor::EmbedThumbnail,
                "pp-proc-embed-thumbnail",
                "EmbedThumbnail",
            ),
            (
                PostProcessor::SubtitlesConverter,
                "pp-proc-subtitles-converter",
                "SubtitlesConverter",
            ),
            (
                PostProcessor::ThumbnailsConverter,
                "pp-proc-thumbnails-converter",
                "ThumbnailsConverter",
            ),
            (
                PostProcessor::FixupStretched,
                "pp-proc-fixup-stretched",
                "FixupStretched",
            ),
            (PostProcessor::FixupM4a, "pp-proc-fixup-m4a", "FixupM4a"),
            (PostProcessor::FixupM3u8, "pp-proc-fixup-m3u8", "FixupM3u8"),
            (
                PostProcessor::FixupTimestamp,
                "pp-proc-fixup-timestamp",
                "FixupTimestamp",
            ),
            (
                PostProcessor::FixupDuration,
                "pp-proc-fixup-duration",
                "FixupDuration",
            ),
        ];
        let mut proc_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_1p5());
        for (proc_val, id, label) in processors {
            proc_chips = proc_chips.child(widgets::chip_button(
                id,
                label,
                state.pp_processor == proc_val,
                &palette,
                cx.listener(move |this, _, _, cx| {
                    this.settings_view.pp_processor = proc_val;
                    cx.notify();
                }),
            ));
        }

        let executables = [
            (PpExecutable::None, "pp-exe-none", strings.browser_none),
            (
                PpExecutable::AtomicParsley,
                "pp-exe-atomic",
                "AtomicParsley",
            ),
            (PpExecutable::FFmpeg, "pp-exe-ffmpeg", "ffmpeg"),
            (PpExecutable::FFprobe, "pp-exe-ffprobe", "ffprobe"),
        ];
        let mut exe_chips = rtl::row_dir(is_rtl, div().w_full().flex().flex_wrap().gap_1p5());
        for (exe_val, id, label) in executables {
            exe_chips = exe_chips.child(widgets::chip_button(
                id,
                label,
                state.pp_executable == exe_val,
                &palette,
                cx.listener(move |this, _, _, cx| {
                    this.settings_view.pp_executable = exe_val;
                    cx.notify();
                }),
            ));
        }

        let can_save_pp = !state.pp_name_input.trim().is_empty()
            && !state.pp_args_input.trim().is_empty();

        col = col.child(
            rtl::align_start(
                is_rtl,
                div()
                    .w_full()
                    .p_4()
                    .rounded(px(12.))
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
            .child(
                rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
                    .child(
                        rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                            .child(strings.pp_processor_label),
                    )
                    .child(proc_chips),
            )
            .child(
                rtl::align_start(is_rtl, div().w_full().flex().flex_col().gap_1())
                    .child(
                        rtl::text_dir(is_rtl, div().w_full().text_xs().text_color(palette.muted))
                            .child(strings.pp_executable_label),
                    )
                    .child(exe_chips),
            )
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
                    .rounded(px(12.))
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
                        .rounded(px(12.))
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
                        .child(widgets::secondary_button(
                            ("settings-pp-delete", ix),
                            strings.action_delete,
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
    state: &SettingsViewState,
    is_rtl: bool,
    palette: ThemePalette,
    strings: &'static Strings,
    window: &Window,
    cx: &mut Context<BearDlApp>,
) -> impl IntoElement {
    let tabs_bar = rtl::row_dir(
        is_rtl,
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .pb_1(),
    )
    .child(widgets::chip_button(
        "settings-tab-ui",
        strings.settings_tab_ui,
        state.active_tab == SettingsTab::UserInterface,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.settings_view.active_tab = SettingsTab::UserInterface;
            cx.notify();
        }),
    ))
    .child(widgets::chip_button(
        "settings-tab-downloads",
        strings.settings_tab_downloads,
        state.active_tab == SettingsTab::Downloads,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.settings_view.active_tab = SettingsTab::Downloads;
            cx.notify();
        }),
    ))
    .child(widgets::chip_button(
        "settings-tab-downloader",
        strings.settings_tab_downloader,
        state.active_tab == SettingsTab::Downloader,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.settings_view.active_tab = SettingsTab::Downloader;
            cx.notify();
        }),
    ))
    .child(widgets::chip_button(
        "settings-tab-converter",
        strings.settings_tab_converter,
        state.active_tab == SettingsTab::Converter,
        &palette,
        cx.listener(|this, _, _, cx| {
            this.settings_view.active_tab = SettingsTab::Converter;
            cx.notify();
        }),
    ));

    let tab_content = match state.active_tab {
        SettingsTab::UserInterface => {
            render_ui_tab(state, is_rtl, palette, strings, cx).into_any_element()
        }
        SettingsTab::Downloads => {
            render_downloads_tab(state, is_rtl, palette, strings, window, cx).into_any_element()
        }
        SettingsTab::Downloader => {
            render_downloader_tab(state, is_rtl, palette, strings, window, cx).into_any_element()
        }
        SettingsTab::Converter => {
            render_converter_tab(state, is_rtl, palette, strings, window, cx).into_any_element()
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
            .border_color(palette.border)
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
