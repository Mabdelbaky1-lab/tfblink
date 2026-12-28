//! Every sentence that this tool says about somebody's code, in English and in Arabic.
//! Program and page take them from here, so that both say the same. `{0}` stands for the first part; names from the code
//! stand between backticks and are never translated. A part that begins with `@` is itself a word from this list.
use alloc::{string::String, vec::Vec};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Say {
    pub code: &'static str,
    pub args: Vec<String>,
}
/// Text from somebody's code, made fit for a sentence: one line, no control signs (they could steer a terminal or the log of a
/// build machine), no backticks (they mark names), not endless.
pub fn clean(t: &str) -> String {
    let plain = |c: char| match c {
        '`' => '\'',
        c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') => ' ',
        c => c,
    };
    let mut o: String = t.chars().take(160).map(plain).collect();
    if t.chars().nth(160).is_some() {
        o.push_str("...");
    }
    o
}
impl Say {
    pub fn new(code: &'static str, args: &[&str]) -> Say {
        Say { code, args: args.iter().map(|a| String::from(*a)).collect() }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Ar,
}

#[rustfmt::skip]
const WORDS: &[(&str, &str, &str)] = &[
    // names and blocks
    ("no_resource", "There is no resource type `{0}`.", "لا يوجد نوع مورد باسم `{0}`."),
    ("no_data", "There is no data source `{0}`.", "لا يوجد مصدر بيانات باسم `{0}`."),
    ("no_ephemeral", "There is no ephemeral resource type `{0}`.", "لا يوجد نوع مورد مؤقت باسم `{0}`."),
    ("no_argument", "`{0}` is not an argument of `{1}`.", "`{0}` ليس من مُعطيات `{1}`."),
    ("no_block", "`{0}` is not a block of `{1}`.", "`{0}` ليس كتلة في `{1}`."),
    ("needs_equals", "`{0}` in `{1}` is an argument, not a block: write `{0} = ...`.", "`{0}` في `{1}` مُعطى وليس كتلة: اكتب `{0} = ...`."),
    ("is_block", "`{0}` in `{1}` is a block: write `{0} { ... }` without the equals sign.", "`{0}` في `{1}` كتلة: اكتب `{0} { ... }` بلا علامة يساوي."),
    ("only_read", "`{0}` of `{1}` can only be read, not set.", "`{0}` في `{1}` للقراءة فقط، ولا يمكن تعيين قيمته."),
    ("missing_argument", "`{0}` is missing in `{1}`.", "`{0}` ناقص في `{1}`."),
    ("missing_block", "The block `{0}` is missing in `{1}`.", "الكتلة `{0}` ناقصة في `{1}`."),
    ("too_many_blocks", "The block `{0}` may stand at most {2} times in `{1}`, but it stands there {3} times.", "يُسمح بالكتلة `{0}` في `{1}` بعدد أقصاه {2}، لكنها مكتوبة {3} مرات."),
    ("too_many_single", "The block `{0}` may stand only once in `{1}`.", "يُسمح بالكتلة `{0}` مرة واحدة فقط في `{1}`."),
    ("argument_twice", "`{0}` stands twice in `{1}`.", "`{0}` مكتوب مرتين في `{1}`."),
    ("wrong_kind", "`{0}` of `{1}` needs {2}, but this is {3}.", "`{0}` في `{1}` يحتاج إلى {2}، لكن المكتوب هنا {3}."),
    ("not_a_number", "`{0}` of `{1}` needs a number, and `\"{2}\"` is none.", "`{0}` في `{1}` يحتاج إلى عدد، و`\"{2}\"` ليس عددًا."),
    ("not_yes_no", "`{0}` of `{1}` needs `true` or `false`, not `\"{2}\"`.", "`{0}` في `{1}` يحتاج إلى `true` أو `false`، وليس `\"{2}\"`."),
    ("missing_key", "`{0}` is missing in the object for `{1}`.", "`{0}` ناقص في الكائن الخاص بـ `{1}`."),
    ("ignored_key", "`{0}` is not known in `{1}`. It is ignored without any message.", "`{0}` غير معروف في `{1}`، وسيُتجاهل دون أي رسالة."),
    ("declared_twice", "The {0} `{1}` is declared twice; the first one stands in `{2}`.", "تعريف مكرر: {0} `{1}`. التعريف الأول في `{2}`."),
    ("labels", "The block `{0}` needs {1} names in quotes after it, but {2} stand there.", "الكتلة `{0}` تحتاج إلى {1} من الأسماء بين علامتي اقتباس بعدها، والمكتوب {2}."),
    ("quoted_type", "A type stands without quotes: remove them around `{0}`.", "النوع يُكتب بلا علامتي اقتباس: احذفهما من حول `{0}`."),
    ("bad_type", "`{0}` is not a type.", "`{0}` ليس نوعًا معروفًا."),
    ("count_and_each", "`count` and `for_each` stand in the same block `{0}`. Only one of them is allowed.", "اجتمع `count` و`for_each` في الكتلة `{0}`، ولا يُسمح إلا بواحد منهما."),
    ("each_kind", "`for_each` of `{0}` needs a map or a set of texts, but this is {1}.", "`for_each` في `{0}` يحتاج إلى خريطة أو مجموعة نصوص، لكن المكتوب هنا {1}."),
    ("each_toset", "Write `toset(...)` around it.", "ضعه داخل `toset(...)`."),
    ("each_to_map", "Make a map out of it: `{ for x in ... : x.name => x }`.", "حوّله إلى خريطة: `{ for x in ... : x.name => x }`."),
    ("needs_list", "`{0}` needs a list: write `[ ]` around it.", "`{0}` يحتاج إلى قائمة: ضع القيمة بين `[ ]`."),
    ("no_function", "The provider has no function `{0}`.", "لا توجد في المزوّد دالة باسم `{0}`."),
    // references
    ("no_attribute", "`{1}` has no attribute `{0}`.", "لا توجد في `{1}` خاصية باسم `{0}`."),
    ("list_needs_index", "`{0}` is a list, so `.{1}` needs a number before it: `{0}[0].{1}`.", "`{0}` قائمة، لذا يلزم رقم قبل `.{1}`: `{0}[0].{1}`."),
    ("set_without_index", "`{0}` is a set. Its members have no numbers or names.", "`{0}` مجموعة، وعناصرها بلا أرقام ولا أسماء."),
    ("no_index_here", "`{0}` is a single object, not a list: remove the brackets after it.", "`{0}` كائن واحد وليس قائمة: احذف الأقواس التي بعده."),
    ("dot_needed", "Behind `{0}` a name needs a dot, not brackets: write `.{1}`.", "بعد `{0}` يُكتب الاسم بنقطة لا بين أقواس: اكتب `.{1}`."),
    ("no_parts", "`{0}` is {1}, so nothing can follow it.", "`{0}` {1}، فلا يمكن أن يتبعه شيء."),
    ("needs_index_count", "`{0}` has `count`, so it needs a number: `{0}[0]` or `{0}[*]`.", "`{0}` يستخدم `count`، لذا يلزمه رقم: `{0}[0]` أو `{0}[*]`."),
    ("needs_index_each", "`{0}` has `for_each`, so it needs a key: `{0}[\"...\"]` or `{0}[each.key]`.", "`{0}` يستخدم `for_each`، لذا يلزمه مفتاح: `{0}[\"...\"]` أو `{0}[each.key]`."),
    ("each_star", "`{0}` has `for_each`, so it has keys and is no list. Write `values({0})[*].{1}`.", "`{0}` يستخدم `for_each`، فعناصره بمفاتيح وليس قائمة. اكتب `values({0})[*].{1}`."),
    ("index_without", "`{0}` has neither `count` nor `for_each`: remove the brackets after it.", "`{0}` بلا `count` وبلا `for_each`: احذف الأقواس التي بعده."),
    ("undeclared", "`{0}` is not declared in this module.", "لا يوجد تعريف لـ `{0}` في هذه الوحدة."),
    ("no_variable", "There is no variable `{0}` in this module.", "لا يوجد متغير باسم `{0}` في هذه الوحدة."),
    ("no_variables", "This folder uses variables in {0} places, but declares none. Is a file missing, for example `variables.tf`?", "يستخدم هذا المجلد متغيرات في {0} من المواضع، ولا يعرّف أيًّا منها. هل ينقص ملف، مثل `variables.tf`؟"),
    ("no_local", "There is no local value `{0}` in this module.", "لا توجد قيمة محلية باسم `{0}` في هذه الوحدة."),
    ("no_module", "There is no module `{0}` here.", "لا توجد وحدة باسم `{0}` هنا."),
    ("no_output", "The module `{1}` has no output `{0}`.", "لا يوجد في الوحدة `{1}` مُخرج باسم `{0}`."),
    ("no_input", "The module `{1}` has no variable `{0}`.", "لا يوجد في الوحدة `{1}` متغير باسم `{0}`."),
    ("missing_input", "The module `{1}` needs a value for `{0}`.", "الوحدة `{1}` تحتاج إلى قيمة لـ `{0}`."),
    ("bare_word", "`{0}` alone means nothing here. A text needs quotes: `\"{0}\"`.", "`{0}` وحدها لا معنى لها هنا. النص يحتاج إلى علامتي اقتباس: `\"{0}\"`."),
    ("each_without", "`{0}` stands here, but this block has no `for_each`.", "`{0}` مكتوب هنا، لكن هذه الكتلة بلا `for_each`."),
    ("count_without", "`count.index` stands here, but this block has no `count`.", "`count.index` مكتوب هنا، لكن هذه الكتلة بلا `count`."),
    ("self_outside", "`self` works only inside `provisioner`, `connection` and `postcondition`.", "`self` يعمل فقط داخل `provisioner` و`connection` و`postcondition`."),
    ("no_alias", "The provider `{0}` is not set up in this module.", "المزوّد `{0}` غير مُعدّ في هذه الوحدة."),
    // what this tool itself does not know: never called an error
    ("unknown_function", "This tool does not know the function `{0}`.", "هذه الأداة لا تعرف الدالة `{0}`."),
    ("unknown_setting", "This tool does not know `{0}` in `{1}`.", "هذه الأداة لا تعرف `{0}` في `{1}`."),
    ("unknown_block", "This tool does not know the block `{0}`.", "هذه الأداة لا تعرف الكتلة `{0}`."),
    ("unknown_type", "`{0}` belongs to no provider that this code names.", "`{0}` لا ينتمي إلى أي مزوّد يذكره هذا الكود."),
    // old names
    ("old_argument", "`{0}` of `{1}` is deprecated.", "`{0}` في `{1}` مهجور."),
    ("old_block", "The block `{0}` of `{1}` is deprecated.", "الكتلة `{0}` في `{1}` مهجورة."),
    ("old_attribute", "The attribute `{0}` of `{1}` is deprecated.", "الخاصية `{0}` في `{1}` مهجورة."),
    ("old_resource", "The resource type `{0}` is deprecated.", "نوع المورد `{0}` مهجور."),
    ("old_data", "The data source `{0}` is deprecated.", "مصدر البيانات `{0}` مهجور."),
    ("old_ephemeral", "The ephemeral resource type `{0}` is deprecated.", "نوع المورد المؤقت `{0}` مهجور."),
    // upgrades
    ("rule_excludes", "This rule does not allow {1}: `{0}`.", "هذه القاعدة لا تسمح بالإصدار {1}: `{0}`."),
    ("rules_fight", "No version in the lists fits all rules: `{0}`.", "لا يوجد في القوائم إصدار يوافق كل القواعد: `{0}`."),
    ("withdrawn", "Version {0} was taken back by its makers. Take {1}.", "سحب المطوّرون الإصدار {0}. استخدم {1}."),
    ("open_rule", "This rule lets version {1} in as soon as it is out: `{0}`.", "هذه القاعدة تسمح بالإصدار {1} فور صدوره: `{0}`."),
    ("no_effect", "The provider accepts `{0}` in `{1}` and does nothing with it.", "يقبل المزوّد `{0}` في `{1}` ولا يفعل به شيئًا."),
    ("hint", "{0}", "{1}"),
    ("hint_if", "If the value is `{1}`: {0}", "إذا كانت القيمة `{1}`: {2}"),
    ("foreign_breaks", "The module `{0}` comes from others ({1}) and itself has {2} places that do not fit {3}. Look for a newer version of it.", "الوحدة `{0}` من عمل آخرين ({1})، وفيها هي نفسها {2} من المواضع التي لا توافق {3}. ابحث عن إصدار أحدث منها."),
    // second sentences
    ("did_you_mean", "Did you mean `{0}`?", "هل تقصد `{0}`؟"),
    ("gone_since", "It is there in {0} and gone in {1}.", "كان موجودًا في {0}، ولم يعد موجودًا في {1}."),
    ("gone_by", "It is there in {0}. In {1}, the next version in these lists, it is gone.", "كان موجودًا في {0}. وفي {1}، وهو الإصدار التالي في هذه القوائم، لم يعد موجودًا."),
    ("gone_in", "It is gone since {0}.", "لم يعد موجودًا منذ {0}."),
    ("lists_end", "These lists end with {0}; a newer version may have it.", "تنتهي هذه القوائم بالإصدار {0}، وقد يوجد في إصدار أحدث."),
    ("comes_with", "The first version in the lists that has it is {0}.", "أول إصدار في القوائم يحتوي عليه هو {0}."),
    ("required_since", "In {0} it was not required, in {1} it is.", "لم يكن إلزاميًا في {0}، وهو إلزامي في {1}."),
    ("instead", "{0}", "{1}"),
    ("write_instead", "Write `{0}` instead.", "اكتب `{0}` بدلًا منه."),
    ("read_instead", "Read `{0}` instead. Its values are different: {1}.", "اقرأ `{0}` بدلًا منه. قيمه مختلفة: {1}."),
    ("take_out", "`{0}`, the new name, stands there already: take this one out.", "`{0}`، وهو الاسم الجديد، مكتوب هناك أصلًا: احذف هذا."),
    ("provider_says", "The provider says: \"{0}\"", "يقول المزوّد: \"{0}\""),
    ("can_stop", "`tofu plan` can stop here with an error.", "قد يتوقف `tofu plan` هنا بخطأ."),
    ("when_used", "This matters only when this part is really used.", "لا يهم هذا إلا عند استخدام هذا الجزء فعلًا."),
    ("planned_gone", "It is planned to go in version {0}.", "من المخطط إزالته في الإصدار {0}."),
    ("planned_other", "In version {0} the same name is planned to mean something else.", "من المخطط أن يحمل الاسم نفسه معنى آخر في الإصدار {0}."),
    ("no_replacement", "This tool knows no replacement for it.", "لا تعرف هذه الأداة بديلًا عنه."),
    ("works_now", "The new name already works in {0}, so you can change this before the update.", "الاسم الجديد يعمل بالفعل في {0}، فيمكنك تغييره قبل التحديث."),
    // files that cannot be read
    ("text_without_end", "The file cannot be read from here on: this text has no closing quote.", "لا يمكن قراءة الملف من هنا: هذا النص بلا علامة اقتباس ختامية."),
    ("line_break_in_text", "The file cannot be read from here on: a line break inside a text in quotes.", "لا يمكن قراءة الملف من هنا: سطر جديد داخل نص بين علامتي اقتباس."),
    ("heredoc_without_end", "The file cannot be read from here on: this `<<` text has no closing line.", "لا يمكن قراءة الملف من هنا: نص `<<` هذا بلا سطر ختامي."),
    ("brace_without_end", "The file cannot be read from here on: this `{` is never closed.", "لا يمكن قراءة الملف من هنا: القوس `{` لم يُغلق."),
    ("square_without_end", "The file cannot be read from here on: this `[` is never closed.", "لا يمكن قراءة الملف من هنا: القوس `[` لم يُغلق."),
    ("round_without_end", "The file cannot be read from here on: this `(` is never closed.", "لا يمكن قراءة الملف من هنا: القوس `(` لم يُغلق."),
    ("wrong_bracket", "The file cannot be read from here on: this closing bracket does not fit.", "لا يمكن قراءة الملف من هنا: قوس الإغلاق هذا في غير مكانه."),
    ("value_expected", "The file cannot be read from here on: a value is expected here.", "لا يمكن قراءة الملف من هنا: يُتوقع وجود قيمة."),
    ("name_expected", "The file cannot be read from here on: a name is expected here.", "لا يمكن قراءة الملف من هنا: يُتوقع وجود اسم."),
    ("equals_or_block_expected", "The file cannot be read from here on: `=` or `{` is expected here.", "لا يمكن قراءة الملف من هنا: يُتوقع `=` أو `{`."),
    ("new_line_expected", "The file cannot be read from here on: a new line is expected here.", "لا يمكن قراءة الملف من هنا: يُتوقع سطر جديد."),
    ("comma_expected", "The file cannot be read from here on: a comma or a closing bracket is expected here.", "لا يمكن قراءة الملف من هنا: تُتوقع فاصلة أو قوس إغلاق."),
    ("bad_directive", "The file cannot be read from here on: this `%{ ... }` does not fit.", "لا يمكن قراءة الملف من هنا: `%{ ... }` هذه في غير مكانها."),
    ("too_deep", "The file cannot be read from here on: too many brackets inside each other.", "لا يمكن قراءة الملف من هنا: أقواس متداخلة أكثر من اللازم."),
    ("a_template", "This file cannot be read as it stands. It looks like a template that another tool fills in first.", "لا يمكن قراءة هذا الملف بحالته الحالية. يبدو أنه قالب تملؤه أداة أخرى أولًا."),
    ("not_utf8", "This file is not written in UTF-8.", "هذا الملف ليس بترميز UTF-8."),
    ("bad_json", "The file cannot be read from here on: this is not correct JSON.", "لا يمكن قراءة الملف من هنا: ليست هذه صيغة JSON صحيحة."),
    // why something was not checked
    ("skip_other_provider", "Blocks of other providers: {0}. This tool has only the lists of `{1}`.", "كتل لمزوّدين آخرين: {0}. لدى هذه الأداة قوائم `{1}` فقط."),
    ("skip_no_list", "Version {0} is not in the lists, so the names of `{1}` were not checked. The nearest ones are {2}.", "الإصدار {0} ليس في القوائم، لذا لم تُفحص أسماء `{1}`. أقرب الإصدارات {2}."),
    ("skip_from", "Version {0} is not in the lists, so this tool cannot say which of the places are wrong today already. The nearest ones are {1}.", "الإصدار {0} ليس في القوائم، لذا لا يمكن تحديد المواضع التي هي خطأ اليوم قبل التحديث. أقرب الإصدارات {1}."),
    ("skip_from_rule", "No version in the lists fits the rule `{0}`, so this tool cannot say which of the places are wrong today already.", "لا يوجد في القوائم إصدار يوافق القاعدة `{0}`، لذا لا يمكن تحديد المواضع التي هي خطأ اليوم قبل التحديث."),
    ("skip_from_unclear", "The version rule `{0}` cannot be understood, so this tool cannot say which of the places are wrong today already.", "لا يمكن فهم قاعدة الإصدار `{0}`، لذا لا يمكن تحديد المواضع التي هي خطأ اليوم قبل التحديث."),
    ("skip_behind", "Names behind a value whose content does not stand in the code: {0}.", "أسماء تتبع قيمًا لا يظهر محتواها في الكود: {0}."),
    ("skip_elsewhere", "Declared nowhere in the code that could be read, but a part of the folder is missing: {0}.", "لا يوجد لها تعريف في الكود الذي أمكنت قراءته، لكن جزءًا من المجلد ناقص: {0}."),
    ("skip_block", "This tool does not check these blocks yet: {0}.", "لا تفحص هذه الأداة هذه الكتل بعد: {0}."),
    ("skip_nothing_fits", "No version in the lists fits the rules `{0}`, so the names of `{1}` were not checked.", "لا يوجد في القوائم إصدار يوافق القواعد `{0}`، لذا لم تُفحص أسماء `{1}`."),
    ("skip_unclear_rule", "The version rule `{0}` cannot be understood, so the names of `{1}` were not checked.", "لا يمكن فهم قاعدة الإصدار `{0}`، لذا لم تُفحص أسماء `{1}`."),
    ("skip_type", "The content of these types is not in the lists for {1}: {0}.", "محتوى هذه الأنواع ليس في قوائم الإصدار {1}: {0}."),
    ("skip_provider_block", "The settings of `provider \"{0}\"` are not in the lists.", "إعدادات `provider \"{0}\"` ليست في القوائم."),
    ("skip_outside", "Modules from other places: {0}. Their variables and outputs are not among your files.", "وحدات من أماكن أخرى: {0}. متغيراتها ومُخرجاتها ليست بين ملفاتك."),
    ("skip_folder", "These module folders are not among your files: {0}.", "مجلدات الوحدات هذه ليست بين ملفاتك: {0}."),
    ("skip_unread", "Modules with a file that could not be read: {0}.", "وحدات فيها ملف تعذرت قراءته: {0}."),
    ("skip_computed", "The address of these modules is calculated: {0}.", "عنوان هذه الوحدات محسوب: {0}."),
    ("skip_broken", "These files could be read only in part: {0}. In their folders, missing names are not reported.", "هذه الملفات قُرئت جزئيًا فقط: {0}. ولا يُبلَّغ في مجلداتها عن الأسماء الناقصة."),
    ("skip_generated", "Terragrunt can write more files into these folders, so missing names are not reported there: {0}.", "يمكن لأداة Terragrunt أن تضيف ملفات إلى هذه المجلدات، لذا لا يُبلَّغ فيها عن الأسماء الناقصة: {0}."),
    ("skip_template", "Another tool makes code out of these templates, so missing names are not reported in their folders: {0}.", "تصنع أداة أخرى كودًا من هذه القوالب، لذا لا يُبلَّغ في مجلداتها عن الأسماء الناقصة: {0}."),
    ("skip_tests", "Test files have rules of their own and were not checked: {0}.", "ملفات الاختبار لها قواعدها الخاصة ولم تُفحص: {0}."),
    ("skip_replaced", "OpenTofu reads the `.tofu` file with the same name instead of these: {0}.", "يقرأ OpenTofu ملف `.tofu` الذي يحمل الاسم نفسه بدلًا من هذه: {0}."),
    ("skip_provider_function", "Functions of providers: {0}.", "دوال المزوّدين: {0}."),
    ("skip_json_shape", "These parts of JSON files are calculated: {0}.", "هذه الأجزاء من ملفات JSON محسوبة: {0}."),
    ("skip_file", "These files were not read, because they are too large or damaged: {0}.", "لم تُقرأ هذه الملفات لأنها كبيرة جدًا أو تالفة: {0}."),
    ("skip_closed", "These files could not be opened: {0}.", "تعذّر فتح هذه الملفات: {0}."),
    ("skip_link", "These links lead in a circle, to nothing or out of the project, and were not followed: {0}.", "هذه الروابط تدور في حلقة أو لا تؤدي إلى شيء أو تخرج من المشروع، ولم تُتبع: {0}."),
    ("skip_many", "There are too many files with code. Reading stopped here: {0}.", "ملفات الكود أكثر من اللازم. توقفت القراءة هنا: {0}."),
    // kinds of values, used inside other sentences
    ("text", "a text", "نص"),
    ("number", "a number", "عدد"),
    ("bool", "`true` or `false`", "`true` أو `false`"),
    ("list", "a list `[ ]`", "قائمة `[ ]`"),
    ("set", "a set", "مجموعة"),
    ("map", "a group of names and values `{ }`", "مجموعة أسماء وقيم `{ }`"),
    ("variable", "variable", "المتغير"),
    ("local", "local value", "القيمة المحلية"),
    ("output", "output", "المُخرج"),
    ("module", "module", "الوحدة"),
    ("resource", "resource", "المورد"),
    ("data", "data source", "مصدر البيانات"),
    ("ephemeral", "ephemeral resource", "المورد المؤقت"),
    ("range_unsure", "Not sure: the content of these types is missing in the lists of some of these versions, so the code may stop fitting earlier: {0}.", "غير مؤكد: محتوى هذه الأنواع ناقص في قوائم بعض هذه الإصدارات، فقد يتوقف الكود عن التوافق قبل ذلك: {0}."),
    // the history of a type
    ("event_first", "is known to these lists from here on", "تعرفه هذه القوائم بدءًا من هنا"),
    ("event_came", "is new", "جديد"),
    ("event_came_required", "is new and required", "جديد وإلزامي"),
    ("event_came_read", "is new, can only be read", "جديد، للقراءة فقط"),
    ("event_gone", "is gone", "اختفى"),
    ("event_old", "is now deprecated", "صار مهجورًا"),
    ("event_not_old", "is no longer deprecated", "لم يعد مهجورًا"),
    ("event_required", "is now required", "صار إلزاميًا"),
    ("event_optional", "is now optional", "صار اختياريًا"),
    ("event_read_only", "can now only be read", "صار للقراءة فقط"),
    ("event_kind", "is now another kind of value", "صار نوع قيمته مختلفًا"),
    ("event_block", "is now a block, without the equals sign", "صار كتلة بلا علامة يساوي"),
    ("event_argument", "is now an argument, with an equals sign", "صار مُعطى بعلامة يساوي"),
    ("event_times", "may now stand a different number of times", "تغيّر عدد المرات المسموح بها"),
    // how the version was found
    ("how_given", "as you said", "بحسب اختيارك"),
    ("how_lock", "the version in the lock file", "الإصدار الموجود في ملف القفل"),
    ("how_rules", "the newest one that `{0}` allows; there is no lock file", "الأحدث الذي تسمح به `{0}`؛ لا يوجد ملف قفل"),
    ("how_before", "there is no lock file, so the step begins at the newest earlier version that `{0}` allows", "لا يوجد ملف قفل، لذا تبدأ الخطوة من أحدث إصدار سابق تسمح به `{0}`"),
    ("how_before_any", "there is no lock file and no rule, so the step begins at the newest earlier version", "لا يوجد ملف قفل ولا قاعدة، لذا تبدأ الخطوة من أحدث إصدار سابق"),
    ("how_arrived", "the code asks for version {0} already, so everything that breaks there is shown, with the notes for the step from {1} to {0}", "الكود يطلب الإصدار {0} بالفعل، لذا يُعرض كل ما يتعطّل فيه، مع تنبيهات الانتقال من {1} إلى {0}"),
    ("how_newest", "the newest one in the lists; the code has no rule and no lock file", "الأحدث في القوائم؛ لا توجد في الكود قاعدة ولا ملف قفل"),
    ("how_none", "not known", "غير معروف"),
    // the last line
    ("checked", "Checked: {0} of {1} names ({2} %). Files: {3}. Lines: {4}.", "فُحص {0} من {1} من الأسماء ({2} %). الملفات: {3}. الأسطر: {4}."),
    ("checked_part", "Checked: {0} of the {1} names that could be read ({2} %); some files could not be read as a whole. Files: {3}. Lines: {4}.", "فُحص {0} من {1} من الأسماء التي أمكنت قراءتها ({2} %)، وتعذرت قراءة بعض الملفات كاملة. الملفات: {3}. الأسطر: {4}."),
    ("breaks", "Places that break: {0}.", "المواضع التي ستتعطّل: {0}."),
    ("only_before", "Nothing else breaks in what was checked, but places that are wrong already: {0}.", "لا شيء آخر سيتعطّل فيما فُحص، لكن توجد مواضع فيها خطأ قائم من قبل: {0}."),
    ("fine", "Nothing breaks in what was checked.", "لا شيء سيتعطّل فيما فُحص."),
    ("fine_all", "Nothing breaks in what was checked, and that was every name.", "لا شيء سيتعطّل فيما فُحص، وقد فُحصت كل الأسماء."),
    ("unknown_names", "Nothing breaks in what was checked, but some names stand in none of the lists: {0}. Look at them.", "لا شيء سيتعطّل فيما فُحص، لكن بعض الأسماء ليست في أي قائمة: {0}. راجعها."),
    ("unknown_also", "Some names stand in none of the lists: {0}. Look at them.", "بعض الأسماء ليست في أي قائمة: {0}. راجعها."),
    ("nothing", "Nothing could be checked.", "تعذّر فحص أي شيء."),
    ("never", "No list shows this, so it is never checked: which values are allowed, which arguments exclude each other, what a new default does. `tofu validate` and `tofu plan` with the real provider show more of it.", "لا تُظهر أي قائمة ما يلي، لذا لا يُفحص أبدًا: القيم المسموح بها، والمُعطيات التي لا تجتمع معًا، وأثر القيم الافتراضية الجديدة. يُظهر `tofu validate` و`tofu plan` مع المزوّد الحقيقي أكثر من ذلك."),
];

pub fn has(code: &str) -> bool {
    WORDS.iter().any(|w| w.0 == code)
}
/// Every code with its sentences, for the tests and for the page.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    WORDS.iter().copied()
}
pub fn text(code: &str, args: &[String], lang: Lang) -> String {
    let Some(w) = WORDS.iter().find(|w| w.0 == code) else { return code.into() };
    let t = if lang == Lang::Ar { w.2 } else { w.1 };
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let b = rest.as_bytes();
        let n = b.get(i + 1).filter(|c| c.is_ascii_digit() && b.get(i + 2) == Some(&b'}')).map(|c| (c - b'0') as usize);
        match n {
            Some(n) => {
                match args.get(n).map(|a| a.as_str()) {
                    Some(a) if a.starts_with('@') && has(&a[1..]) => out.push_str(&text(&a[1..], &[], lang)),
                    Some(a) => out.push_str(a),
                    None => {}
                }
                rest = &rest[i + 3..];
            }
            None => {
                out.push('{');
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}
pub fn say(s: &Say, lang: Lang) -> String {
    text(s.code, &s.args, lang)
}
