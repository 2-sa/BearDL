# خريطة مسار الاسم والترجمة

هذه خريطة محدودة للمسار الذي روجع، وليست بديلًا عن دليل المشروع.
الحالة والإذن الساري في [docs/CURRENT_TASK.md](docs/CURRENT_TASK.md).

## [TECH_STACK]

- .NET 10، وNickvision.Desktop 2026.5.3، وgettext؛ واجهتا WinUI وGTK.
- `Nickvision.Common.targets` يجمع ملفات اللغات باسم `parabolic.mo`.

## [SYSTEM_FLOW]

- `UI-05`: فتح الإعدادات والصفحات العربية → استخراج نصوص مساعد التصميم عند بناء الترجمة،
  وعرض أسماء اللغات بحجم متناسق مع بقاء رموزها المخزنة، وتوحيد عرض القوائم وحقول الإدخال (`MinWidth="180"`)، ووضع سهم التوسيع في `SettingsExpander` على يمين مفتاح التبديل في RTL (`ToggleSwitchHelper.ApplyExpanders`)، وتطابق حواف الأشرطة والقوائم في RTL وLTR عبر `ScrollViewportHelper.ReserveScrollbarRight="20"` مع وراثة اتجاه `FlowDirection` الطبيعي دون كسر RTL، وتمرير `PanelUserInterface` صراحةً إلى `GlassThemeHelper.AttachSettingsCard` لضمان ظهور بطاقة تصميم الواجهة، وإخفاء شارة الاختصارات العائمة (`KeyboardAcceleratorPlacementMode.Hidden`) ومحاذاة قائمة المساعدة المنبثقة (`FlyoutHelp`) حسب اتجاه الواجهة.
- `TIKTOK-01`: اكتشاف وتنزيل مقاطع TikTok وأغلب المواقع المعروفة → ترقية `yt-dlp` المدمج إلى `2026.10.21` وDeno إلى `2.9.8`، مع إضافة `tiktok_fix` في `resources/yt-dlp-plugins/tiktok_fix` لتوليد ترويسات تجاوز `HTTP Error 403` ودعم روابط المشاركة مع `impersonate=True`، وتحديث `Format.cs` و`Media.cs` و`DiscoveryResult.cs` و`YtdlpExecutableService.cs` و`StringExtensions.TryExtractHttpUri` لدعم الصيغ المدمجة (Video+Audio)، والمنشورات متعددة الوسائط، واستخلاص الروابط من نصوص المشاركة، وحماية تحميل الصور المصغرة.
- `COPY-01`: نسخ ملف مكتمل في Windows → `FileClipboard.CopyFileAsync` يكتب قائمة ملفات Unicode
  بصيغة Shell مع تأثير COPY → إمكان لصق الملف نفسه واستمرار بياناته بعد إغلاق المصدر.
- `UI-04`: الضغط على «تنزيل» في اقتراح الحافظة على Windows → `ClipboardUse_Click` يلتقط
  الرابط ويخفي الاقتراح → `AddDownloadDialog.StartDownloadAsync` يقرأ Fast Download:
  عند تفعيله يبدأ التجهيز الخلفي والتنزيل بمساره الحالي؛ وعند تعطيله يبدأ الاكتشاف وخيارات التنزيل.
  القبول: ضغطة واحدة مع تفعيل الإعداد، دون ضغط زر الشريط العلوي أو تغيير نصه، مع بقاء فحص التكرار.
- `L10N-01`: بدء التطبيق → تهيئة AppInfo → TranslationService يشتق المجال
  من EnglishShortName → اكتشاف مجلدات اللغات → تحميل العربية من `ar/parabolic.mo`.
- النتيجة المطلوبة: ظهور العربية في قائمة اللغات وقراءة ترجماتها، مع بقاء
  اسم العرض BearDL. اختلاف مجال التهيئة عن اسم ملف MO يجعل اللغات غير مكتشفة.
- `THEME-01`: بدء التطبيق أو تغيير السمة في الإعدادات (`Light` / `Dark` / `System`) → `MainWindow.ApplyTheme()`
  يضبط `PreferredTheme` لشريط العنوان و`RequestedTheme` على `WindowRoot` (`Window.Content`)
  و`MainGrid` معًا → تحدّث `MicaBackdrop` و`PopupRoot` خلفية النافذة والقوائم المنبثقة
  وفق السمة المختارة بدل البقاء على سمة نظام Windows. أُزيل الوضع الزجاجي (`Theme.Glass` / `ClearGlassBackdrop`) بالكامل لمنع انهيار WinUI 3 عند تبديل `SystemBackdrop`.
- `UI-01`: فتح النافذة الرئيسية على Windows → يفتح افتراضيًا على التصميم الحديث (`UseModernLayout = true` في الإعدادات مع ترحيل `ui-layout-mode.txt`)، بمقاس افتراضي مدمج `800×600` (`WindowGeometry` مع ترحيل `CompactWindowGeometryApplied`) وشريط تنقل جانبي عرضه `176px`، مع الإبقاء على خيار **«تصميم الواجهة» (`Interface Layout`)** في الإعدادات (`GlassThemeHelper.AttachSettingsCard`) للتبديل الحيّ بين **الكلاسيكي** و**الحديث** (`MainWindow.ApplyLayoutMode`).
- `UI-02`: بطاقة تنزيل Windows في كلا التصميمين → صورة مصغّرة `16:9` بحواف دائرية، وشارات حالة دلالية، وأرقام جدولية (`BearTabularTextStyle`)، وأزرار أيقونات `32×32` مع تلميحات وأسماء وصول مترجمة، والسجل داخل قائمة ⋯. بعد النجاح تظهر أزرار التشغيل والنسخ وفتح المجلد؛ يعرض النسخ نتيجته بأيقونة وتلميح مؤقت دون توسيع الزر.
- `UI-03`: الانتقال إلى الإعدادات أو فتح السجل والحسابات وإضافة التنزيل و«عن البرنامج» على Windows
  → عناوين وأسطح وحقول وقوائم متسقة (`InterfaceStyles.xaml`) عبر `ThemeDictionaries`. الإعدادات بتبويبات علوية، والسجل والحسابات ببحث وأوامر منفصلة عن بطاقات النتائج، وحوار التنزيل بأقسام وتبويبات ضمن قيود عرضه الحالية، وتسلسل الحوارات عبر `DialogQueueHelper`.

## [ARCHITECTURE]

- `Nickvision.Parabolic.WinUI/Helpers/FileClipboard.cs`: نقل الملف إلى حافظة Windows الأصلية
  مع ملكية الذاكرة والنافذة ومحاولات فتح محدودة؛ يستدعيه `DownloadRow` مع تسجيل أسباب الفشل.
  `tests/windows/ClipboardChecks.csproj` يضم المساعد الفعلي لفحص Shell على Actions قبل تغليف Windows.
- `Nickvision.Parabolic.WinUI/Helpers/DialogQueueHelper.cs`: ينظّم فتح حوارات `ContentDialog` وتأكيدات التكرار بالتتابع دون تداخل، مع دعم الإلغاء عند إغلاق النافذة.
- `Nickvision.Parabolic.WinUI/Helpers/ScrollViewportHelper.cs`: يضبط الهامش الجانبي المتماثل (`16px`) ويقيّد عرض المحتوى داخل `ScrollViewer`.
- `resources/po/POTFILES` يشمل مساعد إعدادات التصميم و`DialogQueueHelper`؛ يفحص
  `tests/windows/Verify-TranslationCatalogs.ps1` وجود ترجماته العربية في ناتج MO المنشور.
- `HostApplicationBuilderExtensions.cs` في Shared يهيئ الهوية الداخلية الثابتة.
- `MainWindowController.cs` يضبط ShortName الظاهر إلى BearDL؛ لا يغيّر EnglishShortName، ويوفر `SaveFolder` و`GetDebugInformationAsync` الآمن.
- `Nickvision.Common.targets` يولد الكتالوجات للواجهتين.
- `tests/windows/Verify-TranslationCatalogs.ps1` يطابق المجال مع كل ملفات اللغات
  المنشورة ويقرأ وجود ترجمة عربية؛ يعمل بعد Publish وقبل إنشاء المثبّت على Actions.
- `Nickvision.Parabolic.WinUI/Views/MainWindow.xaml` و`MainWindow.xaml.cs`: الجذر الخارجي
  `WindowRoot` يحتفظ باتجاه LTR لمناطق النقر في شريط العنوان ويتلقى `RequestedTheme`
  مباشرةً لأن `MicaBackdrop` و`PopupRoot` يراقبان جذر `Window.Content` لا الشبكة الداخلية `MainGrid`. تعريف `NavigationViewSelectionIndicatorForeground` داخل `NavigationView.Resources` يستخدم `ThemeDictionaries` صراحةً لتفادي استثناء XAML `0xc000027b`.
- السمات والتصميم بعد إزالة الوضع الزجاجي:
  - `Nickvision.Parabolic.WinUI/Helpers/GlassThemeHelper.cs`: احتُفظ باسمه، ويقتصر دوره على اختيار التصميم الكلاسيكي أو الحديث وحفظه؛ لا يحتوي وضعًا زجاجيًا أو بطاقة شفافية.
  - حُذف مساعد الوضع الزجاجي وملف CSS الخاص به في GNOME. تضبط الواجهة السمة عبر `Adw.StyleManager`، مع الإبقاء على فاتح وداكن والنظام في الواجهتين.
- مجلدات البيانات ومعرفات التطبيق والبروتوكول منفصلة عن نصوص العرض.
- `Nickvision.Parabolic.WinUI/Controls/DownloadRow.xaml` و`DownloadRow.xaml.cs`: تنسيق أزرار
  `UI-02` وتلميحاتها وأسماء الوصول وتبديل حالات الإيقاف المؤقت ونتيجة النسخ؛ أصبح النسخ يستخدم
  `FileClipboard` وصيغة Shell الأصلية، وتبقى أحداث التنزيل الحالية دون تغيير.
- `Nickvision.Parabolic.WinUI/Styles/InterfaceStyles.xaml`: موارد `UI-02` و`UI-03` المشتركة (`Bear*`)؛
  يُدمج في `App.xaml` ويستخدم موارد السمة الدلالية في `ThemeDictionaries` (`Default` / `Light` / `Dark`).
- `Nickvision.Parabolic.WinUI/Assets/BearDL-Logo.png` وأيقونات `org.nickvision.tubeconverter*.ico` و`resources/banner.png`: أصول الهوية البصرية لـBearDL.

## [VERIFICATION HISTORY]

الحالة الحالية والإذن في [docs/CURRENT_TASK.md](docs/CURRENT_TASK.md). نتائج الفحص التالية تاريخية؛ لا تمثل قوائم القبول القديمة بلاغات مفتوحة.

- **Rebranding + WinUI Redesign + `2026.5.156` (2026-11-16):** رُفعت التعديلات وإصلاح انهيار `NavigationViewSelectionIndicatorForeground` (`0xc000027b`) في الكوميت `be151cd7` على `main`، ونجح [البناء 43777610767](https://github.com/2-sa/BearDL/actions/runs/43777610767) ونُشر [BearDL 2026.5.156](https://github.com/2-sa/BearDL/releases/tag/2026.5.156) بالأصول الأحد عشر. محليًا نجح تحليل XML وفحص مراجع الموارد لملفات XAML التسعة (لا يوجد `.NET SDK` محلي). يبقى التحقق الفعلي من تشغيل المثبّت `2026.5.156` على جهاز المستخدم.
- `UI-02` إلى `UI-05` و`COPY-01` (2026-10-23): نُفّذت ورُفعت في `8ccbf579` ونُشرت في
  [2026.5.136](https://github.com/2-sa/BearDL/releases/tag/2026.5.136). نجحت فحوص الحافظة الفعلية
  على Windows x64 وARM64 في [40004052925](https://github.com/2-sa/BearDL/actions/runs/40004052925)،
  ثم نجح [40004247391](https://github.com/2-sa/BearDL/actions/runs/40004247391).
- `L10N-01`: نُفّذ فحص الحزمة `Verify-TranslationCatalogs.ps1` ونجح على Actions في البناء
  `38990949083` (`2026.5.124` من الكوميت `c17c224d`).

## Artifact storage policy — 2026-10-19

- `ARTIFACT-01` is implemented in `.github/workflows/artifact-maintenance.yml` and `.github/scripts/artifact-policy.cjs`; behavioral checks are in `.github/scripts/artifact-policy.test.cjs`.
- Direct artifact uploads retain files for one day. Policy checks also reject future upload steps that omit this limit. Where present, Flatpak's implicit upload is replaced by an explicit one-day upload.
- Every six hours, maintenance deletes expired (>24h) or superseded artifacts from completed runs only. Commit-suffixed names are grouped by platform; current runs are protected and checked again immediately before deletion. Manual dispatch defaults to preview-only. Maintenance never modifies release assets or caches.
- Distribution builds run on explicit manual/release triggers where separated from verification. Existing tests remain automatic; site/container deployment and platform-managed delivery retain their existing purpose. Publishing requires its existing release trigger or an explicit manual publishing choice.
- Operational note: GitHub may take 6–12 hours to recalculate storage after deletions.

## [DELIVERY STATUS]

- [x] **Rebranding (BearDL Mascot & Banner):** أيقونات BearDL (`Assets/BearDL-Logo.png`, `.ico`), `resources/banner*.png`, `extension/*/icons`, `AboutDialog`, `README.md`, `inno/setup.iss`
- [x] **M1 — Design Tokens, RTL Gutter Symmetry & Stability Helpers:** `InterfaceStyles.xaml`, `App.xaml`, `ScrollViewportHelper.cs`, `DialogQueueHelper.cs`, `MainWindowController.cs`
- [x] **M2 — MainWindow Redesign:** TitleBar, compact `176px` `NavViewDownloads`, compact `800×600` `WindowGeometry`, Hero URL Bar, Clipboard Banner & Empty State
- [x] **M3 — DownloadRow Card Upgrade:** Rounded 16:9 Thumbnails, Semantic Status Pills, Tabular Telemetry
- [x] **M4 — Sub-Pages/Dialogs Polish & Startup Crash Fix (`be151cd7` / `2026.5.156`):** `SettingsPage`, `AddDownloadDialog`, `HistoryDialog`, `KeyringDialog`, PO/POT sync, and `NavigationViewSelectionIndicatorForeground` `ThemeDictionaries` fix.
- **Pending:** تشغيل النسخة المثبتة `2026.5.156` والتحقق البصري الفعلي على Windows.
