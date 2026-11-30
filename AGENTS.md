# VideoForge — قواعد العمل الإلزامية

هذا الملف يلخّص القيود التي بُني عليها المشروع. أي وكيل (أو إنسان) يعمل في هذا المستودع يجب أن يلتزم بها قبل أي تعديل.

---

## أ) بيئة البناء: GNU / MinGW فقط

- جهازي ليس عليه Visual Studio ولا MSVC ولا Build Tools، ولن أثبّتها.
- البناء حصرياً بـ toolchain: stable-x86_64-pc-windows-gnu مع MinGW-w64 (gcc).
- ممنوع أي اعتماد (مباشر أو غير مباشر) يتطلب MSVC أو cl.exe أو link.exe أو Windows SDK أو WiX أو vcpkg أو CMake بمولّد Visual Studio.
- قبل إضافة أي crate تأكد أنه يُبنى على هذا الـ target، وفضّل Pure Rust. أي crate يترجم كود C يجب أن يُترجم بـ gcc
  (مثل rusqlite بخاصية "bundled"). ممنوع crates تحتاج nasm أو cmake أو تحمّل binaries جاهزة لـ MSVC فقط.
- HTTP: reqwest مع rustls (ring) بدل native-tls. ممنوع aws-lc-rs لأنه يحتاج cmake/nasm.
- تشغيل نموذج الصوت العربي: لا تستخدم crate `ort` (binaries جاهزة لـ MSVC غالباً). استخدم `tract` أو `candle` (Pure Rust) لو النموذج ONNX،
  وإلا شغّله كـ sidecar صغير واشرح السبب. افحص model card الأول.
- whisper-rs اختياري فقط ومعطّل افتراضياً (يحتاج cmake)؛ البديل الأساسي: التوقيتات من المزوّد، وإلا تقدير تناسبي + LCS.
- معالجة الصور (استخراج الألوان من الصور المصغرة): crate `image` (Pure Rust) مع k-means بسيط مكتوب يدوياً، بدون مكتبات C++.
- حزمة الـ installer بـ NSIS فقط (bundle.targets = ["nsis"])، بدون MSI/WiX.
- إن احتاجت الواجهة Node.js فنسخة LTS فقط.

### ملاحظات تطبيقية على القيود أعلاه

- `reqwest` مضبوط هكذا: `default-features = false` مع `features = ["rustls-tls", ...]`، لأن خاصية `rustls-tls` في reqwest 0.12
  تُفعّل `__rustls-ring` (ring) وليس aws-lc-rs. لا تُفعّل `native-tls` ولا `rustls-tls-native-roots` بدون مراجعة.
- `rusqlite` مع `features = ["bundled"]` فقط (يُترجم بـ gcc عبر crate `cc`).
- الواجهة HTML/CSS/JS ساكنة بلا أي bundler، ولا Node.js مطلوب للبناء.
- `package.json` موجود فقط لزامن رقم الإصدار وقت الإصدار؛ لا يحتوي أي dependency ولا script ولا يُستخدم في البناء.

---

## ب) حماية مساحة القرص (بناء Rust/Tauri يأكل أكثر من 10 جيجا)

- ممنوع تشغيل cargo build / cargo run / cargo tauri build / cargo tauri dev / npm run tauri محلياً.
- ممنوع تثبيت أي أداة أو toolchain أو حزمة عالمية.
- ممنوع تحميل dependencies من الإنترنت بدون إذني (cargo fetch / cargo update / npm install).
  الاستثناء الوحيد: تجهيز فولدر vendor لأول مرة، وفي هذه الحالة توقف واسألني أولاً واذكر حجمه المتوقع.
  بعد ذلك استخدم --offline أو --frozen دائماً.
- ممنوع وضع فولدر target داخل المشروع.
- ممنوع تعديل Cargo.lock أو rust-toolchain.toml أو vendor إلا بطلب صريح مني.
- المسموح للتحقق من الكود: cargo check --offline فقط، مع CARGO_TARGET_DIR في مكان مؤقت خارج المشروع
  ($env:TEMP\acc-target)، ثم احذف الفولدر بعد الانتهاء.
- لو التعديل واجهة فقط (فولدر ui) فلا تشغّل أي أمر Rust.
- البناء الفعلي والاختبارات الكاملة (cargo test) والإصدار كلها على GitHub Actions (فولدر .github). لا تبنِ exe محلياً.
- أنشئ ملف AGENTS.md في جذر المشروع وضع فيه هذه القواعد (أ + ب + ج + د) بالنص.
- لو احتجت شيئاً يخالف هذه القواعد: توقف، اشرح السبب والمساحة المتوقعة، واسألني.

### ملاحظات تطبيقية

- `Cargo.lock` صار مُثبَّتاً في المستودع بعد أول run ناجح لـ CI (يولّده الـ CI نفسه، ولا يُعدّل يدوياً).
  نزّل تحديثه من Actions عند تغيير الاعتماديات بدل تشغيل cargo محلياً، ولا تحدّثه إلا بطلب صريح.
- لا يوجد فولدر `vendor/` ولا `target/` داخل المشروع، ولا يجوز إنشاؤهما محلياً بدون إذن.
- ملف `.gitignore` يستثني `target/` و `dist/` و `bin/` و `artifacts/`.

---

## ج) أسلوب العمل

- قبل أي تعديل: اذكر خطتك في كام سطر، وحدد هل التعديل يمس Rust أم الواجهة فقط.
- لا تعمل refactor أو تغييرات خارج المطلوب.
- لا تستخدم unwrap() في كود الإنتاج. clippy بدون تحذيرات، وrustfmt.
- اسألني فقط عند قرار جوهري لا يمكن اتخاذه بدونه.
- لا مفاتيح في الكود أو الـ logs.
- سكربت build-release.py (قسم الإصدار أدناه) مسموح، وهو أداة إصدار للمطوّر فقط ولا يخالف منع البناء المحلي. اذكر ذلك في AGENTS.md.

---

## د) أمان الكود المولَّد بالذكاء الاصطناعي

- أي HTML/JS يولّده الـ LLM يُعتبر كوداً غير موثوق. يعمل فقط داخل iframe بخاصية sandbox (بدون allow-same-origin)
  في نافذة/webview لا تملك أي صلاحيات Tauri (لا IPC، لا capabilities)، مع CSP صارم:
  default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; media-src data: blob:.
- الفريمات تخرج من الـ iframe بـ postMessage إلى صفحة الغلاف (الموثوقة) ثم إلى Rust. الكود المولَّد لا يلمس الملفات ولا الشبكة ولا المفاتيح.
- فحص ثابت قبل التشغيل: رفض أي كود فيه eval / new Function / fetch / XMLHttpRequest / WebSocket / import() / importScripts / localStorage /
  document.cookie / window.parent / top / __TAURI__ / speechSynthesis / Date.now / performance.now / Math.random داخل دوال الرسم.

الملف المرجعي للفحص الثابت: `crates/render/src/guard.rs` (الثوابت `FORBIDDEN` و `SANDBOX_CSP` و `SANDBOX_ALLOW`).

---

## هـ) التحقق عبر GitHub Actions (بدل البناء المحلي)

بعد أي تعديل يمس Rust، التحقق يكون على Actions via `gh` (لا بناء محلي):

```bash
# 1) توكن gh من مخزن git credentials (لا يُطبع)
TOKEN=$(printf "protocol=https\nhost=github.com\n\n" | git credential fill | sed -n 's/^password=//p'); export GH_TOKEN="$TOKEN"

# 2) تشغيل CI
gh workflow run ci.yml --repo elwa2/VideoForge --ref main

# 3) معرفة حالة آخر التشغيلات
gh run list --repo elwa2/VideoForge --workflow ci.yml --limit 3 --json databaseId,status,conclusion,headSha

# 4) متابعة التشغيل حتى النهاية (يفشل لو فشل الـ run)
gh run watch <run-id> --repo elwa2/VideoForge --interval 20 --exit-status

# 5) تنزيل الـ artifact
gh run download <run-id> --repo elwa2/VideoForge -n videoforge-windows-gnu -D "$TEMP/vf-exe-dl"

# 6) تجهيز نسخة محلية من الـ exe للتشغيل اليدوي
mkdir -p artifacts && cp "$TEMP/vf-exe-dl/"*.exe "$TEMP/vf-exe-dl/WebView2Loader.dll" artifacts/
```

> المستودع: `elwa2/VideoForge`. لا تطبع `GH_TOKEN` في أي log.

> ملاحظة: `latest.json` يُقرأ بدون توكن، لذا يجب أن يكون المستودع عاماً (public).

---

## و) سكربت الإصدار `build-release.py`

- أداة إصدار للمطوّر فقط، تعمل بـ Python 3 القياسي (بدون pip). ليست جزءاً من التطبيق.
- **لا تخالف منع البناء المحلي**: السكربت لا يشغّل cargo/npm ولا يبني محلياً؛ هو يزوّد رقم الإصدار،
  ويرفع commit/tag، ويترك البناء لـ GitHub Actions، ثم ينزّل الناتج.
- الملف الوحيد الذي يعدّله داخل المشروع هو `src-tauri/tauri.conf.json` (حقل `version` فقط).

---

## ز) خريطة المستودع

```text
Cargo.toml                 workspace + workspace.dependencies (نسخة واحدة لكل crate)
rust-toolchain.toml        تثبيت stable-x86_64-pc-windows-gnu (لا يُعدّل بدون طلب)
crates/core                pipeline / state machine / الطابور (لا يعرف Tauri)
crates/llm                 مزوّدو OpenAI / Anthropic / Gemini + streaming
crates/tts                 Edge TTS، oddadmix، tiny-voca، التوقيتات والتطبيع
crates/tiny-voca           منفذ Rust خالص لـ tiny-voca (إنجليزي، F2/M2، بدون شبكة)
crates/render              ffmpeg + frames + validator الكود المولَّد
crates/youtube             OAuth/PKCE، الرفع، الحصة، طابور النشر
crates/channel             تحليل القناة، الـ brief، الهوية، تعقيم SVG
crates/content             الأفكار والنص والـ storyboard (توليد وتحقق)
crates/store               SQLite (rusqlite bundled) + keychain
crates/server              axum: REST + SSE + تقديم ui/ على 127.0.0.1
src-tauri                  غلاف Tauri رفيع (أوامر التحديث فقط، لا منطق)
build-release.py           أداة الإصدار للمطوّر: تحدّث الإصدار وتدفع tag ثم تتابع Actions
ui                         HTML/CSS/JS ساكنة (api.js هي الطبقة الوحيدة للمحرك)
.github/workflows          ci.yml / release.yml
```
