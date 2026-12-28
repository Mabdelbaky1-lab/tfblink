<div dir="rtl">

# <img src="sign/sign.svg" width="34" align="top" alt=""> رمشة (<span dir="ltr">tfblink</span>)

**أيّ أسطر Terraform في مشروعك ستتعطّل حين تحدّث مزوّد AWS؟** اعرفها قبل التحديث، ومعها ما تكتبه بدلًا منها. تعمل مع OpenTofu أيضًا. [Read in English](README.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="github/result-ar-dark.png">
  <img src="github/result-ar-light.png" alt="مشروع وهمي في طريقه من الإصدار 5.100.0 إلى 6.75.0. كل خط يمثّل ملفًا. أربعة مواضع ستتعطّل: vpc أصبح domain في network/nat.tf، و log_group_name لم يعد موجودًا في network/logs.tf، وموضعان في tiles/server.tf.">
</picture>

كل خط يمثّل ملفًا في طريقه إلى الإصدار الجديد، والخط المتدلّي يعني أن في الملف ما سيتعطّل. اكتب داخل مشروعك:

<div dir="ltr">

```
tfblink upgrade 6
```

</div>

أو [افتح الصفحة](https://mabdelbaky1-lab.github.io/tfblink/?lang=ar) واسحب إليها مجلدك، أو الصق جزءًا من الكود أو رسالة خطأ. كل ذلك يُقرأ داخل متصفحك، ولا يُرفع منه شيء. وللمشاريع العامة يمكنك إرسال رابط يفتح على النتيجة مباشرة: <code dir="ltr">mabdelbaky1-lab.github.io/tfblink/?project=github.com/OWNER/PROJECT</code>. ويصلح أيضًا رابط مجلد أو رابط طلب دمج.

**ما لا تستطيع معرفته:** هي تقارن الأسماء لا المعاني. القيم الافتراضية الجديدة وشروط القيم لا توجد في أي قائمة، وما تذكره الأدلة الرسمية عنها تجده تحت «راجعه بنفسك». وهي تغطي مزوّد AWS وحده. ولا تغني عن <code dir="ltr">terraform validate</code> أو <code dir="ltr">tofu validate</code>، لكنها تجيبك قبل أن تنزّل أي شيء، وتخبرك دائمًا بما لم تفحصه.

**هل توافق الفحص الرسمي؟** في 28 ديسمبر 2026 حدّدت الأداة 134 موضعًا في 84 مشروعًا عامًا قديمًا *قبل* تحديثها إلى 6.75.0. و*بعد* التحديث رفض <code dir="ltr">tofu validate</code> المواضع الـ134 نفسها، ولم يرفض شيئًا جديدًا غيرها في كود المشاريع نفسها. [كيف أُجريت المقارنة، وما الذي لا تُثبته](#مقارنة-بالفحص-الرسمي).

## في 20 ثانية

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="github/terminal.png">
  <img src="film/film-ar.gif" alt="يُسحب مجلد إلى الصفحة، فيمتد ثمانية عشر خطًا ويتدلّى ثلاثة منها. وتحتها ما تكتبه بدلًا منها. ثم يُطبَّق ملف التعديلات، ويبقى في الطرفية موضع واحد يحتاج إلى قرار منك.">
</picture>

## افحص كل طلب دمج

يفتح Renovate أو Dependabot طلب دمج عند صدور إصدار جديد. بهذا الملف ترى داخل الطلب ما سيتعطّل:

<div dir="ltr">

```yaml
# .github/workflows/tfblink.yml
name: tfblink
on: pull_request
permissions:
  contents: read
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: Mabdelbaky1-lab/tfblink@v0
        with:
          to: "6"
```

</div>

- تظهر العلامات بجانب الأسطر (يعرض GitHub عشرة أخطاء وعشرة تحذيرات لكل خطوة)، والتقرير كاملًا في ملخص التشغيل. ولا يفشل التشغيل إلا إذا وُجد ما سيتعطّل.
- إذا حذفت السطر <code dir="ltr">to</code> فلن يُفحص إلا الإصدار المستخدم الآن.
- يُؤخذ إصدارك الحالي من الفرع الذي سيُدمج فيه الطلب، لأن الطلب نفسه غيّر رقم الإصدار.
- تكفيها صلاحية القراءة. وإذا أضفت <code dir="ltr">comment: true</code> وصلاحية <code dir="ltr">pull-requests: write</code> فستكتب الأداة التقرير أيضًا في تعليق واحد داخل الطلب، وتحدّثه مع كل تعديل.
- بقية الخيارات في [action.yml](action.yml).

## نزّل البرنامج

ملف واحد والقوائم كلها بداخله، ولا يتصل بالإنترنت أبدًا.

| | |
|---|---|
| **Linux** | [x64](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-x86_64-unknown-linux-musl.tar.gz) أو [Arm](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-aarch64-unknown-linux-musl.tar.gz) |
| **macOS** | [معالج Apple](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-aarch64-apple-darwin.tar.gz) أو [معالج Intel](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-x86_64-apple-darwin.tar.gz) |
| **Windows** | [x64](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-x86_64-pc-windows-msvc.zip) أو [Arm](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-aarch64-pc-windows-msvc.zip) |
| **إن كان لديك Rust** | <code dir="ltr">cargo install --git https://github.com/Mabdelbaky1-lab/tfblink tfblink</code> |
| **بلا إنترنت** | [الصفحة كلها في ملف واحد](https://github.com/Mabdelbaky1-lab/tfblink/releases/latest/download/tfblink-offline.html) يُفتح بنقرة مزدوجة |

البرامج غير موقّعة من Apple أو Microsoft، لذلك سيظهر لك تحذير عند فتحها. وللتأكد من مصدر الملف: <code dir="ltr">gh attestation verify FILE --repo Mabdelbaky1-lab/tfblink</code>

## ما الذي يمكنك أن تسأل عنه

| | |
|---|---|
| <code dir="ltr">tfblink upgrade 6</code> | ما سيتعطّل، وما صار قديمًا، وما عليك مراجعته. بين أي إصدارين، حتى المتقاربين: <code dir="ltr">upgrade 6.75.0 --from 6.20.0</code> |
| <code dir="ltr">tfblink patch 6</code> | يكتب التعديلات التي تعمل مع إصدارك الحالي أيضًا. ومع <code dir="ltr">--with-update</code> يضيف ما يحتاج إلى الإصدار الجديد، ويعدّل قاعدة الإصدار. يعرضها فقط، ولا يغيّر ملفاتك إلا مع <code dir="ltr">--write</code> |
| <code dir="ltr">tfblink check</code> | الأسماء الخاطئة في إصدارك الحالي، مع اقتراح الاسم الصحيح |
| <code dir="ltr">tfblink range</code> | إلى أي إصدار يمكنك الوصول دون تعديل |
| <code dir="ltr">tfblink history aws_instance</code> | كل ما تغيّر في مورد واحد |

![الأمر tfblink upgrade 6 على المشروع نفسه في الطرفية: المواضع التي ستتعطّل، وفي آخر الأسطر الجواب والأمر الذي يصلحها](github/terminal.png)

- **رمز الخروج:** <code dir="ltr">0</code> لا شيء سيتعطّل، و<code dir="ltr">1</code> يوجد ما سيتعطّل، و<code dir="ltr">2</code> تعذّر الفحص، و<code dir="ltr">3</code> مع <code dir="ltr">--strict</code> فقط: لم يمكن فحص كل شيء.
- **للبرامج الأخرى:** <code dir="ltr">--format</code> مع <code dir="ltr">json</code> أو <code dir="ltr">github</code> أو <code dir="ltr">markdown</code> أو <code dir="ltr">sarif</code>.
- **مع وكيل الذكاء الاصطناعي:** يخبره <code dir="ltr">tfblink check --strict --format json</code> بالأسماء التي اخترعها.

سطر الأوامر بالإنجليزية، والصفحة بالعربية والإنجليزية.

## مقارنة بالفحص الرسمي

في 28 ديسمبر 2026 على أجهزة GitHub، مع OpenTofu 1.13.13 والإصدار 6.75.0 من المزوّد وقوائم 193 إصدارًا:

| | |
|---|---|
| **قبل التحديث وبعده** | 84 مشروعًا عامًا لا تسمح قاعدتها إلا بالإصدار 5. قرأتها الأداة كما هي وحدّدت 134 موضعًا. ثم غُيّرت القاعدة إلى 6.75.0 وسُئل <code dir="ltr">tofu validate</code>: المواضع الـ134 نفسها. ظهر 95 منها في جوابه الأول، و13 بعد إزالة أخطائه الأولى، و26 بعد إزالة أخطاء كانت موجودة قبل التحديث |
| **كود سليم** | 21 موضعًا في وحدات عامة معروفة، و67 قطعة صغيرة من كود غريب الشكل لكنه سليم: لم تقل الأداة «سيتعطّل» عن شيء يقبله الفحص الرسمي |
| **300 خطأ مزروع** | لم يفُت الأداة أي منها. رأى الاثنان 289، ورأى الفحص الرسمي 7 أخرى حين سُئل بطريقة ثانية فقط، و3 تضعها الأداة تحت «راجعه بنفسك» فقط، وواحد تعذّرت مقارنته. وفي مجموعة أكبر من 3,504 خطأ لم تُعرض على الفحص الرسمي، نبّهت الأداة إلى 98.2 % منها |
| **الوقت في المشروع الأوسط** | الأداة: 0.01 ثانية. <code dir="ltr">tofu validate</code>: 2.4 ثانية، وقبله <code dir="ltr">tofu init</code> مع تنزيل 174 ميغابايت: 5.2 ثانية (قيست في ثلاثة مشاريع) |

ما الذي لا تُثبته هذه المقارنة:

- اختيرت المشاريع ببحث نصي عن أسماء يذكر الدليل الرسمي أنها حُذفت، فلا تقول النتيجة الكثير عن الأسماء النادرة. ومعظم المشاريع صغيرة.
- تعذّرت مقارنة 12 مشروعًا آخر لأن OpenTofu لم يستطع تجهيزها، وفي معظمها كود لا يقبله أي إصدار.
- في مشروع واحد وقعت ستة مواضع أخرى داخل وحدات من مشاريع أخرى لا توجد إلا بعد <code dir="ltr">init</code>، ومن دونها تقول الأداة «لم يُفحص».
- ما كان خطأً قبل التحديث لا يُحسب هنا. ولا شيء هنا عن القيم أو القيم الافتراضية الجديدة أو ما يقوله <code dir="ltr">plan</code>.

السكربتات وقائمة المشاريع في [proof/validate](proof/validate)، فيستطيع أي شخص إعادة المقارنة.

## معنى المجموعات

| | |
|---|---|
| **سيتعطّل** | سيتوقف الإصدار الجديد هنا برسالة خطأ |
| **قاعدة الإصدار** | القاعدة في الكود لا تسمح بالإصدار الجديد |
| **قديم** | ما زال يعمل، لكن المزوّد يعدّه مهجورًا (deprecated) |
| **راجعه بنفسك** | تغيّر المعنى لا الاسم، ولا يمكن لأي قائمة أن تحسم هذا |
| **لم يُفحص** | ما بقي خارج الفحص وسبب ذلك: وحدات من مكان آخر، أو مزوّدات أخرى، أو أسماء لا يمكن معرفتها من الكود وحده |

أسوأ خطأ يمكن أن تقع فيه هذه الأداة هو أن تقول «سيتعطّل» عن شيء سليم. إن رأيت ذلك [فأخبرنا من فضلك](https://github.com/Mabdelbaky1-lab/tfblink/issues/new/choose).

## البناء

تحتاج إلى Rust و Node فقط، دون أي حزم خارجية.

<div dir="ltr">

```
rustup target add wasm32-unknown-unknown
./build.sh
./check.sh
```

</div>

السطر الأول تحتاجه مرة واحدة من أجل الصفحة، والأخير يحتاج أيضًا إلى Python و Chrome. وتجد النتيجة في المجلد <code dir="ltr">dist</code>. وشرح المحرّك بالإنجليزية في [core/ENGINE.md](core/ENGINE.md).

## مصدر القوائم

من [terraform-aws-schema](https://github.com/lonegunmanb/terraform-aws-schema) (رخصة MIT)، وهي مستخرجة من [مزوّد AWS](https://github.com/hashicorp/terraform-provider-aws) (رخصة MPL-2.0). أما التنبيهات فمن أدلة الترقية الخاصة بالمزوّد.

رخصة MIT. ليست من إنتاج HashiCorp أو OpenTofu أو Amazon، ولا معتمدة منها. ساعدت أدوات الذكاء الاصطناعي في العمل.

</div>
