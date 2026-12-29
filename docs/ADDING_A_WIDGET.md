# إضافة Widget جديد للمشروع

> القاعدة الأساسية: أي ميزة جديدة تتنفّذ كـ **Widget** داخل نفس نظام الـ widgets الحالي،
> وتأخذ نفس الإعدادات الأساسية للبرنامج (تفعيل/إيقاف، وضع التوسيع، ترتيب العرض،
> التخزين في `wacisland.json`) — من غير أي نظام إعدادات موازٍ.
>
> مرجع عملي كامل: Widget التخزين **Disk** (`src/disk.rs`) — آخر Widget اتضاف بنفس النمط.
> انسخ نمطه في كل خطوة.

## البناء على GitHub Actions

كل Push على `main` أو على فروع `arena/**` (وأي Pull Request) بيشغّل
`.github/workflows/build.yml` على `windows-latest`:

- تثبيت Rust stable بهدف `x86_64-pc-windows-msvc`
- `cargo build --release --locked`
- رفع `Wacisland.exe` كـ Artifact للتحميل من صفحة الـ Actions
- عند عمل Tag بصيغة `v*` بيتنشر Release تلقائياً بالـ exe

التحقق المحلي (Windows + Rust MSVC):

```powershell
cargo build --release --locked
# الناتج: target\release\Wacisland.exe
```

> ملحوظة: اختبارات المشروع (`cargo test`) فيها اختبارات بتحتاج GPU فعلي وكارت شاشة،
> عشان كده الـ CI الحالي بيعمل Build + فحص للـ Artifact بس، مش Test كامل.

## تشريح أي Widget موجود

كل Widget بيتكوّن من 4 حتت:

| الحتة | مكانها | مثال (Disk) |
|---|---|---|
| خدمة البيانات + Snapshot + أنماط العرض | ملف `src/<name>.rs` مستقل | `src/disk.rs` |
| التسجيل في النظام (نوع، قياس عرض، رسم، Polling) | `src/widgets.rs` | `WidgetKind::Disk` |
| الإعدادات الأساسية | `src/config.rs` | `disk_widget_enabled` … |
| صفحة الإعدادات في الواجهة | `src/settings/mod.rs` (+ `search.rs`) | `WidgetDisk` tab |

## خطوات إضافة Widget جديد (من غير ما تنسى حاجة)

### 1) ملف الخدمة `src/<name>.rs`
- Enum للنمط المختصر `XWidgetStyle` (مع `ALL` + `label_zh()` + `#[default]`)
- Enum للنمط الموسّع `XExpandedStyle` (بنفس الشكل)
- `XSnapshot` (بيانات غير متغيرة + `revision` بيتزاد عند كل تغيير)
- `XService` بعدّاد `poll()` بيرجع `bool` (اتغيرت البيانات؟) مع Throttling داخلي
- سجّل الموديول في `src/main.rs`: `mod <name>;`

### 2) التسجيل في `src/widgets.rs`
- [ ] زوّد القيمة في `WidgetKind` وارفع `COUNT` بمقدار 1
- [ ] ضيفها في `ALL` وفي `DEFAULT_SIDEBAR_ORDER` (ترتيب أول ظهور في إعدادات الشريط الجانبي)
- [ ] `index()` في `WidgetKind` (رقم جديد في الآخر)
- [ ] `label_zh()` (الاسم اللي بيظهر في الواجهة)
- [ ] حقل في `WidgetSnapshot` + قيمته في `impl Default`
- [ ] حقل الخدمة في `WidgetMonitor` + تهيئته في `new()`
- [ ] بلوك Polling في `WidgetMonitor::poll()` بعد بلوك الـ AiQuota — وضمّن النتيجة (`x_changed`) في كل الـ `return` اللي موجودة في الدالة
- [ ] ذراع في `compute_widget_hit_rects` (مصفوفة الخرج `out` لازم يبقى عددها `COUNT`)
- [ ] ذراع في `is_widget_visible()`
- [ ] ذراع في `measure_widget_width()` (العرض الافتراضي التقريبي للنمط المختصر)
- [ ] بلوك في `WidgetRenderer::measure_compact_widths()` (القياس الدقيق بالخط، مع Cache key زي باقي الـ widgets)
- [ ] ذراع في `prepare_cache()` بيرسم النسخة المختصرة: `draw_x_widget()`
- [ ] ذراع في `draw_expanded_card()`: `draw_expanded_x()` مستفيداً من الهيلبرز الجاهزة:
      `draw_card_header` + `draw_luminous_bento_card` + `draw_luminous_hbar` + `draw_luminous_sparkline` + `draw_direct_text` (نفس ألوان/خطوط البرنامج عبر `primary_text_color` / `cfg.is_dark_effective()`)
- [ ] بلوك في `compute_widget_cache_key()` (النمط + `revision` على الأقل) — من غيره الرسم مش هيتحدّث
- [ ] لو ليه أيقونة: ضيف `IconKind` في `src/gfx/svg.rs` + ملف SVG في `assets/interface/`
      (نفس هيدر الـ root بالضبط، وإلا `build.rs` بيوقف البناء)

### 3) الإعدادات الأساسية في `src/config.rs`
أربع حقول بنفس أسماء باقي الـ widgets (بتتحفظ تلقائياً في `wacisland.json`):

```rust
pub x_widget_enabled: bool,
#[serde(deserialize_with = "deserialize_widget_expand_mode")]
pub x_expand_mode: WidgetExpandMode,
pub x_style: XWidgetStyle,
pub x_expanded_style: XExpandedStyle,
```

- [ ] القيم الافتراضية في `impl Default for AppConfig`
- [ ] ذراع في `widget_expand_mode_for()`
- [ ] ذراع في `is_widget_enabled()` و `set_widget_enabled()`
- [ ] (اختياري) لو عندك إعدادات خاصة، زوّدها هنا + `sanitize()` + أي تحقق حدود

### 4) واجهة الإعدادات في `src/settings/`
- [ ] `SettingsTab::WidgetX = <رقم جديد>` في `mod.rs`
- [ ] `DropdownKind::XExpandMode / XStyle / XExpandedStyle` + اختياراتهم في `options()` ومواضعهم في `selected_index()` و `apply_index()`
   (ملحوظة: ترتيب الـ options النصي لازم يطابق ترتيب `ALL` في أنماط الخدمة)
- [ ] `ResetField::XWidgetEnabled / XStyle / XExpandedStyle` + `is_modified()` + `reset()`
- [ ] `ControlId::ToggleXWidget` + Handler في `apply_lbutton_down`
- [ ] ربط الـ Nav بالـ Widget في دالة جلب الـ kind من الـ Nav
- [ ] ذراع في صفحة نتائج البحث الـ rank + ذراع `kind` الداخلية + اسم الصفحة في `page`
- [ ] ذراع `(tab, icon)` في رسم الشريط الجانبي
- [ ] ذراع التوجيه لـ `render_x_widget_tab()` (انسخ نمط `render_file_relay_widget_tab`:
      كارت التفعيل + Expand dropdown + كروت الأنماط + `render_widget_order_card`)
- [ ] إدخالات بحث في `src/settings/search.rs` + ذراع `visible()` عشان تظهر بس لما الـ Widget مفعّل

### 5) نقاط ربط تانية
- [ ] `src/island/mod.rs`: ذراع الـ Widget في Match التأكد من التفعيل عند التوسيع
      (الحجم الموسّع الافتراضي `expanded_width × 142` شغال تلقائياً لأي Widget جديد)
- [ ] `src/i18n.rs`: ترجمات EN لكل النصوص الجديدة — **القاموس `DICT` مرتب أبجدياً**
      وبيتبحث بـ Binary Search، فحط كل إدخال في مكانه الصحيح حسب أول حرف
- [ ] حدّث الاختبارات اللي بتفرض ترتيب/عدد الـ widgets:
      `config.rs` (`sidebar_order_persists_independently_of_enabled_widgets`)،
      `settings/sidebar.rs` (اختبارات السحب والترتيب)،
      و`widgets.rs` لو اختبار بيعدّ الـ widgets صراحة

### 6) البناء والتحقق
```powershell
cargo build --release --locked
```
أو ادفع والـ GitHub Actions هيبني ويرفع الـ exe كـ Artifact.
أخطاء الـ Exhaustiveness في الـ `match` هترشّدك لأي نقطة نسيتها (المترجم مش هيعدّيها).

## لماذا "نفس الإعدادات الأساسية"؟

لأن كل Widget مربوط بنفس الآليات المركزية:
`widget_order` (ترتيب الظهور)، `sidebar_order` (ترتيب الصفحات)،
`widget_expand_mode_for()` (قابل للتوسيع/صفحات بس/معطّل)،
`hide_widgets_during_media` + `media_kept_widgets` (الإخفاء أثناء التشغيل)،
و`AppConfig::save()` الموحّد. أي Widget جديد بياخد كل ده مجاناً
بمجرد ما يلتزم بالخطوات اللي فوق — وده بيخلي أي إضافة قادمة متسقة مع التجربة الحالية.

---

## Plugin registry (`src/plugins/`) — Disk migrated first

Disk now lives behind `src/plugins/disk.rs` and is registered in
`src/plugins/mod.rs`. The host no longer names it for drawing: `widgets.rs`
walks `crate::plugins::all()` and asks each plugin for

| trait method | replaces |
|---|---|
| `kind()` | the `WidgetKind` variant |
| `meta()` | key + label used by the UI |
| `enabled(cfg)` | the per-widget `*_widget_enabled` check |
| `mix_hash(h, cfg, snap)` | the widget's block in `compute_widget_cache_key` |
| `compact_width(r, cfg, snap)` | the widget's block in `measure_compact_widths` (cache handled by the host) |
| `draw_compact(...)` | the arm in `prepare_cache` |
| `draw_expanded(...)` | the arm in `draw_expanded_card` |

To migrate another widget:

1. Create `src/plugins/<name>.rs` with a unit struct implementing
   `WidgetPlugin`; move its `draw_<name>_widget` / `draw_expanded_<name>`
   bodies there as free functions taking `r: &WidgetRenderer`.
2. Add the struct to `REGISTRY` in `src/plugins/mod.rs`.
3. In `src/widgets.rs`, replace the widget's arms in `prepare_cache` and
   `draw_expanded_card` with `crate::plugins::by_kind(WidgetKind::X)` calls,
   and drop its blocks from `measure_compact_widths` and
   `compute_widget_cache_key` (the registry loop covers them).
4. Make whatever renderer helpers the plugin calls `pub(crate)`.

Still per-widget the old way (next slices): the `WidgetKind` enum, the
`AppConfig` fields, the settings tab, and the i18n strings.
