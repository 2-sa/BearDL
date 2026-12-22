use beardl_core::error::CoreError;
use beardl_core::models::{
    DownloadFailureReason, HistoryLength, Language, MediaFileType,
};

#[derive(Debug, Clone, Copy)]
pub struct ArabicPluralForms {
    pub zero: &'static str,
    pub one: &'static str,
    pub two_nom: &'static str,
    pub few: &'static str,
    pub many: &'static str,
    pub other: &'static str,
}

pub fn format_arabic_count(n: usize, forms: ArabicPluralForms) -> String {
    let template = if n == 0 {
        forms.zero
    } else if n == 1 {
        forms.one
    } else if n == 2 {
        forms.two_nom
    } else {
        match n % 100 {
            3..=10 => forms.few,
            11..=99 => forms.many,
            _ => forms.other,
        }
    };
    template.replace("{n}", &n.to_string())
}

#[allow(dead_code)]
pub struct Strings {
    pub app_title: &'static str,

    // Nav tabs (legacy + modern)
    pub tab_downloads: &'static str,
    pub tab_settings: &'static str,

    // Classic Menu Bar & Modern Sidebar Navigation
    pub menu_file: &'static str,
    pub menu_edit: &'static str,
    pub menu_view: &'static str,
    pub menu_downloads: &'static str,
    pub menu_help: &'static str,
    pub menu_quit: &'static str,
    pub menu_preferences: &'static str,
    pub menu_report_bug: &'static str,
    pub menu_discussions: &'static str,
    pub action_add_short: &'static str,
    pub nav_all: &'static str,
    pub nav_running: &'static str,
    pub nav_queued: &'static str,
    pub nav_completed: &'static str,
    pub nav_failed: &'static str,
    pub nav_save_folder: &'static str,
    pub nav_history: &'static str,
    pub nav_keyring: &'static str,
    pub nav_settings: &'static str,
    pub nav_about: &'static str,
    pub action_add_download: &'static str,

    // Header toggles
    pub toggle_language_label: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,

    // QuickUrlCard, Clipboard suggestion & Empty State
    pub quick_url_placeholder: &'static str,
    pub action_paste: &'static str,
    pub action_customize: &'static str,
    pub action_download: &'static str,
    pub clipboard_detected: &'static str,
    pub action_use_url: &'static str,
    pub empty_downloads_title: &'static str,
    pub empty_downloads_subtitle: &'static str,
    pub empty_filtered_title: &'static str,
    pub empty_filtered_subtitle: &'static str,
    pub hint_paste_shortcut: &'static str,
    pub hint_batch_file: &'static str,
    pub hint_enter_submit: &'static str,

    // Add download labels (legacy + full modal)
    pub url_label: &'static str,
    pub url_placeholder: &'static str,
    pub fetch_info: &'static str,
    pub fetching_info: &'static str,
    pub start_download: &'static str,
    pub dismiss: &'static str,
    pub best_video_quality: &'static str,
    pub audio_only: &'static str,
    pub save_folder: &'static str,
    pub discovery_interrupted: &'static str,
    pub modal_add_download_title: &'static str,
    pub action_discover: &'static str,
    pub discovering_media: &'static str,
    pub discovering_hint: &'static str,
    pub select_batch_file: &'static str,
    pub use_authentication: &'static str,
    pub credential_label: &'static str,
    pub manual_credential: &'static str,
    pub username_label: &'static str,
    pub username_placeholder: &'static str,
    pub password_label: &'static str,
    pub password_placeholder: &'static str,
    pub download_immediately_video: &'static str,
    pub download_immediately_audio: &'static str,
    pub download_immediately_hint: &'static str,
    pub tab_general: &'static str,
    pub tab_items: &'static str,
    pub tab_subtitles: &'static str,
    pub tab_advanced: &'static str,
    pub file_name_label: &'static str,
    pub file_name_placeholder: &'static str,
    pub revert_to_title: &'static str,
    pub select_save_folder: &'static str,
    pub file_type_label: &'static str,
    pub generic_type_note: &'static str,
    pub video_format_label: &'static str,
    pub audio_format_label: &'static str,
    pub suggested_video_resolution: &'static str,
    pub suggested_audio_bitrate: &'static str,
    pub quality_best: &'static str,
    pub quality_worst: &'static str,
    pub quality_none: &'static str,
    pub search_subtitles_placeholder: &'static str,
    pub no_subtitles_available: &'static str,
    pub playlist_subtitles_note: &'static str,
    pub action_select_all: &'static str,
    pub action_deselect_all: &'static str,
    pub split_chapters: &'static str,
    pub split_chapters_desc: &'static str,
    pub export_description: &'static str,
    pub export_description_desc: &'static str,
    pub exclude_from_history: &'static str,
    pub reverse_order: &'static str,
    pub number_titles: &'static str,
    pub export_m3u: &'static str,
    pub post_processor_arg_label: &'static str,
    pub start_time_label: &'static str,
    pub end_time_label: &'static str,
    pub time_placeholder: &'static str,
    pub total_duration_label: &'static str,
    pub subtitle_auto_badge: &'static str,
    pub timeframe_invalid_error: &'static str,
    pub playlist_trim_label: &'static str,
    pub action_back: &'static str,

    // All 13 MediaFileType labels
    pub ftype_video: &'static str,
    pub ftype_mp4: &'static str,
    pub ftype_webm: &'static str,
    pub ftype_mkv: &'static str,
    pub ftype_mov: &'static str,
    pub ftype_avi: &'static str,
    pub ftype_audio: &'static str,
    pub ftype_mp3: &'static str,
    pub ftype_m4a: &'static str,
    pub ftype_opus: &'static str,
    pub ftype_flac: &'static str,
    pub ftype_wav: &'static str,
    pub ftype_ogg: &'static str,

    // Status labels
    pub status_queued: &'static str,
    pub status_starting: &'static str,
    pub status_downloading: &'static str,
    pub status_post_processing: &'static str,
    pub status_paused: &'static str,
    pub status_stopped: &'static str,
    pub status_completed: &'static str,
    pub status_cancelled: &'static str,
    pub status_failed: &'static str,

    // Queue & DownloadRow action buttons
    pub action_cancel: &'static str,
    pub action_retry: &'static str,
    pub action_open_folder: &'static str,
    pub action_clear: &'static str,
    pub action_pause: &'static str,
    pub action_resume: &'static str,
    pub action_stop: &'static str,
    pub action_play: &'static str,
    pub action_copy_path: &'static str,
    pub action_view_log: &'static str,
    pub action_hide_log: &'static str,
    pub action_copy_log: &'static str,
    pub path_copied: &'static str,
    pub log_copied: &'static str,
    pub log_empty: &'static str,

    // Batch & Modal dialogs
    pub action_stop_all: &'static str,
    pub action_retry_all: &'static str,
    pub action_clear_queued: &'static str,
    pub action_clear_completed: &'static str,
    pub action_more: &'static str,
    pub action_pause: &'static str,
    pub action_resume: &'static str,
    pub action_stop: &'static str,
    pub action_play: &'static str,
    pub action_copy_file: &'static str,
    pub action_copy_path: &'static str,
    pub action_open_folder: &'static str,
    pub action_retry: &'static str,
    pub action_remove: &'static str,
    pub action_toggle_log: &'static str,
    pub file_copied: &'static str,
    pub disclaimer_title: &'static str,
    pub disclaimer_body: &'static str,
    pub disclaimer_dont_show_again: &'static str,
    pub disclaimer_accept: &'static str,
    pub close_confirm_title: &'static str,
    pub close_confirm_body: &'static str,
    pub close_confirm_stop_and_exit: &'static str,
    pub close_confirm_cancel: &'static str,
    pub recovery_title: &'static str,
    pub recovery_message: &'static str,
    pub action_recover_downloads: &'static str,
    pub action_ignore: &'static str,
    pub duplicate_title: &'static str,
    pub duplicate_message: &'static str,
    pub action_download_anyway: &'static str,

    // Filter labels
    pub filter_all: &'static str,
    pub filter_active: &'static str,
    pub filter_completed: &'static str,
    pub filter_failed: &'static str,

    // Settings tabs & labels (legacy + full 4-tab settings)
    pub settings_tab_ui: &'static str,
    pub settings_tab_downloads: &'static str,
    pub settings_tab_downloader: &'static str,
    pub settings_tab_converter: &'static str,
    pub settings_advanced_tools_title: &'static str,
    pub settings_advanced_tools_subtitle: &'static str,
    pub default_download_folder: &'static str,
    pub download_folder_placeholder: &'static str,
    pub interface_language: &'static str,
    pub theme_label: &'static str,
    pub prevent_suspend: &'static str,
    pub prevent_suspend_desc: &'static str,
    pub allow_preview_updates: &'static str,
    pub allow_preview_updates_desc: &'static str,
    pub history_length_label: &'static str,
    pub history_never: &'static str,
    pub history_one_day: &'static str,
    pub history_one_week: &'static str,
    pub history_one_month: &'static str,
    pub history_three_months: &'static str,
    pub history_six_months: &'static str,
    pub history_one_year: &'static str,
    pub history_forever: &'static str,
    pub fast_download_label: &'static str,
    pub fast_download_desc: &'static str,
    pub simplified_mode_label: &'static str,
    pub simplified_mode_desc: &'static str,
    pub warn_duplicate_label: &'static str,
    pub warn_duplicate_desc: &'static str,
    pub auto_use_keyring_label: &'static str,
    pub auto_use_keyring_desc: &'static str,
    pub max_concurrent_downloads: &'static str,
    pub overwrite_existing_label: &'static str,
    pub limit_characters_label: &'static str,
    pub limit_characters_desc: &'static str,
    pub include_media_id_label: &'static str,
    pub include_auto_subtitles_label: &'static str,
    pub include_super_resolutions_label: &'static str,
    pub preferred_audio_language_label: &'static str,
    pub preferred_audio_language_desc: &'static str,
    pub keep_original_audio_label: &'static str,
    pub keep_original_audio_desc: &'static str,
    pub preferred_subtitle_language_label: &'static str,
    pub preferred_subtitle_language_desc: &'static str,
    pub audio_lang_original_only: &'static str,
    pub lang_none: &'static str,
    pub lang_ar: &'static str,
    pub lang_en: &'static str,
    pub lang_fr: &'static str,
    pub lang_es: &'static str,
    pub lang_de: &'static str,
    pub lang_tr: &'static str,
    pub lang_ja: &'static str,
    pub lang_ko: &'static str,
    pub lang_ru: &'static str,
    pub lang_zh: &'static str,
    pub preferred_video_codec_label: &'static str,
    pub preferred_audio_codec_label: &'static str,
    pub preferred_subtitle_format_label: &'static str,
    pub preferred_frame_rate_label: &'static str,
    pub codec_any: &'static str,
    pub use_part_files_label: &'static str,
    pub sponsor_block_label: &'static str,
    pub sponsor_block_desc: &'static str,
    pub limit_speed_label: &'static str,
    pub speed_limit_kib_label: &'static str,
    pub proxy_url_label: &'static str,
    pub proxy_url_placeholder: &'static str,
    pub cookies_file_label: &'static str,
    pub select_cookies_file: &'static str,
    pub clear_cookies_file: &'static str,
    pub no_file_selected: &'static str,
    pub cookies_browser_label: &'static str,
    pub browser_none: &'static str,
    pub use_aria_label: &'static str,
    pub use_aria_desc: &'static str,
    pub aria_max_connections_label: &'static str,
    pub aria_min_split_size_label: &'static str,
    pub ytdlp_discovery_args_label: &'static str,
    pub ytdlp_download_args_label: &'static str,
    pub ytdlp_path_label: &'static str,
    pub ytdlp_path_placeholder: &'static str,
    pub ffmpeg_path_label: &'static str,
    pub ffmpeg_path_placeholder: &'static str,
    pub deno_path_label: &'static str,
    pub aria2c_path_label: &'static str,
    pub browse_label: &'static str,
    pub translate_metadata_label: &'static str,
    pub embed_metadata_label: &'static str,
    pub remove_source_data_label: &'static str,
    pub embed_thumbnails_label: &'static str,
    pub crop_audio_thumbnails_label: &'static str,
    pub embed_chapters_label: &'static str,
    pub embed_subtitles_label: &'static str,
    pub postprocessing_threads_label: &'static str,
    pub post_processor_args_label: &'static str,
    pub pp_add_arg: &'static str,
    pub pp_edit_arg: &'static str,
    pub pp_delete_arg: &'static str,
    pub pp_name_label: &'static str,
    pub pp_processor_label: &'static str,
    pub pp_executable_label: &'static str,
    pub pp_args_label: &'static str,
    pub pp_empty: &'static str,
    pub tool_available: &'static str,
    pub tool_missing: &'static str,
    pub recheck: &'static str,
    pub save_settings: &'static str,
    pub settings_saved: &'static str,

    // History View
    pub history_title: &'static str,
    pub history_search_placeholder: &'static str,
    pub history_sort_newest: &'static str,
    pub history_sort_oldest: &'static str,
    pub history_clear_all: &'static str,
    pub history_download_again: &'static str,
    pub history_delete_entry: &'static str,
    pub history_empty: &'static str,

    // Keyring View
    pub keyring_title: &'static str,
    pub keyring_search_placeholder: &'static str,
    pub keyring_add: &'static str,
    pub keyring_edit: &'static str,
    pub keyring_delete: &'static str,
    pub keyring_name_label: &'static str,
    pub keyring_name_placeholder: &'static str,
    pub keyring_url_label: &'static str,
    pub keyring_url_placeholder: &'static str,
    pub keyring_empty: &'static str,
    pub no_search_results: &'static str,
    pub action_save: &'static str,
    pub action_edit: &'static str,
    pub action_delete: &'static str,
    pub action_close: &'static str,
    pub action_confirm: &'static str,

    // About & Updates
    pub about_title: &'static str,
    pub about_description: &'static str,
    pub about_tab_changelog: &'static str,
    pub about_tab_debugging: &'static str,
    pub about_tab_credits: &'static str,
    pub about_issues: &'static str,
    pub about_copy_debug_info: &'static str,
    pub about_changelog_notes: &'static str,
    pub check_for_updates: &'static str,
    pub checking_updates: &'static str,
    pub current_version_label: &'static str,
    pub update_available_label: &'static str,
    pub up_to_date_label: &'static str,
    pub update_check_failed: &'static str,
    pub open_release_page: &'static str,
    pub attribution_nickvision: &'static str,
    pub translation_credits: &'static str,
}

static ARABIC_STRINGS: Strings = Strings {
    app_title: "BearDL",

    tab_downloads: "التنزيلات",
    tab_settings: "الإعدادات",

    menu_file: "ملف",
    menu_edit: "تحرير",
    menu_view: "عرض",
    menu_downloads: "التنزيلات",
    menu_help: "مساعدة",
    menu_quit: "خروج",
    menu_preferences: "التفضيلات",
    menu_report_bug: "الإبلاغ عن خطأ",
    menu_discussions: "المناقشات",
    action_add_short: "إضافة",
    nav_all: "الكل",
    nav_running: "الجارية",
    nav_queued: "المنتظرة",
    nav_completed: "المكتملة",
    nav_failed: "المتعذّرة",
    nav_save_folder: "مجلد الحفظ",
    nav_history: "السجل",
    nav_keyring: "سلسلة المفاتيح",
    nav_settings: "الإعدادات",
    nav_about: "حول التطبيق",
    action_add_download: "إضافة تنزيل",

    toggle_language_label: "العربية",
    theme_system: "النظام",
    theme_light: "فاتح",
    theme_dark: "داكن",

    quick_url_placeholder: "أدخل رابط الوسائط",
    action_paste: "لصق",
    action_customize: "تخصيص",
    action_download: "تنزيل",
    clipboard_detected: "رُصد رابط في الحافظة",
    action_use_url: "استخدام الرابط",
    empty_downloads_title: "تنزيل الوسائط",
    empty_downloads_subtitle: "أضف رابط فيديو أو صوت أو قائمة تشغيل لبدء التنزيل",
    empty_filtered_title: "لا توجد تنزيلات",
    empty_filtered_subtitle: "لا توجد تنزيلات في هذا التصنيف",
    hint_paste_shortcut: "Ctrl+V للصق الرابط",
    hint_batch_file: "ملف دفعي .txt",
    hint_enter_submit: "Enter لبدء التنزيل",

    url_label: "رابط الوسائط",
    url_placeholder: "أدخل رابط الوسائط",
    fetch_info: "جلب المعلومات",
    fetching_info: "جارٍ جلب المعلومات…",
    start_download: "بدء التنزيل",
    dismiss: "إغلاق",
    best_video_quality: "أفضل جودة فيديو",
    audio_only: "صوت فقط",
    save_folder: "مجلد الحفظ",
    discovery_interrupted: "تعذّر جلب المعلومات",
    modal_add_download_title: "إضافة تنزيل",
    action_discover: "استكشاف",
    discovering_media: "جارٍ استكشاف الوسائط…",
    discovering_hint: "قد يستغرق ذلك لحظات…",
    select_batch_file: "اختيار ملف دفعي",
    use_authentication: "استخدام المصادقة",
    credential_label: "بيانات الاعتماد",
    manual_credential: "إدخال يدوي",
    username_label: "اسم المستخدم",
    username_placeholder: "أدخل اسم المستخدم",
    password_label: "كلمة المرور",
    password_placeholder: "أدخل كلمة المرور",
    download_immediately_video: "تنزيل الفيديو فورًا",
    download_immediately_audio: "تنزيل الصوت فورًا",
    download_immediately_hint: "تُنزّل الوسائط مباشرة وفق الخيارات السابقة دون عرض نافذة الإعداد",
    tab_general: "عام",
    tab_items: "العناصر",
    tab_subtitles: "الترجمات",
    tab_advanced: "خيارات متقدمة",
    file_name_label: "اسم الملف",
    file_name_placeholder: "أدخل اسم الملف",
    revert_to_title: "استعادة العنوان",
    select_save_folder: "اختيار مجلد الحفظ",
    file_type_label: "نوع الملف",
    generic_type_note: "لا تدعم الصيغ العامة تضمين الصور المصغّرة والترجمات.",
    video_format_label: "صيغة الفيديو",
    audio_format_label: "صيغة الصوت",
    suggested_video_resolution: "الدقة المقترحة للفيديو",
    suggested_audio_bitrate: "معدل البت المقترح للصوت",
    quality_best: "أعلى جودة",
    quality_worst: "أقل جودة",
    quality_none: "دون صوت",
    search_subtitles_placeholder: "ابحث في الترجمات",
    no_subtitles_available: "لا تتوفر ترجمات",
    playlist_subtitles_note: "ملاحظة: قد لا تتوفر الترجمة المختارة لبعض عناصر القائمة.",
    action_select_all: "تحديد الكل",
    action_deselect_all: "إلغاء تحديد الكل",
    split_chapters: "تقسيم الفصول",
    split_chapters_desc: "تقسيم الملفات حسب الفصول المضمّنة",
    export_description: "تصدير الوصف",
    export_description_desc: "حفظ وصف الوسائط في ملف نصي مستقل",
    exclude_from_history: "استثناء من السجل",
    reverse_order: "ترتيب عكسي",
    number_titles: "ترقيم العناوين",
    export_m3u: "تصدير قائمة M3U",
    post_processor_arg_label: "وسيطات ما بعد المعالجة",
    start_time_label: "وقت البدء",
    end_time_label: "وقت الانتهاء",
    time_placeholder: "HH:MM:SS",
    total_duration_label: "المدة الإجمالية",
    subtitle_auto_badge: "تلقائي",
    timeframe_invalid_error: "تنسيق الوقت غير صالح أو يتجاوز المدة الإجمالية (HH:MM:SS)",
    playlist_trim_label: "نطاق",
    action_back: "رجوع",

    ftype_video: "فيديو (عام)",
    ftype_mp4: "MP4 (فيديو)",
    ftype_webm: "WEBM (فيديو)",
    ftype_mkv: "MKV (فيديو)",
    ftype_mov: "MOV (فيديو)",
    ftype_avi: "AVI (فيديو)",
    ftype_audio: "صوت (عام)",
    ftype_mp3: "MP3 (صوت)",
    ftype_m4a: "M4A (صوت)",
    ftype_opus: "OPUS (صوت)",
    ftype_flac: "FLAC (صوت)",
    ftype_wav: "WAV (صوت)",
    ftype_ogg: "OGG (صوت)",

    status_queued: "بانتظار التنزيل",
    status_starting: "جارٍ البدء",
    status_downloading: "جارٍ التنزيل",
    status_post_processing: "قيد المعالجة",
    status_paused: "متوقف مؤقتًا",
    status_stopped: "متوقف",
    status_completed: "مكتمل",
    status_cancelled: "ملغى",
    status_failed: "متعذّر",

    action_cancel: "إلغاء",
    action_retry: "إعادة المحاولة",
    action_open_folder: "فتح المجلد",
    action_clear: "مسح",
    action_pause: "إيقاف مؤقت",
    action_resume: "استئناف",
    action_stop: "إيقاف",
    action_play: "تشغيل",
    action_copy_path: "نسخ المسار",
    action_view_log: "عرض السجل",
    action_hide_log: "إخفاء السجل",
    action_copy_log: "نسخ السجل",
    path_copied: "نُسخ المسار إلى الحافظة",
    log_copied: "نُسخ السجل إلى الحافظة",
    log_empty: "لا توجد مخرجات في السجل بعد.",

    action_stop_all: "إيقاف الكل",
    action_retry_all: "إعادة محاولة الكل",
    action_clear_queued: "مسح المنتظرة",
    action_clear_completed: "مسح المكتملة",
    action_more: "المزيد",
    action_pause: "إيقاف مؤقت",
    action_resume: "استئناف",
    action_stop: "إيقاف",
    action_play: "تشغيل",
    action_copy_file: "نسخ الملف",
    action_copy_path: "نسخ المسار",
    action_open_folder: "فتح المجلد",
    action_retry: "إعادة المحاولة",
    action_remove: "حذف",
    action_toggle_log: "عرض السجل",
    file_copied: "نُسخ الملف إلى الحافظة",
    disclaimer_title: "إخلاء مسؤولية بشأن حقوق النشر",
    disclaimer_body: "قد تخضع مقاطع YouTube ومواقع أخرى لقوانين حقوق النشر (DMCA). لا يقرّ مطوّرو BearDL استخدام التطبيق بما يخالف هذه القوانين ولا يتحملون مسؤوليته.",
    disclaimer_dont_show_again: "عدم إظهار هذه الرسالة مجددًا",
    disclaimer_accept: "فهمت",
    close_confirm_title: "تنزيلات نشطة",
    close_confirm_body: "ما زالت تنزيلات قيد التشغيل أو الانتظار. هل تريد إيقافها وإغلاق التطبيق؟",
    close_confirm_stop_and_exit: "إيقاف وإغلاق",
    close_confirm_cancel: "إلغاء",
    recovery_title: "استعادة التنزيلات؟",
    recovery_message: "احتُفظ بتنزيلات غير مكتملة من جلسة سابقة. هل تريد استعادتها؟",
    action_recover_downloads: "استعادة التنزيلات",
    action_ignore: "تجاهل",
    duplicate_title: "تنزيلات مكررة",
    duplicate_message: "هذا العنصر موجود مسبقًا في قائمة التنزيلات أو في مجلد الحفظ.",
    action_download_anyway: "تنزيل على كل حال",

    filter_all: "الكل",
    filter_active: "الجارية",
    filter_completed: "المكتملة",
    filter_failed: "المتعذّرة",

    settings_tab_ui: "واجهة المستخدم",
    settings_tab_downloads: "التنزيلات",
    settings_tab_downloader: "أداة التنزيل",
    settings_tab_converter: "المحوّل",
    settings_advanced_tools_title: "الإعدادات المتقدمة ومسارات الأدوات",
    settings_advanced_tools_subtitle: "وسيطات yt-dlp المخصّصة ومسارات yt-dlp وFFmpeg وDeno وaria2c",
    default_download_folder: "مجلد الحفظ الافتراضي",
    download_folder_placeholder: "أدخل مسار مجلد الحفظ",
    interface_language: "لغة الواجهة",
    theme_label: "السمة",
    prevent_suspend: "منع وضع السكون",
    prevent_suspend_desc: "إبقاء الجهاز نشطًا أثناء التنزيل",
    allow_preview_updates: "التحديثات التجريبية",
    allow_preview_updates_desc: "تضمين الإصدارات التجريبية عند التحقق من التحديثات",
    history_length_label: "مدة حفظ السجل",
    history_never: "دون حفظ",
    history_one_day: "يوم واحد",
    history_one_week: "أسبوع واحد",
    history_one_month: "شهر واحد",
    history_three_months: "3 أشهر",
    history_six_months: "6 أشهر",
    history_one_year: "سنة واحدة",
    history_forever: "دائمًا",
    fast_download_label: "التنزيل السريع",
    fast_download_desc: "تجاوز نافذة الاستكشاف والبدء بالإعدادات الافتراضية",
    simplified_mode_label: "الوضع المبسّط",
    simplified_mode_desc: "إظهار خانة رابط فقط في الشاشة الرئيسية والتنزيل مباشرة إلى مجلد الحفظ الافتراضي",
    warn_duplicate_label: "التنبيه عند التكرار",
    warn_duplicate_desc: "عرض تأكيد قبل تنزيل رابط أو ملف موجود",
    auto_use_keyring_label: "استخدام حسابات سلسلة المفاتيح تلقائيًا",
    auto_use_keyring_desc: "مطابقة رابط التنزيل بحساب محفوظ في سلسلة المفاتيح تلقائيًا",
    max_concurrent_downloads: "الحد الأقصى للتنزيلات المتزامنة",
    overwrite_existing_label: "الكتابة فوق الملفات الموجودة",
    limit_characters_label: "تقييد أحرف أسماء الملفات",
    limit_characters_desc: "قصر أسماء الملفات على الأحرف المتوافقة مع Windows",
    include_media_id_label: "إضافة معرّف الوسائط إلى العنوان",
    include_auto_subtitles_label: "عرض الترجمات المولّدة تلقائيًا",
    include_super_resolutions_label: "عرض صيغ الدقة الفائقة",
    preferred_audio_language_label: "لغة الصوت المفضّلة",
    preferred_audio_language_desc: "تفضيل هذه اللغة الصوتية عند تنزيل الفيديو",
    keep_original_audio_label: "الاحتفاظ بالصوت الأصلي مع اللغة المفضّلة",
    keep_original_audio_desc: "تنزيل المسار الصوتي الأصلي مع اللغة المفضّلة في ملف واحد (يُحفظ بصيغة MKV تلقائيًا عند وجود مسارين)",
    preferred_subtitle_language_label: "لغة الترجمة المفضّلة",
    preferred_subtitle_language_desc: "تحديد لغة الترجمة هذه تلقائيًا متى توفرت",
    audio_lang_original_only: "الأصلي فقط",
    lang_none: "بلا تحديد تلقائي",
    lang_ar: "العربية",
    lang_en: "الإنجليزية",
    lang_fr: "الفرنسية",
    lang_es: "الإسبانية",
    lang_de: "الألمانية",
    lang_tr: "التركية",
    lang_ja: "اليابانية",
    lang_ko: "الكورية",
    lang_ru: "الروسية",
    lang_zh: "الصينية",
    preferred_video_codec_label: "ترميز الفيديو المفضل",
    preferred_audio_codec_label: "ترميز الصوت المفضل",
    preferred_subtitle_format_label: "صيغة الترجمة المفضلة",
    preferred_frame_rate_label: "معدل الإطارات المفضل",
    codec_any: "تلقائي",
    use_part_files_label: "استخدام الملفات المؤقتة (.part)",
    sponsor_block_label: "تفعيل SponsorBlock لـ YouTube",
    sponsor_block_desc: "إزالة المقاطع الترويجية المدعومة تلقائيًا",
    limit_speed_label: "تقييد سرعة التنزيل",
    speed_limit_kib_label: "حد السرعة (\u{2066}KiB/s\u{2069})",
    proxy_url_label: "رابط الوكيل (Proxy)",
    proxy_url_placeholder: "أدخل رابط الوكيل",
    cookies_file_label: "ملف تعريفات الارتباط",
    select_cookies_file: "اختيار ملف",
    clear_cookies_file: "إزالة الملف",
    no_file_selected: "لم يُحدّد ملف",
    cookies_browser_label: "استيراد تعريفات الارتباط من المتصفح",
    browser_none: "لا شيء",
    use_aria_label: "استخدام aria2c",
    use_aria_desc: "مسرّع تنزيل متعدد الاتصالات",
    aria_max_connections_label: "الاتصالات القصوى لكل خادم (\u{2066}-x\u{2069})",
    aria_min_split_size_label: "أدنى حجم للتقسيم (\u{2066}MiB\u{2069})",
    ytdlp_discovery_args_label: "وسيطات استكشاف yt-dlp",
    ytdlp_download_args_label: "وسيطات تنزيل yt-dlp",
    ytdlp_path_label: "مسار yt-dlp",
    ytdlp_path_placeholder: "أدخل مسار yt-dlp (اختياري)",
    ffmpeg_path_label: "مسار ffmpeg",
    ffmpeg_path_placeholder: "أدخل مسار ffmpeg (اختياري)",
    deno_path_label: "مسار deno",
    aria2c_path_label: "مسار aria2c",
    browse_label: "استعراض",
    translate_metadata_label: "ترجمة البيانات الوصفية والفصول",
    embed_metadata_label: "تضمين البيانات الوصفية",
    remove_source_data_label: "إزالة بيانات المصدر",
    embed_thumbnails_label: "تضمين الصور المصغّرة",
    crop_audio_thumbnails_label: "قص الصور المصغّرة للصوت",
    embed_chapters_label: "تضمين الفصول",
    embed_subtitles_label: "تضمين الترجمات",
    postprocessing_threads_label: "خيوط المعالجة في FFmpeg",
    post_processor_args_label: "وسيطات ما بعد المعالجة",
    pp_add_arg: "إضافة وسيط",
    pp_edit_arg: "تعديل الوسيط",
    pp_delete_arg: "حذف الوسيط",
    pp_name_label: "الاسم",
    pp_processor_label: "المعالج اللاحق",
    pp_executable_label: "الأداة التنفيذية",
    pp_args_label: "الوسيطات",
    pp_empty: "لا توجد وسيطات مخصّصة",
    tool_available: "متوفر",
    tool_missing: "غير موجود",
    recheck: "إعادة الفحص",
    save_settings: "حفظ الإعدادات",
    settings_saved: "حُفظت الإعدادات",

    history_title: "سجل التنزيلات",
    history_search_placeholder: "ابحث في السجل",
    history_sort_newest: "الأحدث أولًا",
    history_sort_oldest: "الأقدم أولًا",
    history_clear_all: "مسح السجل",
    history_download_again: "تنزيل مجددًا",
    history_delete_entry: "حذف",
    history_empty: "السجل فارغ",

    keyring_title: "سلسلة المفاتيح",
    keyring_search_placeholder: "ابحث في سلسلة المفاتيح",
    keyring_add: "إضافة اعتماد",
    keyring_edit: "تعديل الاعتماد",
    keyring_delete: "حذف الاعتماد",
    keyring_name_label: "اسم الاعتماد",
    keyring_name_placeholder: "أدخل اسم الاعتماد",
    keyring_url_label: "الرابط",
    keyring_url_placeholder: "أدخل رابط الموقع (اختياري)",
    keyring_empty: "لا توجد بيانات اعتماد محفوظة",
    no_search_results: "لا توجد نتائج مطابقة",
    action_save: "حفظ",
    action_edit: "تعديل",
    action_delete: "حذف",
    action_close: "إغلاق",
    action_confirm: "تأكيد",

    about_title: "حول BearDL",
    about_description: "أداة سريعة لتنزيل الفيديو والصوت من الويب بواجهة عربية أصيلة.",
    about_tab_changelog: "سجل التغييرات",
    about_tab_debugging: "التشخيص",
    about_tab_credits: "الشكر",
    about_issues: "البلاغات",
    about_copy_debug_info: "نسخ معلومات التشخيص",
    about_changelog_notes: "• محرك Rust + GPUI أصلي وخفيف بواجهة مطابقة لتصميم WinUI 3.\n• دعم كامل للغة العربية واتجاه RTL مع أزرار نافذة وشريط قوائم مدمج.\n• حفظ التنزيلات واستئنافها، والسجل، وسلسلة المفاتيح، وتكامل امتداد المتصفح.",
    check_for_updates: "التحقق من التحديثات",
    checking_updates: "جارٍ التحقق من التحديثات…",
    current_version_label: "الإصدار الحالي",
    update_available_label: "يتوفر تحديث جديد",
    up_to_date_label: "التطبيق على أحدث إصدار",
    update_check_failed: "تعذّر التحقق من التحديثات",
    open_release_page: "فتح صفحة الإصدار",
    attribution_nickvision: "© BearDL 2026 · مبني على Nickvision Parabolic (GPLv3)",
    translation_credits: "",
};

static ENGLISH_STRINGS: Strings = Strings {
    app_title: "BearDL",

    tab_downloads: "Downloads",
    tab_settings: "Settings",

    menu_file: "File",
    menu_edit: "Edit",
    menu_view: "View",
    menu_downloads: "Downloads",
    menu_help: "Help",
    menu_quit: "Quit",
    menu_preferences: "Preferences",
    menu_report_bug: "Report a Bug",
    menu_discussions: "Discussions",
    action_add_short: "Add",
    nav_all: "All",
    nav_running: "Running",
    nav_queued: "Queued",
    nav_completed: "Completed",
    nav_failed: "Failed",
    nav_save_folder: "Save Folder",
    nav_history: "History",
    nav_keyring: "Keyring",
    nav_settings: "Settings",
    nav_about: "About",
    action_add_download: "Add Download",

    toggle_language_label: "English",
    theme_system: "System",
    theme_light: "Light",
    theme_dark: "Dark",

    quick_url_placeholder: "Enter media URL",
    action_paste: "Paste",
    action_customize: "Customize",
    action_download: "Download",
    clipboard_detected: "URL detected in clipboard",
    action_use_url: "Use URL",
    empty_downloads_title: "Download Media",
    empty_downloads_subtitle: "Add a video, audio, or playlist URL to start downloading",
    empty_filtered_title: "No Downloads",
    empty_filtered_subtitle: "There are no downloads in this category",
    hint_paste_shortcut: "Ctrl+V to paste URL",
    hint_batch_file: "Batch .txt file",
    hint_enter_submit: "Enter to start",

    url_label: "Media URL",
    url_placeholder: "Enter media URL",
    fetch_info: "Fetch Info",
    fetching_info: "Fetching info…",
    start_download: "Start Download",
    dismiss: "Dismiss",
    best_video_quality: "Best video quality",
    audio_only: "Audio only",
    save_folder: "Save folder",
    discovery_interrupted: "Could not fetch media info",
    modal_add_download_title: "Add Download",
    action_discover: "Discover",
    discovering_media: "Discovering media…",
    discovering_hint: "This may take some time…",
    select_batch_file: "Select Batch File",
    use_authentication: "Use Authentication",
    credential_label: "Credential",
    manual_credential: "Manual Credential",
    username_label: "Username",
    username_placeholder: "Enter username",
    password_label: "Password",
    password_placeholder: "Enter password",
    download_immediately_video: "Download Immediately as Video",
    download_immediately_audio: "Download Immediately as Audio",
    download_immediately_hint: "Download directly using previous options without showing configuration",
    tab_general: "General",
    tab_items: "Items",
    tab_subtitles: "Subtitles",
    tab_advanced: "Advanced",
    file_name_label: "File Name",
    file_name_placeholder: "Enter file name",
    revert_to_title: "Revert to Title",
    select_save_folder: "Select Save Folder",
    file_type_label: "File Type",
    generic_type_note: "Generic types do not support embedding thumbnails and subtitles.",
    video_format_label: "Video Format",
    audio_format_label: "Audio Format",
    suggested_video_resolution: "Suggested Video Resolution",
    suggested_audio_bitrate: "Suggested Audio Bitrate",
    quality_best: "Best",
    quality_worst: "Worst",
    quality_none: "None",
    search_subtitles_placeholder: "Search subtitles",
    no_subtitles_available: "No subtitles available",
    playlist_subtitles_note: "Note: Some playlist items may not contain selected subtitles.",
    action_select_all: "Select All",
    action_deselect_all: "Deselect All",
    split_chapters: "Split Chapters",
    split_chapters_desc: "Split files by embedded chapters",
    export_description: "Export Description",
    export_description_desc: "Save media description to a separate text file",
    exclude_from_history: "Exclude from History",
    reverse_order: "Reverse Order",
    number_titles: "Number Titles",
    export_m3u: "Export M3U Playlist",
    post_processor_arg_label: "Post-Processing Arguments",
    start_time_label: "Start Time",
    end_time_label: "End Time",
    time_placeholder: "HH:MM:SS",
    total_duration_label: "Total Duration",
    subtitle_auto_badge: "Auto",
    timeframe_invalid_error: "Invalid time frame or exceeds media duration (HH:MM:SS)",
    playlist_trim_label: "Trim",
    action_back: "Back",

    ftype_video: "Video (Generic)",
    ftype_mp4: "MP4 (Video)",
    ftype_webm: "WEBM (Video)",
    ftype_mkv: "MKV (Video)",
    ftype_mov: "MOV (Video)",
    ftype_avi: "AVI (Video)",
    ftype_audio: "Audio (Generic)",
    ftype_mp3: "MP3 (Audio)",
    ftype_m4a: "M4A (Audio)",
    ftype_opus: "OPUS (Audio)",
    ftype_flac: "FLAC (Audio)",
    ftype_wav: "WAV (Audio)",
    ftype_ogg: "OGG (Audio)",

    status_queued: "Queued",
    status_starting: "Starting",
    status_downloading: "Downloading",
    status_post_processing: "Post-processing",
    status_paused: "Paused",
    status_stopped: "Stopped",
    status_completed: "Completed",
    status_cancelled: "Cancelled",
    status_failed: "Failed",

    action_cancel: "Cancel",
    action_retry: "Retry",
    action_open_folder: "Open folder",
    action_clear: "Clear",
    action_pause: "Pause",
    action_resume: "Resume",
    action_stop: "Stop",
    action_play: "Play",
    action_copy_path: "Copy Path",
    action_view_log: "View Log",
    action_hide_log: "Hide Log",
    action_copy_log: "Copy Log",
    path_copied: "Path copied to clipboard",
    log_copied: "Log copied to clipboard",
    log_empty: "No log output yet.",

    action_stop_all: "Stop All",
    action_retry_all: "Retry All",
    action_clear_queued: "Clear Queued",
    action_clear_completed: "Clear Completed",
    action_more: "More",
    action_pause: "Pause",
    action_resume: "Resume",
    action_stop: "Stop",
    action_play: "Play",
    action_copy_file: "Copy File",
    action_copy_path: "Copy Path",
    action_open_folder: "Open Folder",
    action_retry: "Retry",
    action_remove: "Remove",
    action_toggle_log: "Toggle Log",
    file_copied: "File copied to clipboard",
    disclaimer_title: "Legal Copyright Disclaimer",
    disclaimer_body: "Videos on YouTube and other sites may be subject to DMCA protection. The authors of BearDL do not endorse, and are not responsible for, the use of this application in means that will violate these laws.",
    disclaimer_dont_show_again: "Don't show this message again",
    disclaimer_accept: "I understand",
    close_confirm_title: "Active Downloads",
    close_confirm_body: "Downloads are still running or queued. Stop them and exit BearDL?",
    close_confirm_stop_and_exit: "Stop & Exit",
    close_confirm_cancel: "Cancel",
    recovery_title: "Recover Downloads?",
    recovery_message: "Unfinished downloads were found from a previous session. Would you like to recover them?",
    action_recover_downloads: "Recover Downloads",
    action_ignore: "Ignore",
    duplicate_title: "Duplicate Downloads",
    duplicate_message: "This item already exists in the download queue or save folder.",
    action_download_anyway: "Download Anyway",

    filter_all: "All",
    filter_active: "Active",
    filter_completed: "Completed",
    filter_failed: "Failed",

    settings_tab_ui: "User Interface",
    settings_tab_downloads: "Downloads",
    settings_tab_downloader: "Downloader",
    settings_tab_converter: "Converter",
    settings_advanced_tools_title: "Advanced & Executable Paths",
    settings_advanced_tools_subtitle: "Custom yt-dlp arguments and tool executable paths",
    default_download_folder: "Default download folder",
    download_folder_placeholder: "Enter download folder path",
    interface_language: "Interface language",
    theme_label: "Theme",
    prevent_suspend: "Prevent Suspend",
    prevent_suspend_desc: "Keep computer awake while downloads are running",
    allow_preview_updates: "Preview Updates",
    allow_preview_updates_desc: "Include preview releases when checking for updates",
    history_length_label: "History Length",
    history_never: "Never",
    history_one_day: "One Day",
    history_one_week: "One Week",
    history_one_month: "One Month",
    history_three_months: "Three Months",
    history_six_months: "Six Months",
    history_one_year: "One Year",
    history_forever: "Forever",
    fast_download_label: "Fast Download",
    fast_download_desc: "Skip discovery modal and start with default presets",
    simplified_mode_label: "Simplified Mode",
    simplified_mode_desc: "Show only a centered URL box on the main screen and download directly to the default save folder",
    warn_duplicate_label: "Warn Before Duplicate",
    warn_duplicate_desc: "Prompt before downloading a duplicate URL or file",
    auto_use_keyring_label: "Auto-use keyring credentials",
    auto_use_keyring_desc: "Automatically match download URLs with saved keyring credentials",
    max_concurrent_downloads: "Max concurrent downloads",
    overwrite_existing_label: "Overwrite Existing Files",
    limit_characters_label: "Limit Filename Characters",
    limit_characters_desc: "Restrict filenames to Windows-compatible characters",
    include_media_id_label: "Include Media ID in Title",
    include_auto_subtitles_label: "Include Auto-Generated Subtitles",
    include_super_resolutions_label: "Include Super Resolutions",
    preferred_audio_language_label: "Preferred Audio Language",
    preferred_audio_language_desc: "Prefer this audio language when downloading videos",
    keep_original_audio_label: "Keep Original Audio with Preferred Language",
    keep_original_audio_desc: "Download the original audio track alongside the preferred language (automatically saves as MKV when two tracks are present)",
    preferred_subtitle_language_label: "Preferred Subtitle Language",
    preferred_subtitle_language_desc: "Automatically select this subtitle language when available",
    audio_lang_original_only: "Original Only",
    lang_none: "None",
    lang_ar: "Arabic",
    lang_en: "English",
    lang_fr: "French",
    lang_es: "Spanish",
    lang_de: "German",
    lang_tr: "Turkish",
    lang_ja: "Japanese",
    lang_ko: "Korean",
    lang_ru: "Russian",
    lang_zh: "Chinese",
    preferred_video_codec_label: "Preferred Video Codec",
    preferred_audio_codec_label: "Preferred Audio Codec",
    preferred_subtitle_format_label: "Preferred Subtitle Format",
    preferred_frame_rate_label: "Preferred Frame Rate",
    codec_any: "Any",
    use_part_files_label: "Use Part Files",
    sponsor_block_label: "YouTube SponsorBlock",
    sponsor_block_desc: "Remove sponsored segments automatically",
    limit_speed_label: "Limit Download Speed",
    speed_limit_kib_label: "Speed Limit (KiB/s)",
    proxy_url_label: "Proxy URL",
    proxy_url_placeholder: "Enter proxy URL",
    cookies_file_label: "Cookies File",
    select_cookies_file: "Select File",
    clear_cookies_file: "Clear File",
    no_file_selected: "No file selected",
    cookies_browser_label: "Cookies from Browser",
    browser_none: "None",
    use_aria_label: "Use aria2c",
    use_aria_desc: "Multi-connection download accelerator",
    aria_max_connections_label: "Max Connections Per Server (-x)",
    aria_min_split_size_label: "Minimum Split Size (MiB)",
    ytdlp_discovery_args_label: "yt-dlp Discovery Arguments",
    ytdlp_download_args_label: "yt-dlp Download Arguments",
    ytdlp_path_label: "yt-dlp path",
    ytdlp_path_placeholder: "Enter yt-dlp path (optional)",
    ffmpeg_path_label: "ffmpeg path",
    ffmpeg_path_placeholder: "Enter ffmpeg path (optional)",
    deno_path_label: "deno path",
    aria2c_path_label: "aria2c path",
    browse_label: "Browse",
    translate_metadata_label: "Translate Metadata & Chapters",
    embed_metadata_label: "Embed Metadata",
    remove_source_data_label: "Remove Source Data",
    embed_thumbnails_label: "Embed Thumbnails",
    crop_audio_thumbnails_label: "Crop Audio Thumbnails",
    embed_chapters_label: "Embed Chapters",
    embed_subtitles_label: "Embed Subtitles",
    postprocessing_threads_label: "FFmpeg Threads",
    post_processor_args_label: "Post-Processor Arguments",
    pp_add_arg: "Add Argument",
    pp_edit_arg: "Edit Argument",
    pp_delete_arg: "Delete Argument",
    pp_name_label: "Name",
    pp_processor_label: "Post Processor",
    pp_executable_label: "Executable",
    pp_args_label: "Arguments",
    pp_empty: "No custom arguments",
    tool_available: "Available",
    tool_missing: "Missing",
    recheck: "Recheck",
    save_settings: "Save settings",
    settings_saved: "Settings saved",

    history_title: "Download History",
    history_search_placeholder: "Search history",
    history_sort_newest: "Newest First",
    history_sort_oldest: "Oldest First",
    history_clear_all: "Clear History",
    history_download_again: "Download Again",
    history_delete_entry: "Delete",
    history_empty: "No History",

    keyring_title: "Keyring",
    keyring_search_placeholder: "Search keyring",
    keyring_add: "Add Credential",
    keyring_edit: "Edit Credential",
    keyring_delete: "Delete Credential",
    keyring_name_label: "Credential Name",
    keyring_name_placeholder: "Enter credential name",
    keyring_url_label: "URL",
    keyring_url_placeholder: "Enter site URL (optional)",
    keyring_empty: "No saved credentials",
    no_search_results: "No Matching Results",
    action_save: "Save",
    action_edit: "Edit",
    action_delete: "Delete",
    action_close: "Close",
    action_confirm: "Confirm",

    about_title: "About BearDL",
    about_description: "Fast web video and audio downloader with native Arabic RTL support.",
    about_tab_changelog: "Changelog",
    about_tab_debugging: "Debugging",
    about_tab_credits: "Credits",
    about_issues: "Issues",
    about_copy_debug_info: "Copy Debug Info",
    about_changelog_notes: "• Native Rust + GPUI engine with 1:1 WinUI 3 visual and interaction parity.\n• Full Arabic RTL and English LTR layout support with integrated TitleBar.\n• Download recovery, SQLite history, encrypted keyring, and browser extension IPC.",
    check_for_updates: "Check for Updates",
    checking_updates: "Checking for updates…",
    current_version_label: "Current Version",
    update_available_label: "New Update Available",
    up_to_date_label: "Application is Up to Date",
    update_check_failed: "Could not check for updates",
    open_release_page: "Open Release Page",
    attribution_nickvision: "© BearDL 2026 · Based on Nickvision Parabolic (GPLv3)",
    translation_credits: "BearDL Contributors",
};

impl Strings {
    pub fn for_lang(lang: Language) -> &'static Self {
        match lang {
            Language::Arabic => &ARABIC_STRINGS,
            Language::English => &ENGLISH_STRINGS,
        }
    }
}

pub fn media_file_type_label(ft: MediaFileType, lang: Language) -> &'static str {
    let s = Strings::for_lang(lang);
    match ft {
        MediaFileType::Video => s.ftype_video,
        MediaFileType::Mp4 => s.ftype_mp4,
        MediaFileType::Webm => s.ftype_webm,
        MediaFileType::Mkv => s.ftype_mkv,
        MediaFileType::Mov => s.ftype_mov,
        MediaFileType::Avi => s.ftype_avi,
        MediaFileType::Audio => s.ftype_audio,
        MediaFileType::Mp3 => s.ftype_mp3,
        MediaFileType::M4a => s.ftype_m4a,
        MediaFileType::Opus => s.ftype_opus,
        MediaFileType::Flac => s.ftype_flac,
        MediaFileType::Wav => s.ftype_wav,
        MediaFileType::Ogg => s.ftype_ogg,
    }
}

pub fn history_length_label(hl: HistoryLength, lang: Language) -> &'static str {
    let s = Strings::for_lang(lang);
    match hl {
        HistoryLength::Never => s.history_never,
        HistoryLength::OneDay => s.history_one_day,
        HistoryLength::OneWeek => s.history_one_week,
        HistoryLength::OneMonth => s.history_one_month,
        HistoryLength::ThreeMonths => s.history_three_months,
        HistoryLength::SixMonths => s.history_six_months,
        HistoryLength::OneYear => s.history_one_year,
        HistoryLength::Forever => s.history_forever,
    }
}

#[cfg(test)]
impl Strings {
    fn all_values(&self) -> Vec<&'static str> {
        vec![
            self.app_title,
            self.tab_downloads,
            self.tab_settings,
            self.menu_file,
            self.menu_edit,
            self.menu_view,
            self.menu_downloads,
            self.menu_help,
            self.menu_quit,
            self.menu_preferences,
            self.menu_report_bug,
            self.menu_discussions,
            self.action_add_short,
            self.nav_all,
            self.nav_running,
            self.nav_queued,
            self.nav_completed,
            self.nav_failed,
            self.nav_save_folder,
            self.nav_history,
            self.nav_keyring,
            self.nav_settings,
            self.nav_about,
            self.action_add_download,
            self.toggle_language_label,
            self.theme_system,
            self.theme_light,
            self.theme_dark,
            self.quick_url_placeholder,
            self.action_paste,
            self.action_customize,
            self.action_download,
            self.clipboard_detected,
            self.action_use_url,
            self.empty_downloads_title,
            self.empty_downloads_subtitle,
            self.empty_filtered_title,
            self.empty_filtered_subtitle,
            self.hint_paste_shortcut,
            self.hint_batch_file,
            self.hint_enter_submit,
            self.url_label,
            self.url_placeholder,
            self.fetch_info,
            self.fetching_info,
            self.start_download,
            self.dismiss,
            self.best_video_quality,
            self.audio_only,
            self.save_folder,
            self.discovery_interrupted,
            self.modal_add_download_title,
            self.action_discover,
            self.discovering_media,
            self.discovering_hint,
            self.select_batch_file,
            self.use_authentication,
            self.credential_label,
            self.manual_credential,
            self.username_label,
            self.username_placeholder,
            self.password_label,
            self.password_placeholder,
            self.download_immediately_video,
            self.download_immediately_audio,
            self.download_immediately_hint,
            self.tab_general,
            self.tab_items,
            self.tab_subtitles,
            self.tab_advanced,
            self.file_name_label,
            self.file_name_placeholder,
            self.revert_to_title,
            self.select_save_folder,
            self.file_type_label,
            self.generic_type_note,
            self.video_format_label,
            self.audio_format_label,
            self.suggested_video_resolution,
            self.suggested_audio_bitrate,
            self.quality_best,
            self.quality_worst,
            self.quality_none,
            self.search_subtitles_placeholder,
            self.no_subtitles_available,
            self.playlist_subtitles_note,
            self.action_select_all,
            self.action_deselect_all,
            self.split_chapters,
            self.split_chapters_desc,
            self.export_description,
            self.export_description_desc,
            self.exclude_from_history,
            self.reverse_order,
            self.number_titles,
            self.export_m3u,
            self.post_processor_arg_label,
            self.start_time_label,
            self.end_time_label,
            self.time_placeholder,
            self.total_duration_label,
            self.subtitle_auto_badge,
            self.timeframe_invalid_error,
            self.playlist_trim_label,
            self.action_back,
            self.ftype_video,
            self.ftype_mp4,
            self.ftype_webm,
            self.ftype_mkv,
            self.ftype_mov,
            self.ftype_avi,
            self.ftype_audio,
            self.ftype_mp3,
            self.ftype_m4a,
            self.ftype_opus,
            self.ftype_flac,
            self.ftype_wav,
            self.ftype_ogg,
            self.status_queued,
            self.status_starting,
            self.status_downloading,
            self.status_post_processing,
            self.status_paused,
            self.status_stopped,
            self.status_completed,
            self.status_cancelled,
            self.status_failed,
            self.action_cancel,
            self.action_retry,
            self.action_open_folder,
            self.action_clear,
            self.action_pause,
            self.action_resume,
            self.action_stop,
            self.action_play,
            self.action_copy_path,
            self.action_view_log,
            self.action_hide_log,
            self.action_copy_log,
            self.path_copied,
            self.log_copied,
            self.log_empty,
            self.action_stop_all,
            self.action_retry_all,
            self.action_clear_queued,
            self.action_clear_completed,
            self.action_more,
            self.action_pause,
            self.action_resume,
            self.action_stop,
            self.action_play,
            self.action_copy_file,
            self.action_copy_path,
            self.action_open_folder,
            self.action_retry,
            self.action_remove,
            self.action_toggle_log,
            self.file_copied,
            self.disclaimer_title,
            self.disclaimer_body,
            self.disclaimer_dont_show_again,
            self.disclaimer_accept,
            self.close_confirm_title,
            self.close_confirm_body,
            self.close_confirm_stop_and_exit,
            self.close_confirm_cancel,
            self.recovery_title,
            self.recovery_message,
            self.action_recover_downloads,
            self.action_ignore,
            self.duplicate_title,
            self.duplicate_message,
            self.action_download_anyway,
            self.filter_all,
            self.filter_active,
            self.filter_completed,
            self.filter_failed,
            self.settings_tab_ui,
            self.settings_tab_downloads,
            self.settings_tab_downloader,
            self.settings_tab_converter,
            self.settings_advanced_tools_title,
            self.settings_advanced_tools_subtitle,
            self.default_download_folder,
            self.download_folder_placeholder,
            self.interface_language,
            self.theme_label,
            self.prevent_suspend,
            self.prevent_suspend_desc,
            self.allow_preview_updates,
            self.allow_preview_updates_desc,
            self.history_length_label,
            self.history_never,
            self.history_one_day,
            self.history_one_week,
            self.history_one_month,
            self.history_three_months,
            self.history_six_months,
            self.history_one_year,
            self.history_forever,
            self.fast_download_label,
            self.fast_download_desc,
            self.simplified_mode_label,
            self.simplified_mode_desc,
            self.warn_duplicate_label,
            self.warn_duplicate_desc,
            self.auto_use_keyring_label,
            self.auto_use_keyring_desc,
            self.max_concurrent_downloads,
            self.overwrite_existing_label,
            self.limit_characters_label,
            self.limit_characters_desc,
            self.include_media_id_label,
            self.include_auto_subtitles_label,
            self.include_super_resolutions_label,
            self.preferred_audio_language_label,
            self.preferred_audio_language_desc,
            self.keep_original_audio_label,
            self.keep_original_audio_desc,
            self.preferred_subtitle_language_label,
            self.preferred_subtitle_language_desc,
            self.audio_lang_original_only,
            self.lang_none,
            self.lang_ar,
            self.lang_en,
            self.lang_fr,
            self.lang_es,
            self.lang_de,
            self.lang_tr,
            self.lang_ja,
            self.lang_ko,
            self.lang_ru,
            self.lang_zh,
            self.preferred_video_codec_label,
            self.preferred_audio_codec_label,
            self.preferred_subtitle_format_label,
            self.preferred_frame_rate_label,
            self.codec_any,
            self.use_part_files_label,
            self.sponsor_block_label,
            self.sponsor_block_desc,
            self.limit_speed_label,
            self.speed_limit_kib_label,
            self.proxy_url_label,
            self.proxy_url_placeholder,
            self.cookies_file_label,
            self.select_cookies_file,
            self.clear_cookies_file,
            self.no_file_selected,
            self.cookies_browser_label,
            self.browser_none,
            self.use_aria_label,
            self.use_aria_desc,
            self.aria_max_connections_label,
            self.aria_min_split_size_label,
            self.ytdlp_discovery_args_label,
            self.ytdlp_download_args_label,
            self.ytdlp_path_label,
            self.ytdlp_path_placeholder,
            self.ffmpeg_path_label,
            self.ffmpeg_path_placeholder,
            self.deno_path_label,
            self.aria2c_path_label,
            self.browse_label,
            self.translate_metadata_label,
            self.embed_metadata_label,
            self.remove_source_data_label,
            self.embed_thumbnails_label,
            self.crop_audio_thumbnails_label,
            self.embed_chapters_label,
            self.embed_subtitles_label,
            self.postprocessing_threads_label,
            self.post_processor_args_label,
            self.pp_add_arg,
            self.pp_edit_arg,
            self.pp_delete_arg,
            self.pp_name_label,
            self.pp_processor_label,
            self.pp_executable_label,
            self.pp_args_label,
            self.pp_empty,
            self.tool_available,
            self.tool_missing,
            self.recheck,
            self.save_settings,
            self.settings_saved,
            self.history_title,
            self.history_search_placeholder,
            self.history_sort_newest,
            self.history_sort_oldest,
            self.history_clear_all,
            self.history_download_again,
            self.history_delete_entry,
            self.history_empty,
            self.keyring_title,
            self.keyring_search_placeholder,
            self.keyring_add,
            self.keyring_edit,
            self.keyring_delete,
            self.keyring_name_label,
            self.keyring_name_placeholder,
            self.keyring_url_label,
            self.keyring_url_placeholder,
            self.keyring_empty,
            self.no_search_results,
            self.action_save,
            self.action_edit,
            self.action_delete,
            self.action_close,
            self.action_confirm,
            self.about_title,
            self.about_description,
            self.about_tab_changelog,
            self.about_tab_debugging,
            self.about_tab_credits,
            self.about_issues,
            self.about_copy_debug_info,
            self.about_changelog_notes,
            self.check_for_updates,
            self.checking_updates,
            self.current_version_label,
            self.update_available_label,
            self.up_to_date_label,
            self.update_check_failed,
            self.open_release_page,
            self.attribution_nickvision,
            self.translation_credits,
        ]
    }
}

pub fn localize_core_error(err: &CoreError, lang: Language) -> String {
    match (lang, err) {
        (Language::Arabic, CoreError::InvalidUrl(_)) => {
            "الرابط غير صالح؛ أدخل رابط HTTP أو HTTPS صحيحًا.".to_string()
        }
        (Language::English, CoreError::InvalidUrl(_)) => {
            "Invalid URL. Enter a valid HTTP or HTTPS link.".to_string()
        }
        (Language::Arabic, CoreError::ExecutableNotFound { tool, path }) => {
            if path.is_empty() {
                format!("أداة {tool} غير متوفرة؛ تحقق من المسار في الإعدادات.")
            } else {
                format!("تعذّر العثور على {tool} في المسار المحدد.")
            }
        }
        (Language::English, CoreError::ExecutableNotFound { tool, path }) => {
            if path.is_empty() {
                format!("{tool} was not found. Check Settings.")
            } else {
                format!("{tool} was not found at {path}.")
            }
        }
        (Language::Arabic, CoreError::DiscoveryFailed { stderr, .. }) => {
            let detail = stderr.lines().last().unwrap_or("").trim();
            if detail.is_empty() {
                Strings::for_lang(Language::Arabic)
                    .discovery_interrupted
                    .to_string()
            } else {
                format!("تعذّر جلب معلومات الوسائط: {detail}")
            }
        }
        (Language::English, CoreError::DiscoveryFailed { stderr, .. }) => {
            let detail = stderr.lines().last().unwrap_or("").trim();
            if detail.is_empty() {
                Strings::for_lang(Language::English)
                    .discovery_interrupted
                    .to_string()
            } else {
                format!("Could not fetch media info: {detail}")
            }
        }
        (Language::Arabic, CoreError::ParseError(_)) => {
            "تعذّر قراءة بيانات الوسائط العائدة من yt-dlp.".to_string()
        }
        (Language::English, CoreError::ParseError(_)) => {
            "Could not parse media information from yt-dlp.".to_string()
        }
        (Language::Arabic, CoreError::Cancelled) => "أُلغيت العملية.".to_string(),
        (Language::English, CoreError::Cancelled) => "Operation cancelled.".to_string(),
        (Language::Arabic, CoreError::Io(_)) => {
            "تعذّر الوصول إلى الملف أو تشغيل الأداة.".to_string()
        }
        (Language::English, CoreError::Io(e)) => format!("I/O error: {e}"),
        (Language::Arabic, CoreError::ConfigError(_)) => {
            "تعذّرت قراءة الإعدادات أو حفظها.".to_string()
        }
        (Language::English, CoreError::ConfigError(e)) => format!("Configuration error: {e}"),
        (Language::Arabic, CoreError::DatabaseError(_)) => {
            "تعذّرت قراءة قاعدة البيانات أو الكتابة فيها.".to_string()
        }
        (Language::English, CoreError::DatabaseError(e)) => format!("Database error: {e}"),
        (Language::Arabic, CoreError::KeyringError(_)) => {
            "تعذّر الوصول إلى سلسلة المفاتيح.".to_string()
        }
        (Language::English, CoreError::KeyringError(e)) => format!("Keyring error: {e}"),
        (Language::Arabic, CoreError::NetworkError(_)) => {
            "تعذّر الاتصال بالشبكة.".to_string()
        }
        (Language::English, CoreError::NetworkError(e)) => format!("Network error: {e}"),
    }
}

pub fn localize_download_failure(reason: &DownloadFailureReason, lang: Language) -> String {
    match (lang, reason) {
        (Language::Arabic, DownloadFailureReason::ToolMissing { tool, .. }) => {
            format!("أداة {tool} غير متوفرة؛ تحقق من الإعدادات.")
        }
        (Language::English, DownloadFailureReason::ToolMissing { tool, path }) => {
            if path.is_empty() {
                format!("{tool} was not found. Check Settings.")
            } else {
                format!("{tool} was not found at {path}.")
            }
        }
        (Language::Arabic, DownloadFailureReason::StartFailed(_)) => {
            "تعذّر بدء عملية التنزيل.".to_string()
        }
        (Language::English, DownloadFailureReason::StartFailed(detail)) => {
            format!("Failed to start download: {detail}")
        }
        (Language::Arabic, DownloadFailureReason::ProcessExited { code, detail }) => {
            if detail.is_empty() {
                format!("تعذّر إتمام التنزيل (رمز الخروج: {code:?}).")
            } else {
                format!("تعذّر إتمام التنزيل: {detail}")
            }
        }
        (Language::English, DownloadFailureReason::ProcessExited { code, detail }) => {
            format!("Exit code {code:?}: {detail}")
        }
        (Language::Arabic, DownloadFailureReason::IoError(_)) => {
            "حدث خطأ في قراءة مخرجات التنزيل.".to_string()
        }
        (Language::English, DownloadFailureReason::IoError(msg)) => msg.clone(),
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn downloads_count_label(lang: Language, count: usize) -> String {
    match lang {
        Language::Arabic => format_arabic_count(
            count,
            ArabicPluralForms {
                zero: "لا توجد تنزيلات",
                one: "تنزيل واحد",
                two_nom: "تنزيلان",
                few: "{n} تنزيلات",
                many: "{n} تنزيلًا",
                other: "{n} تنزيل",
            },
        ),
        Language::English => match count {
            0 => "No downloads".to_string(),
            1 => "1 download".to_string(),
            n => format!("{n} downloads"),
        },
    }
}

pub fn queued_count_label(lang: Language, count: usize) -> String {
    match lang {
        Language::Arabic => format_arabic_count(
            count,
            ArabicPluralForms {
                zero: "لا توجد تنزيلات منتظرة",
                one: "تنزيل واحد منتظر",
                two_nom: "تنزيلان منتظران",
                few: "{n} تنزيلات منتظرة",
                many: "{n} تنزيلًا منتظرًا",
                other: "{n} تنزيل منتظر",
            },
        ),
        Language::English => match count {
            0 => "No queued downloads".to_string(),
            1 => "1 queued download".to_string(),
            n => format!("{n} queued downloads"),
        },
    }
}

pub fn items_count_label(lang: Language, count: usize) -> String {
    match lang {
        Language::Arabic => format_arabic_count(
            count,
            ArabicPluralForms {
                zero: "لا توجد عناصر",
                one: "عنصر واحد",
                two_nom: "عنصران",
                few: "{n} عناصر",
                many: "{n} عنصرًا",
                other: "{n} عنصر",
            },
        ),
        Language::English => match count {
            0 => "No items".to_string(),
            1 => "1 item".to_string(),
            n => format!("{n} items"),
        },
    }
}

pub fn duplicates_count_label(lang: Language, count: usize) -> String {
    match lang {
        Language::Arabic => format_arabic_count(
            count,
            ArabicPluralForms {
                zero: "لا توجد عناصر مكررة",
                one: "عنصر واحد مكرر",
                two_nom: "عنصران مكرران",
                few: "{n} عناصر مكررة",
                many: "{n} عنصرًا مكررًا",
                other: "{n} عنصر مكرر",
            },
        ),
        Language::English => match count {
            0 => "No duplicate items".to_string(),
            1 => "1 duplicate item".to_string(),
            n => format!("{n} duplicate items"),
        },
    }
}

pub fn history_count_label(lang: Language, count: usize) -> String {
    match lang {
        Language::Arabic => format_arabic_count(
            count,
            ArabicPluralForms {
                zero: "لا توجد سجلات",
                one: "سجل واحد",
                two_nom: "سجلان",
                few: "{n} سجلات",
                many: "{n} سجلًا",
                other: "{n} سجل",
            },
        ),
        Language::English => match count {
            0 => "No history entries".to_string(),
            1 => "1 history entry".to_string(),
            n => format!("{n} history entries"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_plural_rules_cover_all_six_cldr_categories() {
        let cases = [
            (0, "لا توجد تنزيلات"),
            (1, "تنزيل واحد"),
            (2, "تنزيلان"),
            (3, "3 تنزيلات"),
            (10, "10 تنزيلات"),
            (11, "11 تنزيلًا"),
            (25, "25 تنزيلًا"),
            (100, "100 تنزيل"),
            (101, "101 تنزيل"),
            (102, "102 تنزيل"),
            (105, "105 تنزيلات"),
            (115, "115 تنزيلًا"),
        ];

        for (count, expected) in cases {
            assert_eq!(
                downloads_count_label(Language::Arabic, count),
                expected,
                "failed for count {count}"
            );
        }
    }

    #[test]
    fn additional_arabic_plural_helpers_cover_cldr_categories() {
        assert_eq!(queued_count_label(Language::Arabic, 0), "لا توجد تنزيلات منتظرة");
        assert_eq!(queued_count_label(Language::Arabic, 1), "تنزيل واحد منتظر");
        assert_eq!(queued_count_label(Language::Arabic, 2), "تنزيلان منتظران");
        assert_eq!(queued_count_label(Language::Arabic, 4), "4 تنزيلات منتظرة");
        assert_eq!(queued_count_label(Language::Arabic, 12), "12 تنزيلًا منتظرًا");
        assert_eq!(queued_count_label(Language::Arabic, 100), "100 تنزيل منتظر");

        assert_eq!(items_count_label(Language::Arabic, 0), "لا توجد عناصر");
        assert_eq!(items_count_label(Language::Arabic, 1), "عنصر واحد");
        assert_eq!(items_count_label(Language::Arabic, 2), "عنصران");
        assert_eq!(items_count_label(Language::Arabic, 5), "5 عناصر");
        assert_eq!(items_count_label(Language::Arabic, 15), "15 عنصرًا");
        assert_eq!(items_count_label(Language::Arabic, 100), "100 عنصر");

        assert_eq!(duplicates_count_label(Language::Arabic, 2), "عنصران مكرران");
        assert_eq!(duplicates_count_label(Language::Arabic, 11), "11 عنصرًا مكررًا");

        assert_eq!(history_count_label(Language::Arabic, 2), "سجلان");
        assert_eq!(history_count_label(Language::Arabic, 7), "7 سجلات");
        assert_eq!(history_count_label(Language::Arabic, 20), "20 سجلًا");
    }

    #[test]
    fn english_count_label_formats_singular_and_plural() {
        assert_eq!(downloads_count_label(Language::English, 0), "No downloads");
        assert_eq!(downloads_count_label(Language::English, 1), "1 download");
        assert_eq!(downloads_count_label(Language::English, 4), "4 downloads");
    }

    #[test]
    fn arabic_translation_credits_is_empty_and_media_file_types_covered() {
        let ar = Strings::for_lang(Language::Arabic);
        assert_eq!(ar.translation_credits, "");
        for ft in MediaFileType::ALL {
            assert!(!media_file_type_label(ft, Language::Arabic).is_empty());
            assert!(!media_file_type_label(ft, Language::English).is_empty());
        }
    }

    #[test]
    fn arabic_strings_contain_no_translationese_cliches() {
        let ar = Strings::for_lang(Language::Arabic);
        let prohibited = [
            "تم ",
            "تمت ",
            "قم ب",
            "الخاص ب",
            "الخاصة ب",
            "بشكل ",
            "بصورة ",
            "هنا",
            "فشل في",
            "يرجى",
            "الرجاء",
            "من خلال",
        ];

        let mut all = ar.all_values();
        for count in [0, 1, 2, 5, 14, 100] {
            let d = downloads_count_label(Language::Arabic, count);
            let q = queued_count_label(Language::Arabic, count);
            let i = items_count_label(Language::Arabic, count);
            let dup = duplicates_count_label(Language::Arabic, count);
            let h = history_count_label(Language::Arabic, count);
            for s in [d, q, i, dup, h] {
                for bad in prohibited {
                    assert!(
                        !s.contains(bad),
                        "prohibited translationese '{bad}' found in '{s}'"
                    );
                }
            }
        }

        all.extend([
            "لا توجد تنزيلات",
            "تنزيل واحد",
            "تنزيلان",
            "{n} تنزيلات",
            "{n} تنزيلًا",
            "{n} تنزيل",
        ]);

        for value in all {
            for bad in prohibited {
                assert!(
                    !value.contains(bad),
                    "prohibited translationese '{bad}' found in '{value}'"
                );
            }
        }
    }

    #[test]
    fn localized_core_and_download_errors_render_arabic_without_english_prefixes() {
        let missing = CoreError::ExecutableNotFound {
            tool: "yt-dlp".to_string(),
            path: String::new(),
        };
        let ar_missing = localize_core_error(&missing, Language::Arabic);
        assert!(ar_missing.contains("غير متوفرة"));
        assert!(!ar_missing.contains("Executable"));

        let invalid = CoreError::InvalidUrl("bad".to_string());
        let ar_invalid = localize_core_error(&invalid, Language::Arabic);
        assert!(ar_invalid.contains("الرابط غير صالح"));

        let failed = DownloadFailureReason::ProcessExited {
            code: Some(1),
            detail: String::new(),
        };
        let ar_failed = localize_download_failure(&failed, Language::Arabic);
        assert!(ar_failed.contains("تعذّر إتمام التنزيل"));
        assert!(!ar_failed.contains("Exit code"));
    }
}
