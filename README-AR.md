# SafeTube TV — مشروع مستقل لـ Samsung Tizen + Rust/Docker

مشروع بداية متكامل قابل للتطوير: تطبيق Samsung Tizen TV بصيغة WGT، وخادم Rust مستقل يعمل داخل Docker، وقاعدة SQLite دائمة.

> هذا مشروع مستقل غير تابع لـ YouTube أو Samsung. لا يحتوي على استخراج روابط YouTube أو تجاوز DRM أو الإعلانات. روابط التشغيل يجب أن تكون لمحتوى تملكه أو لديك ترخيص بعرضه.

## البنية

- `tv-app/`: واجهة التلفزيون، التنقل بالريموت، واستدعاء Samsung AVPlay.
- `server/`: API مبني بـ Rust/Axum، SQLite، نقطة تحقق PIN للرقابة الأبوية، ونقطة إدارة محمية بمفتاح.
- `docker-compose.yml`: تشغيل الخادم مع تخزين دائم.
- `data/`: تُنشأ تلقائياً لحفظ قاعدة البيانات.

## 1) تشغيل الخادم عبر Docker

المتطلبات: Docker Desktop أو Docker Engine مع Docker Compose.

1. انسخ `.env.example` إلى `.env`.
2. غيّر `ADMIN_TOKEN` و`PARENTAL_PIN` إلى قيم قوية وخاصة بك. لا تستخدم القيم الافتراضية.
3. شغّل:

```bash
docker compose up -d --build
docker compose logs -f server
```

4. اختبر الخادم من الكمبيوتر:

```bash
curl http://localhost:5055/health
curl http://localhost:5055/api/videos
```

من Windows PowerShell يمكن استخدام:

```powershell
Invoke-RestMethod http://localhost:5055/health
Invoke-RestMethod http://localhost:5055/api/videos
```

قاعدة البيانات تحفظ في `./data/safetube.db`.

## 2) ربط تطبيق التلفزيون بالخادم

اعرف عنوان IPv4 للكمبيوتر داخل الشبكة المنزلية، ثم افتح `tv-app/js/config.js` وغيّر `API_BASE` إلى العنوان، مثال:

```js
window.SAFETUBE_CONFIG = {
  API_BASE: "http://192.168.1.25:5055"
};
```

يجب أن يكون التلفزيون والكمبيوتر على الشبكة نفسها، وأن تسمح جدار الحماية باتصالات TCP الواردة إلى المنفذ 5055. استخدم عنوان الكمبيوتر الحقيقي؛ لا تستخدم `localhost` داخل التلفزيون.

## 3) إضافة فيديو مرخّص إلى المكتبة

نقطة الإدارة تتطلب `Authorization: Bearer <ADMIN_TOKEN>`.

```bash
curl -X POST http://localhost:5055/api/admin/videos \
  -H "Authorization: Bearer CHANGE_THIS_ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "title":"My licensed video",
    "description":"A video I own or am licensed to distribute",
    "playback_url":"https://media.example.com/sample.m3u8",
    "thumbnail_url":"",
    "duration_label":"12:30"
  }'
```

يمكنك أيضاً استخدام PowerShell:

```powershell
$headers = @{ Authorization = "Bearer CHANGE_THIS_ADMIN_TOKEN" }
$body = @{
  title = "My licensed video"
  description = "Licensed sample"
  playback_url = "https://media.example.com/sample.m3u8"
  thumbnail_url = ""
  duration_label = "12:30"
} | ConvertTo-Json

Invoke-RestMethod -Method Post -Uri http://localhost:5055/api/admin/videos `
  -Headers $headers -ContentType "application/json" -Body $body
```

لا تستخدم رابط صفحة مشاهدة YouTube أو رابط بث مستخرجاً منها كـ `playback_url`. AVPlay مخصص لمصادر بث متوافقة ومصرّح بها. تحقق من دعم صيغة البث والترميز في طراز التلفزيون.

## 4) PIN الأبوي

`POST /api/parental/verify` يقارن PIN على الخادم باستخدام Argon2id. لا يُرسل PIN إلى تطبيق التلفزيون للتخزين ولا توجد قيمة افتراضية ثابتة داخل JavaScript.

```bash
curl -X POST http://localhost:5055/api/parental/verify \
  -H "Content-Type: application/json" \
  -d '{"pin":"YOUR_PRESCHOOL_PIN"}'
```

الاستجابة تكون `{ "unlocked": true }` أو `{ "unlocked": false }`. هذا نموذج تأسيسي: أضف تحديد معدل المحاولات، سجل تدقيق، جلسة قصيرة العمر، وسياسة قفل مؤقت قبل استخدامه كمنتج عائلي فعلي.

## 5) بناء WGT على Samsung Tizen

هذه الحزمة لا تتضمن ملف WGT موقّعاً لأن التوقيع يتطلب شهادة Tizen/Samsung خاصة بالمطوّر وجهاز الاختبار.

1. ثبّت Tizen Studio وSamsung TV Extension.
2. افتح Certificate Manager وأنشئ شهادة Samsung TV مناسبة.
3. استورد `tv-app` كمشروع Tizen TV Web Application أو أنشئ مشروع TV Web ثم انسخ الملفات.
4. راجع `tv-app/config.xml` ومعرّف التطبيق والحزمة ومتطلبات الامتيازات.
5. ابنِ المشروع من Tizen Studio لإنتاج `.wgt`.
6. فعّل Developer Mode على التلفزيون، وأضف عنوان IP الكمبيوتر في Device Manager، ثم ثبّت WGT.

طرازك GU65TU8079UXZG من جيل TU 2020. لكن لا نستنتج إصدار Tizen الفعلي من رقم Firmware وحده؛ افحص إصدار النظام في About This TV، واختبر AVPlay فعلياً على الجهاز.

## ملاحظات الشبكة والأمان

- المنفذ الافتراضي 5055. لا تعرضه للإنترنت مباشرة.
- إعداد CORS الافتراضي `*` مناسب للاختبار داخل LAN فقط؛ قيّده إلى عنوان تطبيقك/نطاقك عند الإنتاج، واستخدم HTTPS حيثما أمكن.
- لا تضع `ADMIN_TOKEN` في تطبيق التلفزيون. استخدمه من جهاز الإدارة فقط.
- لا تضع PIN أو أسراراً في ملفات JavaScript.
- لا تفتح المنفذ على الراوتر ولا تستخدم port forwarding.
- أضف مصادقة مستخدمين، rate limiting، نسخاً احتياطية، وتشفيراً مناسباً قبل الاستخدام التجاري.

## YouTube والحقوق

التطبيق لا ينسخ واجهة YouTube أو علامته التجارية ولا يستخرج روابط البث. إذا أضفت محتوى YouTube، استخدم واجهات/مشغلات معتمدة وتزم بسياسات YouTube API وسياسات العلامة التجارية والإسناد والتشغيل. لا تستخدم AVPlay لتشغيل روابط YouTube مستخرجة أو لتجاوز الإعلانات أو DRM.

مراجع:
- https://developers.google.com/youtube/terms/developer-policies
- https://developer.samsung.com/smarttv/develop/api-references/samsung-product-api-references/avplay-api.html
- https://developer.samsung.com/smarttv/develop/getting-started/using-sdk/tv-extension.html

## حالة هذا الإصدار

تم تجهيز المصدر والربط الأولي فقط. لم يتم بناء أو توقيع WGT ولم يتم اختبار التطبيق على التلفزيون الفعلي. يلزم الاختبار على GU65TU8079UXZG قبل اعتباره جاهزاً للإنتاج.
