<div dir="rtl">

# <img src="sign/sign.svg" width="34" align="top" alt=""> رمشة (<span dir="ltr">tfblink</span>)

**أيّ أسطر Terraform لديك ستتعطّل حين تحدّث مزوّد AWS؟** اعرفها قبل التحديث، ومعها ما تكتبه بدلًا منها. بلا Terraform وبلا إضافة، ولا حاجة إلى الإنترنت. [Read in English](README.md)

> **لم تصدر بعد.** القوائم بداخلها تجريبية: 6 إصدارات، والمحتوى الكامل لجزء من الأنواع فقط. وما ينقص يُذكر بالاسم ولا يُقال عنه إنه سليم.

داخل مشروعك:

<div dir="ltr">

```
tfblink upgrade 6
```

</div>

أو أفلِت مجلدك على الصفحة. يُقرأ داخل متصفحك، ولا يُرفع منه شيء.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="github/result-ar-dark.png">
  <img src="github/result-ar-light.png" alt="مشروع مُختلَق في طريقه من الإصدار 5.100.0 إلى 6.75.0. كل خط ملف. أربعة مواضع ستتعطّل: vpc أصبح domain في network/nat.tf، و log_group_name لم يعد موجودًا في network/logs.tf، وموضعان في tiles/server.tf.">
</picture>

كل خط ملف في طريقه إلى الإصدار الجديد. والخط المتدلّي ينقطع هنا.

## ما الذي تحصل عليه

| | |
|---|---|
| **يتعطّل** | سيتوقف الإصدار الجديد هنا برسالة خطأ |
| **قاعدة الإصدار** | القاعدة في شيفرتك لا تسمح بالإصدار الجديد |
| **قديم** | ما زال يعمل، لكن المزوّد يعدّه مهجورًا (deprecated) |
| **راجعه بنفسك** | تغيّر المعنى لا الاسم، ولا تستطيع أي قائمة أن تحسم هذا |
| **لم يُفحص** | ما بقي خارج الفحص، والسبب. الأداة لا تخمّن |

- **ملف تعديلات** لما يمكن للآلة أن تكتبه: <code dir="ltr">tfblink patch 6</code> يعرض ما يعمل اليوم أيضًا، و<code dir="ltr">--with-update</code> يضيف ما لا يعمل إلا مع الإصدار الجديد، و<code dir="ltr">--write</code> يغيّر الملفات
- **أي إصدارين** في القوائم، والخطوات الصغيرة أيضًا: <code dir="ltr">tfblink upgrade 6.75.0 --from 6.20.0</code>
- **الأسماء الخاطئة** في إصدارك الحالي، مع اقتراح الاسم الصحيح: <code dir="ltr">tfblink check</code>
- **إلى أي إصدار تصل** بلا تعديل: <code dir="ltr">tfblink range</code>
- **تاريخ مورد واحد**: <code dir="ltr">tfblink history aws_instance</code>
- **للبرامج الأخرى**: <code dir="ltr">--format json</code> أو <code dir="ltr">github</code> (علامات بجانب الأسطر) أو <code dir="ltr">markdown</code> (تقرير) أو <code dir="ltr">sarif</code>
- **أمام وكيل الذكاء الاصطناعي**: يخبره <code dir="ltr">tfblink check --strict --format json</code> بالأسماء التي اخترعها

## البناء

تحتاج إلى Rust و Node فقط، ولا يُنزَّل شيء.

<div dir="ltr">

```
./build.sh      # dist/tfblink, dist/tfblink-offline.html
./check.sh
```

</div>

الملف <code dir="ltr">dist/tfblink-offline.html</code> هو الصفحة كلها في ملف واحد يُفتح بنقرة مزدوجة. أما الصفحة التي تُنشر للآخرين فتحتاج مرة واحدة إلى جزء الويب من Rust: <code dir="ltr">rustup target add wasm32-unknown-unknown</code>. وشرح المحرّك بالإنجليزية في [core/ENGINE.md](core/ENGINE.md).

## ما لا تستطيع معرفته

القائمة تعرف الأسماء لا المعاني. القيم الافتراضية الجديدة وقواعد القيم الجديدة لا توجد في أي قائمة. ما عُرف منها من الأدلة الرسمية تجده تحت «راجعه بنفسك». أما الوحدات التي تُحمّل من مكان آخر، والمزوّدات غير AWS، فتجدها تحت «لم يُفحص».

لا تغني عن <code dir="ltr">terraform validate</code> أو <code dir="ltr">tofu validate</code>، لكنها تجيب قبل أن تنزّل أي شيء.

## مصدر القوائم

من [terraform-aws-schema](https://github.com/lonegunmanb/terraform-aws-schema) (رخصة MIT)، وهي مستخرجة من [مزوّد AWS](https://github.com/hashicorp/terraform-provider-aws) (رخصة MPL-2.0). والتنبيهات من أدلة الترقية الخاصة بالمزوّد.

رخصة MIT. ليست من صنع HashiCorp أو OpenTofu أو Amazon، ولا بموافقة منها. ساعدت أدوات الذكاء الاصطناعي في العمل.

</div>
