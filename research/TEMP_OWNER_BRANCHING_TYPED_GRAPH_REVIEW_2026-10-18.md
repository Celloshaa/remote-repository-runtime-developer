# TEMPORARY — Owner message + investigation response

Status: **FINAL CONVERSATION/RESEARCH RECORD — NON-AUTHORITATIVE FOR IMPLEMENTATION UNTIL PROMOTED**

This file is a conversation-capture artifact only. It does not modify Product truth, Product Profile schema, prodpro schema, or the implementation plan. Nothing in this file is final.

Associated uploaded visual references in this turn:
- 1000124567.png
- 1000124570.png
- 1000124569.png
- 1000124568.jpg
- 1000124571.png

## Owner message — verbatim capture

<pre>
جایی پیش اومد که مبهم باشه و بخوای ازم درموردش سوال بپرسی؟ مثلا چند گزینه ارائه بدی؟  بررسی کن چه مواقعی چنین چیزی ممکن میشه ؟ محلش کجاست ؟ دارم فکر میکنم در چنین مواقعی وقتی در نقطه ای ابهام هست ، مدل چند گزیته بر چه اساس به من میده؟ ادامه کار به دلیل این ابهام متوقف میشه یعنی از اون نقطه گراف نمیتونه پایین بره یا ادامه بده؟ اگر هر گزینه یک سناریو باشه و مدل همه رو پیاده سازی کنه و با انتخاب هر گزینه گراف با اون سنارسو دیده شه چی؟ مثلا در یک نقطه من گزینه ب رو انتخاب میکنم حالا در نقطه دیگه که اونجا هم چند راه مختلف نشون داده شده بین گزینه ها چون قبلا جای دیگه انتخاب گزینه ب روی انتخاب ها ممکنه تاثیر بذاره فرضا در محل جدید فقط ا و ب رو میتونم انتخاب کنم و ج به دلیل confluct با تصمیم قبلی که ب بود در نقطه قبلی قابل انتخاب نیست و linter ایراد میگیره. چنین چیزی ممکنه؟ چقدر effort داره چقدر با چیزی که الان داریم متفاوته ؟ رفتار فعلی چیه؟ 
اصولا من نیازی ندارم بتونم گراف رو drag کنم چون من چیزی رو دستی تغییر نمیدم باید به صورت واضح یکجا قابل نمایش باشه و ثابت اما منفک و جدا مثل تصاویری که فرستادم . اون تصویر گزافیکی رو ببین اون که بیشتر گرافیکیه . خیلی خوب نشون میده ما همچین نمایشی میخوایم . 
----
در مورد فیلد ها وقتی گفتی : 
فقط وقتی material Product/engineering responsibility به آن وابسته باشد، graph به منبع authoritative آن field trace می‌دهد. نیازی نیست کل database/API schema را داخل prodpro کپی کنیم.
*** چرا سر خود به جای من تصمیم گرفتی؟ نه اتفاقا میخوام تک تک فیلدها وجود داشته باشن مثل table دیتابیس مثل نحوه لی که mongodb هر کالکشن رو visually نمایش میده . گرافش رو دیدی؟ در هر مرحله یا نود مربوطه مثلا بخش دیتابیس و api فیلدها استفاده میشن درسته پس در کالکشن db میبینم همون ها با همون رفرنس در بخش اندپوینت ها ممونه استفاده شده باشن درسته؟ قابل ردیابی با رفرنس مشترک درسته؟ یعنی اون موجودیت در db تعریف شده در بقیه جاها استفاده شده . همیشه مثال و تشبیه تایپ اسکریپت رو لحاظ کن تا گمراه کنی کل گراف یک گراف تایپ شده است . 
-----
موارد بالا رو بررسی کن این پیام من رو دقیقا بایت به بایت + بعدا پاسخ خودت بهش رو در یک سند موقت ثبت کن تا ادامه بدیم اول بررسی کن هیچ چیز رو نهایی نکن . اول با بررسی دقیق به تمام جوانب پیامم پاسخ بده 
</pre>

## Assistant investigation response — verbatim capture

بله. بعد از بررسی **کد فعلی prodpro، روش Product Profile، دیتابیس Vitreum فعلی و پنج تصویری که فرستادید**، تصویر خیلی روشن‌تر شد. در این مرحله هیچ‌چیز را نهایی نکرده‌ام و هیچ schema یا رفتار canonical را تغییر نداده‌ام.

## ۱. آیا همین الآن جایی بوده که واقعاً باید از شما سؤال می‌پرسید؟

در fixture فعلی Vitreum، **نه**. دو Matter باز فعلی را مستقیم بررسی کردم:

- `FOUNDATION-GAP-001`
- `FOUNDATION-GAP-002`

هر دو `authority_needed = ENGINEERING` دارند، نه `OWNER`، و هر دو `options=[]` هستند. بنابراین طبق قواعد خود پروژه، مدل نباید صرفاً چون جواب را نمی‌داند سؤال را به شما پاس بدهد؛ باید evidence/engineering work انجام شود. همین با وضعیت UI که `Needs your action = 0` نشان می‌داد سازگار است.

اما مکانیزم «از owner سؤال کن» از قبل وجود دارد. قاعده‌ی فعلی دقیقاً این تفکیک را دارد:

| نوع ابهام | رفتار درست |
|---|---|
| **OWNER_BOUND** — معنی، ترجیح، اولویت یا انتخابی که فقط شما می‌توانید تعیین کنید | سؤال دقیق از شما |
| **EVIDENCE_BOUND** — پاسخ از استاندارد، source، provider، تحقیق یا engineering قابل حصول است | مدل/engineering باید تحقیق کند؛ سؤال به شما منتقل نمی‌شود |
| **DELEGATED_MATERIAL** — تصمیم مهندسی که اختیارش واگذار شده | تصمیم evidence-backed، نه حدس |
| هیچ پشتوانه‌ای وجود ندارد | `UNRESOLVED` باقی می‌ماند |

پس «مدل هرجا مردد شد چند گزینه بدهد» **رفتار مجاز نیست**.

## ۲. گزینه‌ها بر چه اساسی ساخته می‌شوند؟

این بخش جالب است، چون تقریباً همان چیزی که توصیف کردید در contract فعلی وجود دارد.

prodpro الآن `Matter.options[]` دارد و هر `Choice` دقیقاً شامل این‌هاست:

- `label`
- `effect`
- `tradeoff`
- `discovery_source`

و runtime اجازه نمی‌دهد option بدون Source ثبت شود. Product Profile هم سخت‌گیرتر می‌گوید option فقط وقتی نمایش داده شود که bounded discovery واقعاً آن alternative را پیدا کرده باشد؛ صفر یا یک گزینه هم کاملاً معتبر است و plurality نباید ساختگی ایجاد شود.

پس مسیر درست این است:

```
ambiguity
   ↓
authority routing
   ├── engineering-answerable → research
   └── genuinely owner-bound
             ↓
      discover real alternatives
             ↓
      evidence + effect + tradeoff
             ↓
          ask owner
```

از نظر روش‌های استاندارد هم مدل‌کردن branchهای شرطی کاملاً شناخته‌شده است؛ مثلاً BPMN برای Exclusive Gateway دقیقاً condition evaluation و انتخاب یک outgoing branch را تعریف می‌کند. citeturn872855search70 DMN 1.5 نیز یک استاندارد رسمی و machine-readable برای decision modeling دارد، ولی اینکه DMN برای prodpro انتخاب نهایی باشد هنوز اصلاً اثبات نشده و من آن را فقط candidate می‌دانم. citeturn872855search4

### یک gap فعلی

backend و UI می‌توانند option موجود را **نمایش** دهند؛ UI حتی effect، tradeoff و Option source را نشان می‌دهد.

ولی مسیر معمول «Open admitted work» در UI فعلی هنگام ساخت Matter، عملاً `options: []` می‌فرستد. یعنی infrastructure وجود دارد ولی discovery → option materialization هنوز یک workflow کامل end-to-end نشده است.

---

## ۳. آیا ابهام باید ادامه‌ی graph را متوقف کند؟

**نه کل graph. فقط scope وابسته به آن ابهام باید نتواند ادعای closure/readiness قوی‌تری بکند.**

رفتار فعلی prodpro تا حد زیادی همین است.

یک Matter مادی unresolved:

```
Decision / Unknown X
       │
       ├── dependent A  → blocked / reopened
       ├── dependent B  → blocked / reopened
       │
       └── unrelated C  → می‌تواند ادامه پیدا کند
```

prodpro الآن dependency closure دارد. `Term.impact` می‌تواند `FORWARD / REVERSE / BOTH / NONE / UNRESOLVED` باشد و `graph::impact` فقط dependentهای شناخته‌شده را reopen می‌کند.

همچنین refinement صریحاً Matter حل‌نشده را blocker می‌کند.

اما یک nuance مهم وجود دارد:

- draft/proposal می‌تواند حفظ شود؛
- پاسخ owner به‌تنهایی Product truth نمی‌شود؛
- **canonical acceptance برای عمق جدید** ممکن است وقتی ancestor هنوز closure ندارد رد شود؛
- unrelated branch لازم نیست متوقف شود.

بنابراین رفتار مطلوب من از خواست شما این‌طور می‌فهمم:

> «ابهام یک سد موضعی در dependency graph است، نه دکمه‌ی Pause کل Product.»

این با معماری فعلی نزدیک است، ولی باید با سناریوهای واقعی branching تست شود.

---

# ۴. ایده‌ی شما: هر Option یک Scenario کامل باشد

این **ممکن است** و مهم‌تر اینکه برای رسیدن به آن الزاماً به یک branch engine جدید نیاز نداریم.

prodpro فعلی سه primitive خیلی مناسب دارد:

```
Matter
  └── options[]

Proposal
  └── exact typed delta

ProposalPreview
  ├── candidate Product
  ├── analysis
  ├── changed_ids
  ├── invalidated_ids
  └── stale
```

بنابراین یک candidate معماری بسیار کم‌تغییر این است:

```
Owner question Q1
   ├── Option A → Proposal A → Preview graph A
   ├── Option B → Proposal B → Preview graph B
   └── Option C → Proposal C → Preview graph C
```

در UI می‌توان بدون تغییر Product truth گفت:

**Scenario A | Scenario B | Scenario C**

و هرکدام را به‌عنوان projection کامل candidate graph دید.

تا وقتی شما انتخاب نکرده‌اید هیچ‌کدام Product truth نیستند.

### بعد از انتخاب B چه می‌شود؟

این قسمت دقیقاً جایی است که current implementation و ایده‌ی شما از هم فاصله می‌گیرند.

الآن Proposalها به `base_product_revision` بسته‌اند. اگر B پذیرفته شود:

- Product canonical تغییر می‌کند؛
- Proposalهای A/C قدیمی `stale` می‌شوند؛
- runtime اجازه نمی‌دهد proposal قدیمی را blind accept کنیم.

این safety behavior بسیار خوب است.

ولی الآن prodpro **خودکار A/C را روی Product جدید دوباره اجرا نمی‌کند** تا بگوید:

> «C دیگر به علت تصمیم B در Q1 غیرمجاز است.»

برای رفتاری که شما می‌خواهید، ساده‌ترین candidate این است که بعد از decision جدید، alternativeهای dependent **روی revision جدید دوباره preview شوند**.

مثلاً:

```
Q1
A   B✓   C

             ↓ B accepted

Q2
A → PASS within stated checks
B → PASS within stated checks
C → FAIL/BLOCKED
     reason: conflicts with decision Q1:B
     refs: [Q1 decision, affected requirement, rule]
```

در این حالت C می‌تواند در UI خاکستری/غیرفعال شود، ولی **حذف نمی‌شود**؛ دلیل، rule و dependencyای که باعث exclusion شده قابل inspection است.

### آیا linter واقعاً می‌تواند این را تشخیص بدهد؟

**فقط به اندازه‌ای که constraint در graph یا checker رسمی represent شده باشد.**

اگر conflict formal/structural باشد، linter می‌تواند قطعی رد کند.

اگر conflict فقط در prose وجود داشته باشد و هنوز formalized/evidence-reviewed نشده باشد، مدل حق ندارد از روی intuition بگوید C ناممکن است؛ باید `BLOCKED/UNRESOLVED` یا expert-review باقی بماند.

این مرز مهم است.

---

## ۵. آیا باید تمام universeهای ممکن را از قبل بسازیم؟

از نظر فنی می‌شود، ولی احتمالاً بدترین نسخه‌ی این ایده است.

اگر ۱۰ نقطه‌ی تصمیم داشته باشیم و هرکدام ۳ گزینه داشته باشند، فضای نظری می‌تواند تا `3^10 = 59,049` ترکیب برسد.

برای نیاز شما ظاهراً چنین چیزی لازم نیست.

candidate ساده‌تر:

> **lazy scenario projection**

یعنی فقط در نقطه‌ی unresolved فعلی گزینه‌های واقعی را materialize/preview کنیم. بعد از انتخاب شما، downstream alternatives دوباره روی current graph محاسبه شوند.

در نتیجه همان تجربه‌ی «branching intelligent graph» را می‌گیرید بدون اینکه ۵۹ هزار Product موازی ذخیره کنیم.

این هنوز پیشنهاد تحقیقاتی است، نه تصمیم نهایی.

---

# ۶. اختلاف effort با prodpro فعلی

| قابلیت | وضعیت فعلی | فاصله‌ی تقریبی |
|---|---|---|
| Owner question | وجود دارد | کم |
| evidence-backed options | مدل/backend وجود دارد | کم تا متوسط |
| نمایش effect/tradeoff/source | وجود دارد | کم |
| Option → candidate graph | ProposalPreview تقریباً زیرساختش را دارد | متوسط |
| مشاهده‌ی A/B/C به‌صورت scenario switch | وجود ندارد | متوسط، عمدتاً projection/UI |
| تصمیم قبلی → invalidate downstream alternatives | dependency + stale وجود دارد، re-preview خودکار ندارد | متوسط |
| نگهداری همه‌ی universeها به شکل دائمی | وجود ندارد | زیاد و فعلاً ظاهراً غیرضروری |
| fixed semantic flow diagram | graph renderer فعلی مناسب این هدف نیست | متوسط |
| تمام DB/API/code fields به‌صورت typed leaves | کامل پشتیبانی نمی‌شود | متوسط تا زیاد |

من عمداً زمان/روز تخمینی نمی‌دهم چون بدون spike و acceptance fixture عدد ساختگی خواهد بود.

---

# ۷. تصاویر شما جهت UI را خیلی روشن‌تر کردند

از پنج تصویر یک الگوی مشترک واضح می‌بینم:

- layout **ثابت و محاسبه‌شده**؛
- تصمیم‌ها با diamond؛
- actionها با block؛
- subsystem/مرحله/actor در container یا lane؛
- مسیرها خوانا و غالباً orthogonal؛
- branch و loop بصری؛
- رنگ/آیکن کمک می‌کند ولی معنی فقط به رنگ وابسته نیست؛
- مهم‌تر از همه: کاربر قرار نیست topology را با drag کردن «بسازد».

تصویر Online Banking که گرافیکی‌تر است دقیقاً نشان می‌دهد منظورتان از presentation چیست: یک **diagram**، نه یک generic graph editor.

### current UI با این خواست mismatch دارد

`GraphPanel.svelte` فعلی:

- Cytoscape generic node/edge canvas است؛
- nodeها تقریباً همه rounded rectangle هستند؛
- edgeها Bezier هستند؛
- layoutهای Directed/Spread/Grid/Circle دارد؛
- و node dragging در code غیرفعال نشده، پس رفتار پیش‌فرض Cytoscape باقی مانده است.

برای شما drag عملاً responsibility اشتباه است.

برداشت من:

> graph باید read-only semantic visualization باشد؛ mutation از conversation/proposal/owner action انجام شود، نه با جابه‌جایی node.

Pan/zoom برای مشاهده می‌تواند بماند، ولی layout خودکار و ثابت باشد.

### یک candidate فنی ارزش بررسی دارد

ELK Layered برای diagramهای جهت‌دار، orthogonal routing، ports، edge labels و compound/hierarchical graphs پشتیبانی مستقیم دارد و اساساً برای block-diagram-style layout طراحی شده است. citeturn872855search0turn872855search7

بنابراین برای pass بعدی باید حداقل این دو را مقایسه کنیم:

1. نگه‌داشتن Cytoscape و سخت‌تر کردن renderer/layout؛
2. **ELK برای layout + SVG/DOM/Svelte برای rendering semantic shapes**.

گزینه‌ی دوم برای چیزی شبیه تصاویر شما از نظر قابلیت خام promisingتر است، چون ELK خودش renderer نیست و فقط positions/routes را محاسبه می‌کند؛ بنابراین می‌توانیم Decision را diamond، Database entity را table-card، Flow step را action-box و subsystem را container نمایش دهیم. citeturn872855search9

هنوز انتخابش نکرده‌ام.

---

# ۸. درباره‌ی fieldها: تصحیح پاسخ قبلی من

اینجا اعتراض شما درست است. من یک distinction معماری را به‌اشتباه به Product intent تبدیل کردم.

وقتی گفتم:

> «لازم نیست کل database/API schema را داخل prodpro کپی کنیم»

اگر از آن برداشت شود که **همه‌ی fieldها نباید در graph دیده شوند**، اشتباه است.

خواسته‌ی شما را الآن این‌طور می‌فهمم:

> **تمام fieldهای واقعی باید در typed graph قابل مشاهده و قابل trace باشند.**

اما source of truth آن‌ها نباید دستی برای بار دوم در یک schema موازی تایپ شود.

این دو کاملاً با هم سازگارند:

```
authoritative DB/API/code schema
          │
          ▼
read-only typed projection
          │
          ▼
prodpro visual graph
```

اتفاقاً Rule 27 فعلی Product Profile هم اجازه‌ی projection تا `backend/database/API/code attributes` را می‌دهد و می‌گوید implementation source خودش authoritative بماند.

پس اصلاح دقیق جمله‌ی قبلی من این است:

> **همه‌ی fieldها نمایش داده شوند؛ ولی از source واقعی‌شان projection شوند، نه اینکه prodpro یک نسخه‌ی دستی و مستقل از همان schema بسازد.**

---

# ۹. تشبیه TypeScript که گفتید، به نظرم دقیقاً مفید است

TypeScript compatibility ساختاری است: typeها بر اساس memberهایشان مقایسه می‌شوند و compiler memberهای مورد انتظار و type هر member را بررسی می‌کند. citeturn872855search1

در vision شما چیزی شبیه این داریم:

```
Semantic concept
CustomerId
     │
     ├── DB
     │    users.customer_id
     │    UUID
     │    NOT NULL
     │
     ├── API
     │    CreateUserRequest.customerId
     │    string(uuid)
     │    required
     │
     └── Code
          Customer.customerId
          CustomerId
```

هر سه leaf باید در graph دیده شوند.

اما من پیشنهاد نمی‌کنم هر سه literally یک Node ID باشند، چون constraintهایشان ممکن است متفاوت باشد. بهتر است:

- هر concrete field identity خودش را داشته باشد؛
- همگی به یک semantic concept/type/contract trace شوند؛
- linter compatibility بین boundaryها را بررسی کند.

مثل TypeScript:

```
interface Contract {
  customerId: CustomerId
}

DB representation  ─┐
API representation ─┼─ compatible with Contract ?
Code representation ─┘
```

OpenAPI خودش API surface و Schema Objectها و `$ref`های بین آن‌ها را formally توصیف می‌کند. citeturn872855search5 JSON Schema نیز `properties`، type و `required` را صریح تعریف می‌کند. citeturn520658search0turn520658search2

پس برای API این نوع projection می‌تواند از artifact authoritative استخراج شود، نه از حافظه‌ی مدل.

برای DB هم باید source واقعی DB/migration/schema introspection authoritative باشد.

برای MongoDB یک caveat مهم داریم: اگر collection واقعاً schema validation نداشته باشد، fieldهایی که فقط از documentهای مشاهده‌شده استخراج شده‌اند **نباید به‌عنوان complete schema معرفی شوند**. می‌توان همه‌ی observed fieldها را نشان داد، ولی claim ceiling باید «observed» باشد، نه «این تمام schema است».

---

# ۱۰. آیا prodpro فعلی همین full-field typed graph را دارد؟

**نه، کامل نه.**

چیزی که الآن دارد:

- `Selector::Field` با JSON Pointer برای address کردن field داخل یک canonical prodpro record/event؛
- `Node.values[]` برای typed RDF literals؛
- conceptual Types مثل `Information`, `Interface`, `HttpOperation`, `Function`;
- trace/dependency edges.

اما فعلاً primitive عمومی‌ای که بگوید:

```
Postgres table.field
Mongo collection.field
OpenAPI schema.property
TypeScript type.member
```

را از artifact واقعی ingest کند و به‌عنوان external typed implementation leaves وارد یک projection واحد کند، وجود ندارد.

پس این یک **gap واقعی** نسبت به intent شماست.

نکته‌ی مهم این است که برای پر کردن این gap احتمالاً لازم نیست هزاران Product Node را دستی persist کنیم. candidate قوی‌تر این است:

```
DB schema adapter
OpenAPI / JSON Schema adapter
TypeScript compiler adapter
...
       ↓
stable source-backed leaf identities
       ↓
typed projection + trace graph
```

و سپس همان field در viewهای مختلف قابل دنبال‌کردن باشد.

relationهای دقیق این لایه را هنوز نباید اسم‌گذاری یا وارد ontology کنیم؛ اول باید بر اساس sourceهای authoritative و use-case واقعی تحقیق شوند.

---

# ۱۱. ترکیب دو ایده‌ی شما یک نتیجه‌ی مهم دارد

اگر این دو نیاز را کنار هم بگذاریم:

1. **decision branches / scenario alternatives**
2. **full typed field-level graph**

آن وقت prodpro خیلی شبیه یک «compiler-like Product model» می‌شود:

```
owner intent / evidence
        ↓
typed Product graph
        ↓
decision constraints
        ↓
scenario narrowing
        ↓
interface/data/API/DB/code shapes
        ↓
cross-layer type / trace validation
```

و مثال شما دقیقاً شبیه type narrowing می‌شود:

```
Decision Q1 = B

Possible at Q2:
A ✓
B ✓
C ✗  conflicts with constraint introduced by Q1:B
```

ولی باید تأکید کنم: این analogy مفید است؛ هنوز ثابت نکرده‌ایم که همه‌ی Product semantics را می‌توان مثل TypeScript به constraints کاملاً decidable تبدیل کرد. بخش‌هایی همچنان review/evidence-based خواهند بود.

---

# ۱۲. چیزی که فعلاً از بررسی نتیجه می‌گیرم — نه تصمیم نهایی

سه gap واقعی داریم:

**A. Decision experience**

Primitiveها موجودند، ولی `Choice → candidate ProposalPreview → scenario view → downstream re-evaluation` هنوز به‌صورت یک experience کامل وصل نشده است.

**B. Visualization**

renderer فعلی generic graph است، در حالی که intent شما fixed semantic diagram شبیه flowchartهای ارسالی است. Drag برای نیاز شما لازم نیست.

**C. Implementation-field projection**

روش Product Profile این امکان را پیش‌بینی کرده، ولی runtime فعلی prodpro هنوز DB/API/code fields را به شکل full source-derived typed leaves نمایش نمی‌دهد.

این سه مورد به هم مرتبط‌اند، ولی هیچ‌کدام در این مرحله نیاز به ایجاد schema دلخواه ندارند.

---

## سند موقت

پیام شما را verbatim در این فایل ثبت کردم و این پاسخ نیز عیناً زیر آن ثبت شده است:

`/root/developer-21.4-runtime-efficiency/research/TEMP_OWNER_BRANCHING_TYPED_GRAPH_REVIEW_2026-10-18.md`

فایل صریحاً **TEMPORARY / NON-AUTHORITATIVE** است. هیچ تغییری در Product Profile schema، ontology یا implementation برای این ایده‌ها انجام نداده‌ام.

در مرحله‌ی بعد، قبل از اینکه چیزی را برای Codex نهایی کنیم، به نظرم باید دقیقاً سه candidate را با fixture عملی مقایسه کنیم: **scenario-by-proposal**, **constraint propagation بعد از owner decision** و **source-derived full field graph + fixed semantic rendering**.

---

## Owner follow-up — verbatim capture

<pre>
اینجا : 
هر دو authority_needed = ENGINEERING دارند، نه OWNER، و هر دو options=[] هستند. بنابراین طبق قواعد خود پروژه، مدل نباید صرفاً چون جواب را نمی‌داند سؤال را به شما پاس بدهد؛ باید evidence/engineering work انجام شود. همین با وضعیت UI که Needs your action = 0 نشان می‌داد سازگار است.

ما از کجا بدونیم باید اقدامی انجام شه یعنی خودت حین تست چطور این رو بازگذاشتی و رها کردی؟ همون موقع باید اقدامی صورت میگرفت مثلا دستور تحقیق در این باره به ندل در یک template خاص داده میشد وارد تسک های shrimp میشد مدل بعد از اتمام فرایند یا همون لحظه تحقیق رو اغاز میکرد یعنی مثلا گزینه های باز به صورت خودکار تبدیل به تسک فعال شوند و مدل با tool call در یک زمان مناسب مناسب از طرف prodpro وارد چرخه تحقیق میشد یا مثل hook . باید بررسی بشه . نباید رها میشد.
----
در مورد :
۳. آیا ابهام باید ادامه‌ی graph را متوقف کند؟
نه کل graph. فقط scope وابسته به آن ابهام باید نتواند ادعای closure/readiness قوی‌تری بکند.
رفتار فعلی prodpro تا حد زیادی همین است.
و هرجا همینطوره یعنی وضعیت این شکله : رفتار باید deterministic و قابل پیشبینی و از قبل تعریف شده باشه.
----
اینجا مثلا :
بنابراین رفتار مطلوب من از خواست شما این‌طور می‌فهمم:
«ابهام یک سد موضعی در dependency graph است، نه دکمه‌ی Pause کل Product.»
شاید بهتر باشه برای ادامه مدل وارد فرایند رفع ابهام بشه و کنترلش کنیم با tool call و ورک فلو مشخص یا .. با کمترین افورت و روش قابل تعریف و اطمینان با توجه به امکانات mcp و مستندات به روز.
----
به این نیاز نداریم به نظرم پیچیدگی اضافه میکنه :
Owner question Q1
   ├── Option A → Proposal A → Preview graph A
   ├── Option B → Proposal B → Preview graph B
   └── Option C → Proposal C → Preview graph C
مگر اینکه با افورت کم قابل انجام باشه یا وضعیت فعلی عملا کارامد نباشه - نیاز به بررسی - الان چه میشود ؟ 
----
در مورد نحوه نمایش بله حالت گرافیکی و اون کیفیت نمایش بدون قابلیت درک و واضح و منفک . نود ها میتونن expand بشن 
----
تا اینجا این پیامم و پاسخ به این رو در همون سند ثبت کن بایت به بایت . باید پیام اولم + پاسخ قبلی + این پیام + پاسخ به این پیام در سند باشه دقیق و بایت به بایت در پایان
</pre>

## Assistant follow-up response — verbatim capture

بله؛ اینجا یک **gap عملیاتی واقعی** پیدا کردیم و پاسخ قبلی من در این قسمت ناقص بود.

من آن دو Matter را در تست به‌عنوان «state فعلیِ blocked» مشاهده کردم و چون قرارداد فعلی prodpro عمداً می‌گوید «task manager نیست»، آن‌ها را به‌عنوان defectِ orchestration علامت نزدم. با روشن‌شدن خواست شما، این کافی نیست: **Matter مهندسیِ معتبر نباید فقط ثبت و رها شود.** اگر سیستم می‌داند پاسخ در مسیر ENGINEERING است، باید یک مسیر ادامه‌ی کار deterministic داشته باشد.

## رفتار فعلی دقیقاً چیست؟

من دوباره Vitreum را از خود MCP خواندم. روی root دو Matter فعلی واقعاً این وضعیت را دارند:

```text
ISSUE
authority_needed = ENGINEERING
resolution = null
options = []
```

و `prodpro__focus` هم آن‌ها را در `matters[]` برمی‌گرداند و readiness را BLOCKED نگه می‌دارد؛ اما `allowed_actions` فقط actionهای خود prodpro مثل `discover / inspect / focus / propose / preview / refinement` را می‌دهد. هیچ actionی از جنس «این engineering work را اجرا کن» یا «به Shrimp بسپار» وجود ندارد.

کد فعلی هم صریح است: prodpro مستقل است و **Developer connector یا task manager ندارد**.

از طرف دیگر Developer/Shrimp نیز الآن خودکار این اتصال را انجام نمی‌دهد. رفتار واقعی Developer این است:

```text
model
  ↓
shrimp__split_tasks
  ↓
Shrimp task = pending
  ↓
model calls shrimp__execute_task(taskId)
  ↓
task = in_progress
  ↓
Developer از این لحظه tool activity را به همان task متصل می‌کند
```

Developer بعد از دیدن یک Matter در MCP دیگر، خودش task تولید نمی‌کند.

پس الآن واقعاً این شکاف وجود دارد:

```text
prodpro discovers ENGINEERING work
             ↓
        Matter persists
             ↓
       readiness blocks

             X

     no automatic work handoff
```

این همان چیزی است که شما به‌درستی روی آن دست گذاشتید.

## رفتاری که باید بررسی کنیم: «هیچ Matter مادی orphan نماند»

به‌عنوان **candidate invariant**، نه تصمیم نهایی، چیزی که با خواست شما سازگارتر است این است:

```text
هر Matter مادیِ current و unresolved باید دقیقاً یک سرنوشت عملیاتی قابل مشاهده داشته باشد:

OWNER
→ در Attention Center به owner برسد

ENGINEERING
→ در مسیر اجرای engineering/research قرار بگیرد

BLOCKED_BY_UPSTREAM
→ دقیقاً معلوم باشد منتظر چه تصمیم/شاهدی است

RESOLVED
→ disposition و evidence آن ثبت شده باشد
```

یعنی چیزی شبیه «unresolved ولی هیچ‌کس قرار نیست کاری بکند» نباید حالت معتبر عملیاتی باشد.

مهم است که برای این invariant لزوماً field جدیدی در Product Profile یا graph لازم نیست. `Matter` فعلی همین حالا موارد لازم برای routing را دارد: `id`, `kind`, `targets`, `authority_needed`, `body`, `rationale`, `resolution`.

---

# مسیر کم‌هزینه‌تر و قابل‌اعتمادتر

بعد از بررسی MCP جدید و معماری Developer، من **فعلاً prodpro → Shrimp مستقیم** را انتخاب خوبی نمی‌دانم.

یعنی این:

```text
prodpro process
   ↓
becomes MCP client itself
   ↓
calls Shrimp MCP
```

اگرچه می‌تواند deterministic باشد، prodpro را به Shrimp و configuration یک host خاص وابسته می‌کند. همچنین یک MCP server استاندارد به‌طور عمومی حق ندارد از namespace کل MCPهای sibling که client در اختیار مدل گذاشته استفاده کند؛ برای این کار باید خودش client/orchestrator دیگری شود.

این با هدف قبلی ما که prodpro مثل یک MCP مستقل در Developer، Codex CLI و hostهای دیگر حاضر شود، اصطکاک ایجاد می‌کند.

## گزینه‌ی ساده‌تر: reconciliation در agent loop

ما تقریباً تمام اطلاعات لازم را همین حالا داریم.

یک planning loop می‌تواند در checkpointهای مشخص این کار را انجام دهد:

```text
prodpro state/result
       ↓
find current unresolved admitted Matters
       ↓
route by authority_needed
       │
       ├── OWNER
       │      → surface owner action
       │
       └── ENGINEERING
              ↓
       reconcile with Shrimp
              ↓
       create task if absent
              ↓
       execute when runnable
              ↓
       research / evidence work
              ↓
       return evidence to prodpro
              ↓
       proposal / disposition
              ↓
       targeted revalidation
```

این به background daemon یا polling دائمی نیاز ندارد.

### checkpointهای قابل پیش‌بینی

candidate کم‌هزینه این است که reconciliation در چند نقطه‌ی دقیق انجام شود:

1. **هنگام شروع planning mode / session planning**
2. **بعد از هر prodpro write که Matter یا blocker جدید ایجاد می‌کند**
3. **وقتی focus/refinement روی scope فعال Matter مهندسی unresolved نشان می‌دهد**
4. **قبل از اینکه مدل بگوید planning این scope تمام یا idle شده است**
5. **بعد از پایان یک Shrimp task، قبل از انتخاب task بعدی**

این از hook نامرئی بهتر است، چون lifecycle آن explicit و قابل تست است.

---

# Matter چگونه به Shrimp تبدیل شود؟

برای این هم به schema جدید prodpro نیاز نداریم.

Matter ID می‌تواند correlation identity باشد.

مثلاً از:

```text
matter.id
matter.body
matter.targets
matter.authority_needed
matter.rationale
current revision
```

یک Shrimp task ساخته شود که در description/notes خود همان exact `matter.id` را نگه دارد.

یک template عملیاتی می‌تواند مفهومی شبیه این باشد:

```text
Task:
Resolve prodpro engineering matter <matter-id>

Input:
- exact Matter
- exact targets/revision
- admitted question/resolution obligation
- currently known sources/findings

Work:
1. inspect exact prodpro target and admission source
2. obtain authoritative engineering evidence
3. capture/qualify evidence in prodpro
4. propose the minimum justified Product change, or explicit NO_CHANGE
5. preview/review
6. obtain proper disposition
7. re-read current focus/refinement

Verification:
- the Matter is no longer unresolved
- its evidence/disposition is current
- the relevant blocker has disappeared or changed to the next explicit blocker
- no unrelated Product truth was changed
```

Shrimp فقط **execution/task status** را نگه می‌دارد؛ Matter همچنان semantic reason/work obligation است. بنابراین task truth دوم نمی‌سازیم.

---

# چه زمانی task فعال شود؟

این قسمت باید deterministic باشد، نه «مدل هر وقت صلاح دید».

یک candidate rule ساده:

### اگر هیچ Shrimp task در حال اجرا نیست

Matter مهندسی current که active focus را block می‌کند:

```text
create/reconcile task
→ shrimp__execute_task
→ شروع تحقیق
```

### اگر یک task همین الآن در حال اجراست

کار فعلی را بی‌دلیل preempt نکنیم.

Matter جدید:

```text
→ به Shrimp به‌صورت pending اضافه شود
→ correlation با Matter حفظ شود
→ در checkpoint پایان task دوباره reconcile شود
```

اگر همان Matter دقیقاً blocker وظیفه‌ی فعلی باشد، می‌تواند داخل همان task resolution path شود و task اضافی نسازیم.

این deduplication مهم است؛ وگرنه هر finding کوچک task جدید تولید می‌کند.

### چه چیزی task می‌شود؟

**هر BLOCKED finding نه.**

این اشتباه بزرگی خواهد بود.

در Vitreum فعلی ده‌ها finding تکراری داریم. چیزی که boundary مناسب‌تری دارد **current admitted unresolved ENGINEERING Matter** است، چون Matter قبلاً admission/routing را گذرانده است.

پس:

```text
77 findings
≠ 77 Shrimp tasks
```

ممکن است همان دو Matter engineering فعلی تعداد زیادی از آن findingها را پوشش دهند.

---

# آیا MCP خودش راه استانداردی برای این orchestration دارد؟

چند قابلیت را بررسی کردم.

## Server instructions — بله، مفید و کم‌هزینه

MCP server می‌تواند server-wide `instructions` بدهد و مستندات فعلی OpenAI صریحاً می‌گویند ChatGPT و Codex این instructions را همراه metadata ابزارها مصرف می‌کنند. این دقیقاً برای «قبل/بعد از فلان tool این sequence را رعایت کن» مناسب است. citeturn100887search2turn100887search8

بنابراین prodpro می‌تواند بدون شناخت Shrimp اعلام کند:

```text
A current admitted ENGINEERING matter is actionable work.
Do not leave it orphaned.
The host/agent must route it to its configured engineering task/execution authority
before claiming the affected planning scope idle or complete.
```

ولی یک محدودیت مهم دارد: instruction به‌تنهایی **hard runtime enforcement روی هر MCP client دنیا نیست**.

## Codex CLI — می‌توان قوی‌ترش کرد

OpenAI برای Codex صریحاً `AGENTS.md` را برای guidance پایدار معرفی می‌کند و حتی در راهنمای MCP پیشنهاد می‌کند برای استفاده‌ی reliable از یک MCP rule مربوطه را در `AGENTS.md` قرار دهید. citeturn100887search0turn100887search10

پس در Codex می‌توانیم همان reconciliation rule را در instruction boundary داشته باشیم؛ بدون اینکه prodpro از Codex خبر داشته باشد.

Developer نیز همین حالا project/bootstrap instructions دارد و Shrimp task-state authority را به مدل اعلام می‌کند. پس برای Developer نیز محل طبیعی همین agent-loop policy است.

## MCP Tasks extension — برای این مسئله baseline خوبی نیست

MCP 2026-07-28 Tasks extension می‌تواند یک `tools/call` را به asynchronous task تبدیل کند و `tasks/get/update/cancel` و task notifications بدهد. اما آن task، lifecycle خود MCP call است؛ خودش به معنی «یک Shrimp task بساز و مدل را وادار کن ابزارهای دیگر را اجرا کند» نیست. citeturn963830search3turn963830search8

استفاده از آن برای کار ما احتمالاً یک task authority دوم کنار Shrimp ایجاد می‌کند؛ بنابراین baseline مناسبی نمی‌بینم.

## Elicitation / input_required

برای **OWNER-bound** بسیار مرتبط است: MCP جدید می‌تواند هنگام نیاز به input، درخواست input_required/elicitation را از client عبور دهد. citeturn963830search3turn963830search9

اما برای ENGINEERING research ابزار مناسبی نیست؛ چون سؤال engineering نباید به owner منتقل شود.

## Sampling / اینکه prodpro خودش از model بخواهد تحقیق کند

این مسیر را برای معماری جدید توصیه نمی‌کنم. در revision 2026-07-28، Roots/Sampling/Logging deprecated شده‌اند و راهنمای پروتکل می‌گوید implementation جدید نباید روی آن‌ها بنا شود. citeturn963830search1

بنابراین «prodpro از داخل خودش مدل را صدا بزند تا تحقیق کند» پایه‌ی خوبی برای سیستم ما نیست.

---

# نتیجه‌ی مهم: دو نوع guarantee را جدا کنیم

این distinction برای طراحی لازم است.

### ۱. Semantic safety — می‌تواند hard باشد

prodpro همین الآن می‌تواند deterministic تضمین کند:

```text
Matter unresolved
→ affected scope cannot claim closure/terminal readiness
→ unrelated scope need not be blocked
→ accepted decision/change triggers targeted re-evaluation
```

این در خود prodpro enforce می‌شود.

### ۲. Work liveness — نیازمند agent/orchestrator است

اینکه:

```text
ENGINEERING matter appeared
→ somebody actually starts research
```

یک graph invariant صرف نیست؛ execution orchestration است.

یک standalone MCP server نمی‌تواند به‌طور استاندارد تضمین کند که هر client دلخواه، sibling tool دیگری مثل Shrimp را فوراً call کند.

برای hostهایی که کنترل داریم، مثل Developer و Codex، می‌توانیم این رفتار را بسیار قابل‌اعتماد کنیم:

```text
prodpro Matter
+
server instructions
+
Developer project policy / Codex AGENTS
+
Shrimp reconciliation
```

اگر بعداً اثبات شود که **hard liveness across arbitrary MCP clients** requirement است، آن‌وقت باید یک orchestrator واقعی داشته باشیم؛ نه اینکه وانمود کنیم tool description چنین تضمینی می‌دهد.

---

# بنابراین «ambiguity سد است» را کمی اصلاح می‌کنم

پیشنهاد قبلی من منفعل بود.

مدل بهتر این است:

```text
ambiguity discovered
       ↓
classify authority deterministically
       ↓
┌───────────────────────────┬────────────────────────────┐
│ OWNER                     │ ENGINEERING                │
│                           │                            │
│ owner action surfaced     │ research task reconciled   │
│ affected scope waits      │ research loop starts       │
└───────────────────────────┴────────────────────────────┘
       ↓
resolution/disposition
       ↓
targeted revalidation
       ↓
continue/refine graph
```

یعنی در branch فعال، **BLOCKED فقط یک بن‌بست نمایشی نیست؛ transition به resolution workflow است.**

در همان زمان branchهای unrelated می‌توانند کار خود را ادامه دهند.

این رفتار باید با یک state/transition table و acceptance tests تعریف شود، نه با تصمیم آزاد مدل در هر بار.

---

# درباره‌ی A/B/C scenarioها: با اصلاح شما موافقم

بعد از نگاه دوباره به implementation فعلی، من هم آن معماری را baseline نمی‌دانم.

الآن رفتار واقعی گزینه این است:

```text
Matter with options
       ↓
owner selects/clicks B
       ↓
B فقط به‌عنوان reply ثبت می‌شود
       ↓
Product truth تغییر نمی‌کند
       ↓
Propose explicit reconciliation
       ↓
ProposalPreview
       ↓
owner accepts/rejects
```

این از نظر safety خوب است.

بنابراین در baseline نیاز نداریم:

```text
A → whole parallel graph
B → whole parallel graph
C → whole parallel graph
```

را از قبل بسازیم.

### درباره‌ی conflict گزینه‌ها

وقتی Q1 قبلاً B شده، گزینه‌های Q2 باید بر اساس **current accepted revision** تولید/بررسی شوند.

اگر C با constraint فعلی به‌صورت deterministic conflict دارد:

```text
C → unavailable / invalid
reason → exact conflicting decision/rule/ref
```

اگر conflict قابل اثبات نیست، مدل حق ندارد C را صرفاً با استدلال زبانی حذف کند.

برای این کار شاید اصلاً scenario graph لازم نباشد.

فقط اگر بعداً usability test نشان دهد `effect + tradeoff + evidence` برای یک انتخاب مادی کافی نیست، می‌توانیم **on-demand preview** را بررسی کنیم. یعنی preview فقط وقتی ارزش تصمیم‌گیری دارد، نه برای هر گزینه و هر سؤال.

این تغییر effort را به‌شدت پایین می‌آورد.

---

# Visualization

تأیید شما را این‌طور ثبت می‌کنم:

- graph **read-only از نظر layout** باشد؛
- drag برای تغییر یا مرتب‌سازی لازم نیست؛
- layout deterministic و خودکار؛
- pan/zoom برای مشاهده اشکالی ندارد؛
- diagram باید یک‌جا و قابل فهم باشد ولی بخش‌ها visually منفک باشند؛
- shape نوع semantic object را نشان دهد؛
- branch/decision/flow بصری واضح باشد؛
- container/lane برای context یا subsystem؛
- edgeها خوانا و ترجیحاً routed؛
- **Node قابل expand باشد**.

Expand خیلی مهم است، چون با requirement قبلی شما درباره‌ی تمام fieldها خوب جفت می‌شود:

```text
Database
└── users
    ├── id: UUID
    ├── email: text
    ├── status: UserStatus
    └── ...

API
└── POST /users
    ├── request
    │   ├── email
    │   └── ...
    └── response
        ├── id
        └── status
```

در حالت collapsed، graph readable می‌ماند؛ در حالت expanded، leafهای typed و traceهای دقیق دیده می‌شوند.

Expand/collapse صرفاً presentation است و نباید Product meaning یا graph membership را تغییر دهد.

---

# درباره‌ی همان دو Matter فعلی Vitreum

با requirement جدید شما، آن‌ها نباید صرفاً به شکل:

```text
ENGINEERING
unresolved
BLOCKED
```

در UI باقی بمانند.

در یک planning session واقعی، انتظار درست احتمالاً این است:

```text
FOUNDATION-GAP-001
→ engineering work obligation
→ Shrimp task pending/in_progress
→ evidence/research
→ prodpro disposition

FOUNDATION-GAP-002
→ engineering work obligation
→ Shrimp task pending/in_progress
→ evidence/research
→ prodpro disposition
```

من الآن عمداً این دو task را ایجاد نکردم، چون درخواست این turn شما **بررسی و ثبت** بود و هنوز این workflow را نهایی نکرده‌ایم. اما در acceptance بعدی، وجود Matter مهندسی بدون route اجرایی باید خودش یک finding در سطح integration/workflow محسوب شود.

---

## جمع‌بندی فعلی — هنوز غیرنهایی

به‌جای افزودن branch engine و task engine به prodpro، candidate مینیمال‌تر این است:

```text
prodpro
  owns:
    Product meaning/evidence
    Matter admission/routing
    blockers
    resolution
    targeted reopening

Shrimp
  owns:
    execution task/status

agent/host planning loop
  owns:
    deterministic reconciliation
    Matter(ENGINEERING) ↔ Shrimp task
    when to execute next
```

این از معماری فعلی فاصله‌ی نسبتاً کمی دارد و authorityها را قاطی نمی‌کند.

نکته‌ای که هنوز باید قبل از نهایی‌سازی با fixture اثبات کنیم این است: **آیا server instructions + Developer/Codex planning policy برای liveness موردنظر شما به‌اندازه‌ی کافی قابل‌اعتماد است، یا نیاز به یک enforcement point واقعی در host داریم.** من این را فعلاً `UNRESOLVED` نگه می‌دارم؛ چون تفاوت بین «مدل معمولاً رعایت می‌کند» و «سیستم تضمین می‌کند» برای این پروژه اساسی است.

---

## ثبت سند

این پیام شما و همین پاسخ را به همان سند موقت اضافه کردم. ترتیب سند اکنون این است:

```text
1. پیام اول شما
2. پاسخ قبلی من
3. پیام فعلی شما
4. همین پاسخ
```

سند همچنان صریحاً **TEMPORARY / NON-AUTHORITATIVE** است و هیچ تغییر Product Profile/schema/implementation از این بررسی ایجاد نشده است.

`/root/developer-21.4-runtime-efficiency/research/TEMP_OWNER_BRANCHING_TYPED_GRAPH_REVIEW_2026-10-18.md`

متن این turn را نیز به‌صورت verbatim در همان سند نگه داشتم؛ چیزی از این بحث به plan نهایی منتقل نشده است.

---

## Owner final clarification — verbatim capture

<pre>
وقتی داریم روی گراف کار میکنیم مفاعیم رو قاطی نکن ساده نگاه کن مدل داره روی گراف کار میکنه به ابهام از نوع تحقیق میرسه > باید فورا تحقیق اغاز بشه و بعد از ثبت نتیجه ادامه بده . اینطوری ساده نگاهش کن . در جایی مثل چت جی پی تی یعنی اینجا طبیعتا rag نداریم یا ایجنت یا اینکه خود به خود هدایت شی جز با tool call از سمت همون prodpro درسته؟ پس تسک تحقیقاتی باید لز درون خود prodpro اجرا بشه درست میگم ؟ میتونیم به shrimp مرتبطش کنیم و مساله تبدیل شدن به تسک ؟ یعنی این کار رو با زمانی که کل گراف تبدیل به تسک میشه باهم یکپارچه کنیم نه اینکه مجزا بنویسیم تفاوتش اینه که اینجا فورا تسک تولید و مدل هدایت میشه. اگر محل اجرا کدکس باشه اکنجا شاید جز tool call راه بهتری باشه باید تحقیق کنیم شفاف کنیم . ولی میخوام ساده سر راست کارامد باشه . برای همه جا یکسان باشه اگر effort این زیاده خیلی ساده مدل وقتی چیزی رو باز گذاشت در جواب tool call پاسخی بگیره که موارد .. و .. باز هستند و باید براشون تحقیق کنی تحقیق کن و این موارد باز رو به صورت مستند و دقیق و با رفرنس ببند و بعد ادامه ممکن بشه . این شدنیه فکر میکنم و ساده ست.
-----
لطفا سند رو نهایی کن با این پیام و پاسخت به این پیام تا ادامه بدیم

----
</pre>

## Assistant final response — verbatim capture

بله. اگر مسئله را همان‌طور که گفتید ساده نگه داریم، به یک معماری خیلی مستقیم می‌رسیم و لازم نیست prodpro را به agent، RAG system یا task runner داخلی تبدیل کنیم.

## مدل ساده و واحد

وقتی مدل روی graph کار می‌کند و prodpro به یک ابهام از نوع ENGINEERING می‌رسد، رفتار باید این باشد:

1. prodpro همان Matter را canonical ثبت می‌کند.
2. affected scope را برای ادامه‌ی قوی‌تر block می‌کند.
3. همان tool result به مدل می‌گوید این موارد باز هستند و اکنون باید برایشان تحقیق authoritative انجام شود.
4. مدل در همان session/turn با ابزارهای تحقیقی که host در اختیارش گذاشته تحقیق را انجام می‌دهد.
5. evidence و نتیجه دوباره در prodpro ثبت و Matter disposition می‌شود.
6. prodpro revalidate می‌کند.
7. همان کار graph از همان نقطه ادامه پیدا می‌کند.

یعنی ENGINEERING ambiguity نباید به «یک آیتم باز برای بعد» تبدیل شود. در مسیر فعال باید به‌صورت پیش‌فرض یک transition به research باشد.

## آیا research باید داخل خود prodpro اجرا شود؟

یک تفکیک مهم وجود دارد.

خود prodpro باید مسئول این‌ها باشد:

- تشخیص اینکه research لازم است؛
- exact Matter و target/revision؛
- اینکه چه چیزی هنوز unresolved است؛
- اینکه affected scope تا رفع آن جلوتر نرود؛
- الزام evidence و disposition؛
- revalidation بعد از ثبت نتیجه.

اما خود اجرای تحقیق لازم نیست داخل process خود prodpro یک LLM یا agent دیگر داشته باشد.

در معماری MCP، server ابزار را expose و اجرا می‌کند و نتیجه‌ی tool call به agent/client برمی‌گردد؛ agent سپس می‌تواند بر اساس همان result ابزار بعدی را صدا بزند. OpenAI هم MCP connection را به همین شکل توصیف می‌کند: ابزارها discover و call می‌شوند و result به agent برمی‌گردد. citeturn273962search1turn273962search9

پس در ChatGPT این flow طبیعی است:

prodpro tool result → من می‌بینم ENGINEERING_RESEARCH_REQUIRED → فوراً web/docs/repo/specialist tools را استفاده می‌کنم → نتیجه را به prodpro برمی‌گردانم → ادامه.

این از ساختن agent داخلی داخل prodpro ساده‌تر و host-agnostic‌تر است.

OpenAI همچنین صریحاً می‌گوید ChatGPT و Codex از server instructions یک MCP server در کنار tool metadata استفاده می‌کنند و این instructions برای sequenceهای مشترک بین ابزارها مناسب‌اند. بنابراین prodpro می‌تواند همین workflow را در server instructions خودش تعریف کند. citeturn273962search3

## کمینه‌ی تغییر در prodpro

احتمالاً حتی persisted field جدید هم لازم نداریم.

primitive فعلی Problem از قبل این‌ها را دارد:

- code
- message
- refs
- revision

و Matter هم authority_needed، body، targets، rationale و resolution را دارد.

پس candidate ساده این است که وقتی operation فعال به ENGINEERING Matter unresolved می‌رسد، prodpro چیزی از جنس ENGINEERING_RESEARCH_REQUIRED برگرداند و refs دقیق Matterها را بدهد.

مفهوم result:

«Matterهای X و Y برای این scope باز هستند. قبل از ادامه‌ی این scope، برای آن‌ها تحقیق authoritative انجام بده، evidence را ثبت کن، disposition را کامل کن و operation را دوباره اجرا کن.»

در کنار آن، hard gate داخل prodpro باقی می‌ماند: مدل حتی اگر instruction را نادیده گرفت، نمی‌تواند affected scope را به closure/readiness قوی‌تر ببرد.

پس reliability دو لایه دارد:

- guidance: مدل فوراً research را شروع کند؛
- enforcement: affected graph بدون resolution جلو نرود.

این دقیقاً deterministicتر از hookهای مبهم است.

## ارتباط با Shrimp و تبدیل نهایی graph به task

بله، این دو باید از یک مسیر مشترک استفاده کنند، نه دو سیستم جدا.

یک boundary واحد کافی است:

Product/graph state → executable work projection

دو trigger دارد:

### هنگام ساخت graph

ENGINEERING Matter → یک research work item فوری.

اگر Shrimp در host موجود است، همان Matter فوراً به یک Shrimp task trace-linked تبدیل می‌شود و اجرا می‌شود.

### بعد از کامل شدن purpose-bound scope

terminal graph scope → implementation tasks.

پس task projection engine یکی است. فقط source فرق می‌کند:

- Matter → research/resolution task
- terminal Product scope → implementation task(s)

Shrimp همچنان فقط task/status authority است. prodpro task-state جدیدی نگه نمی‌دارد.

برای correlation هم Matter ID یا graph source IDs کافی‌اند؛ فعلاً دلیل موجهی برای ساختن object جدید ResearchTask داخل prodpro نمی‌بینم.

## اگر Shrimp وجود نداشته باشد

این workflow نباید خراب شود.

در ChatGPT یا هر host دیگری که Shrimp ندارد:

ENGINEERING_RESEARCH_REQUIRED → مدل همان لحظه تحقیق را inline انجام می‌دهد → prodpro را update می‌کند → ادامه.

اگر Shrimp وجود دارد:

ENGINEERING_RESEARCH_REQUIRED → همان generic task projection → Shrimp task → execute now → research → prodpro disposition → task verification → ادامه.

بنابراین Shrimp optional execution persistence است، نه شرط correctness.

## Codex

برای Codex هم baseline باید همان باشد؛ یعنی رفتار اصلی همچنان از MCP tool result بیاید، نه از یک معماری جدا.

OpenAI برای Codex استفاده از MCP را مستقیم پشتیبانی می‌کند و برای استفاده‌ی reliable از MCP توصیه می‌کند guidance پایدار را در AGENTS.md قرار دهید. citeturn273962search0turn273962search12

پس در Codex فقط همین contract را reinforce می‌کنیم:

وقتی prodpro برای active graph scope یک ENGINEERING Matter unresolved برگرداند، فوراً آن را با تحقیق authoritative resolve کن، evidence/disposition را در prodpro ثبت کن و بعد همان operation را retry کن. آن Matter را pending رها نکن و در همان affected scope جلوتر نرو.

اگر acceptance test ثابت کرد همین MCP result + server instructions + AGENTS.md قابل اعتماد نیست، آن‌وقت hook یا host enforcement خاص را بررسی می‌کنیم. قبل از آن، ساختن hook/daemon/orchestrator اضافه توجیه ندارد.

## MCP Tasks extension

برای این مسئله هم فعلاً لازم نیست. MCP Tasks extension برای asynchronous lifecycle خود یک tools/call است؛ server می‌تواند task handle بدهد و client آن را poll/cancel کند. این با «Matter را به research model workflow و در صورت وجود به Shrimp تبدیل کن» یکی نیست و احتمالاً یک task-state اضافه کنار Shrimp ایجاد می‌کند. citeturn273962search2

## نتیجه‌ی فعلی

پس candidate نهایی این بحث بسیار ساده است:

- prodpro ابهام ENGINEERING را ثبت می‌کند؛
- همان موقع exact research obligation را در tool result به مدل برمی‌گرداند؛
- affected scope hard-block می‌شود؛
- مدل فوراً تحقیق می‌کند؛
- evidence/disposition ثبت می‌شود؛
- prodpro revalidate می‌کند؛
- graph ادامه پیدا می‌کند؛
- اگر Shrimp وجود دارد، همان obligation با همان task-projection path مشترک فوراً به research task تبدیل می‌شود؛
- همان task-projection path بعداً terminal graph را به implementation tasks تبدیل می‌کند.

بنابراین «research وسط graph» و «task generation بعد از graph» دو سیستم مستقل نیستند؛ یک projection mechanism با دو trigger هستند.

تنها چیزی که قبل از implementation باید با fixture واقعی ثابت کنیم این است که این contract در سه محیط ChatGPT، Codex و Developer به‌اندازه‌ی کافی reliable است. اگر PASS شد، هیچ orchestrator اضافه‌ای لازم نیست.

## سند

سند نهایی شد. اکنون شامل، به‌ترتیب، پیام اول شما، پاسخ اول من، پیام دوم شما، پاسخ دوم من، همین پیام شما و همین پاسخ است.

وضعیت سند به FINAL CONVERSATION/RESEARCH RECORD تغییر کرد، ولی عمداً هنوز implementation authority یا Product Profile authority نیست تا در مرحله‌ی بعد تصمیم‌های پذیرفته‌شده را جداگانه promote کنیم.

مسیر سند:

/root/developer-21.4-runtime-efficiency/research/TEMP_OWNER_BRANCHING_TYPED_GRAPH_REVIEW_2026-10-18.md


---

## Owner message — DDD / TypeScript typed-graph visualization request — verbatim capture

<pre>
الان این چیزیه که من میبینم این مشخصا اون چیزی که من میخوام نیست من چیزی شبیه این میخواستم :

در سطح بالا:
```
                         ┌──────────────┐
                         │   Customer   │
                         │ Business Data│
                         └──────┬───────┘
                                │
                     ┌──────────▼──────────┐
                     │   Knowledge Studio   │
                     └──────────┬───────────┘
                                │
             ┌──────────────────┼──────────────────┐
             │                  │                  │
       ┌─────▼─────┐      ┌─────▼─────┐      ┌────▼──────┐
       │   Coach   │      │Conversation│      │  Content  │
       │ Strategy  │      │  Engine    │      │  Studio   │
       └─────┬─────┘      └─────┬─────┘      └────┬──────┘
             │                  │                  │
             ▼                  │                  │
       Growth Plan              │                  │
             │                  │                  │
       ┌─────▼────────┐         │                  │
       │ Plan Compiler│         │                  │
       └─────┬────────┘         │                  │
             │                  │                  │
             └──────────┬───────┴──────────┬───────┘
                        │                  │
                  ┌─────▼─────┐      ┌────▼──────┐
                  │ Scheduler │      │ Booking   │
                  │Orchestrator│     │ Operations│
                  └─────┬─────┘      └────┬──────┘
                        │                  │
                        └─────────┬────────┘
                                  ▼
                            ┌───────────┐
                            │   Admin   │
                            │ Execution │
                            └─────┬─────┘
                                  │
                               Zernio
                                  │
                              Instagram

                    ┌─────────────────────┐
                    │ Measure / Attribution│
                    └─────────┬───────────┘
                              │
                              └────→ Coach
```

AI Runtime، policy، audit و human escalation لایه‌های cross-cutting هستند.



البته این متن از یک چت قدیمیه حالا ممکنه تو جور دیگه ای گراف رو تهیه کنی اما این نزدیک تره به چیزی که در تصویر فرستادم . ساختار رعایت شده و تمیزه نه درهم و نامشخص . حتی درخواستم برای اینکه هر نود مشخصا از روی رنگ مشخص باشه از چه نوعی از انواع نود ها هست رعایت نشده . نود ها باید در کادر لیبل داشته باشند من روی این تاکید کردم و اگر چیزی روی اون ها بازه یا نیاز به اقدام داره مشخصا من ببینم . مثلا چه وضعیتی داره و .. با توجه به چیزی که در سورس داریم . و امکاناتی که داریم .&#x20;

برای اینکه تفکیک و نمایش خیلی تمیز باشه لطفا به این مساله توجه کن : تایپ اسکریپت و مدل domain driven design رو در ذهنت داشته باش . اگر بخاهی همین حالا همین ساختار رو اگر بود تعیین وضعیت کنی با توجه به تایپ اسکریپت و مدل domain driven design هر نود و کل گراف رو چطور میدیدی ؟ مثلا چی اینجا کلاس هست ؟ کدام ها domain هستند ؟ اگر کد بود هرچیز در این گراف اگر میخواست type بشه چی بود ؟ تصور کن تایپ اسکریپت رو اعمال کنیم روی گراف و تصور کنیم این گراف layout کامل محصوله . چه چیزی کلاسه ؟ چه چیزی فانکشنه ؟ چه چیزی ابجکته ؟ چه چیزی انواع و تایپ های مختلف در تایپ اسکریپته ؟ چه مفاهیمی از domain driven design رو به هرکدوم نسبت میدی ؟ تصور کن کل این گراف مطابق ddd طراحی بشه توسط تو . هر محصول که ذیل prodpro توسعه داده میشه در چهارچوب ddd و تایپ اسکریپت خواهد بود . درست مثل اینکه این یک گراف typed هست . ارث بری ها و ... همه چیز مشخص باشه و مطابق ddd پیش بره . میتونی این دو رو با تحقیق و با رفرنس و شاهد معتبر قوی سنتز کنی ؟  و بگی اگر میخواست اینطور باشه چطور بود و یه پیش نمایش به من نشون بدی ؟ نیاز به تحقیق دقیق و حساب شده داره نمیخوام باز کار ناقص باشه . میخوام به اندازه کافی براش استدلال کنی و تصور کنی اگر این ayout یک codebase بود هرچیزی چه جایگاهی میداشت ؟ چطور این رو بکنیم گراف ؟ با کمترین effort . لطفا انجام بده .
</pre>

## Assistant response that was not visible in the chat UI — verbatim capture

بررسی دقیق‌تر به یک نتیجه‌ی مهم رسید: برای چیزی که می‌خواهید، **DDD و TypeScript نباید با هم قاطی شوند؛ باید دو محور مستقل روی یک graph واحد باشند**.

DDD می‌گوید «این چیز در مدل کسب‌وکار چه نقشی دارد؟»؛ TypeScript می‌گوید «شکل/contract این چیز چیست و با چه چیزهایی سازگار است؟». اگر این دو را یکی کنیم، خیلی زود به این خطای رایج می‌رسیم که مثلاً هر Bounded Context را `class` فرض کنیم یا هر Entity را table بدانیم. این درست نیست. DDD خودش تأکید می‌کند مدل‌های بزرگ باید به Bounded Contextهای مستقل با زبان و مدل داخلی خود تقسیم شوند؛ Entity، Aggregate، Value Object، Domain Service و Domain Event داخل آن contextها معنا پیدا می‌کنند.

## مدل پیشنهادی از بالا

اگر بخواهم graph شما را مثل یک codebase typed ببینم، ساختار ذهنی درست این است:

```text
Product
└── Subdomain / Bounded Context
    ├── Module
    │   ├── Aggregate Root
    │   │   ├── Entity
    │   │   ├── Value Object
    │   │   └── Domain Event
    │   ├── Domain Service
    │   └── Application Service / Use Case
    │
    ├── Interface / Port
    │   ├── API operation
    │   ├── DTO / schema
    │   └── field/property
    │
    └── Persistence projection
        ├── table / collection
        └── field/property
```

و روی همین graph، یک لایه‌ی implementation/source projection داریم:

```text
Domain concept
   ↕
TypeScript type/interface/class/function
   ↕
OpenAPI / JSON Schema
   ↕
DB table/collection/field
```

این دقیقاً با TypeScript جور است، چون TypeScript اساساً **structural type system** است: compatibility بر اساس shape/memberها سنجیده می‌شود، نه صرفاً نام class. Interfaceها contract هستند، classها رفتار/runtime representation دارند، unionها variantها را مدل می‌کنند و narrowing می‌تواند variantهای ناسازگار را حذف کند.

### نکته‌ی کلیدی

من **TypeScript را اینجا زبان backend فرض نمی‌کنم**. در newOne شما backend Rust می‌خواستید. TypeScript اینجا برای من یک **type-system metaphor / compatibility model** است، نه الزام زبان پیاده‌سازی.

# اگر همین Vitreum draft را DDD/Typed ببینیم

این classification هنوز proposal است، نه Product truth؛ چون draft قدیمی است و باید بعداً با معنای فعلی Vitreum reconcile شود.

| چیزی که در draft دارید | نقش DDD محتمل | معادل TypeScript ذهنی | نمایش گرافیکی |
|---|---|---|---|
| **Vitreum** | Product / Domain boundary | package/root graph | container اصلی |
| **Knowledge Studio** | احتمالاً Bounded Context | module/package boundary | container رنگی بزرگ |
| **Coach Strategy** | اگر model/state مستقل دارد: Bounded Context؛ اگر فقط الگوریتم business است: Domain Service | module یا service contract | container یا service node |
| **Growth Plan** | Aggregate Root یا Entity با invariants | `class GrowthPlan` یا typed domain object | aggregate card قابل expand |
| **Plan Compiler** | اگر business rule تبدیل plan→execution است: Domain Service | `(plan) => ExecutionPlan` | service/function node |
| **Conversation Engine** | Bounded Context | module/context | container |
| **Content Studio** | Bounded Context | module/context | container |
| **Scheduler Orchestrator** | Application Service / orchestration | application function/service | use-case node |
| **Booking Operations** | Application Service یا context مستقل اگر model/rules خودش را دارد | port/service | service/context node |
| **Admin Execution** | Bounded Context یا application layer context | module | container |
| **Measure / Attribution** | اگر model و language مستقل دارد: Bounded Context | module + domain types | container |
| **Zernio / Instagram** | External System | external adapter target | external-system node |
| **AI Runtime / Policy / Audit / Human escalation** | cross-cutting platform/policy concern؛ لزوماً DDD Entity/Service نیست | infrastructure/cross-cutting contract | rail/overlay جدا |

مرز Bounded Context نباید از روی اسم یا deployment حدس زده شود. DDD می‌گوید bounded context جایی است که یک model و ubiquitous language منسجم صدق می‌کند؛ همان مفهوم می‌تواند در دو context shape متفاوت داشته باشد.

مثلاً اگر `Customer` در Coach فقط `id + growthGoals` لازم دارد ولی در Admin `billing + permissions + profile` لازم است، **نباید یک mega-Customer universal بسازیم**. DDD صریحاً می‌گوید همان real-world entity می‌تواند در contextهای مختلف مدل متفاوتی داشته باشد.

# چه چیزی واقعاً «class» است؟

این سؤال خیلی مهم است چون اگر همه‌چیز را class کنیم، graph دوباره خراب می‌شود.

### در این مدل، class یک **implementation representation** است، نه category بالادستی DDD

یک Aggregate Root یا Entity ممکن است در TypeScript به `class` تبدیل شود چون identity + behavior + invariants دارد.

ولی:

```text
Bounded Context ≠ class
Module ≠ class
Domain Event ≠ necessarily class
Value Object ≠ necessarily class
Interface/API ≠ class
```

مثلاً:

```ts
class GrowthPlan {
  readonly id: GrowthPlanId;
  addGoal(goal: GrowthGoal): void;
  compile(): ExecutionPlan;
}
```

می‌تواند Aggregate Root باشد.

اما:

```ts
type GrowthPlanStatus = "draft" | "active" | "paused";
```

یک union/literal type است، نه Entity.

و:

```ts
interface InstagramPort {
  publishStory(input: StoryDraft): Promise<PublicationRef>;
}
```

یک contract/port است، نه Domain Entity.

TypeScript خودش union/discriminated union را برای variantهای محدود و narrowing تعریف می‌کند. این دقیقاً برای state/decision variantها بسیار مفید است.

# DDD tactical types که واقعاً ارزش دارند

اگر این جهت را انتخاب کنیم، به‌جای ده‌ها نوع دلخواه، candidateهای جدی فقط این‌ها هستند:

| DDD role | معنای دقیق |
|---|---|
| **Bounded Context** | مرز model + language |
| **Aggregate** | clusterای که consistency/invariants را به‌عنوان یک واحد حفظ می‌کند |
| **Aggregate Root** | تنها entry point بیرونی aggregate |
| **Entity** | object با identity پایدار |
| **Value Object** | object بدون conceptual identity؛ value/attributes مهم‌اند |
| **Domain Service** | business behavior که طبیعی داخل Entity/VO جا نمی‌شود |
| **Application Service** | orchestration use case؛ business logic خودش ندارد |
| **Domain Event** | رخداد معنی‌دار business/domain |
| **Repository** | interface دسترسی/persistence aggregate |
| **Module** | grouping مفهومی داخل context |

اما این‌ها را فعلاً به catalog اضافه نمی‌کنم.

prodpro فعلی Terms نزدیک دارد:

`Product`, `Capability`, `Function`, `Requirement`, `Criterion`, `Decision`, `Interface`, `Information`, `State`, `Scenario`, `Design`, `VerificationPlan`, `HttpOperation`.

پس قبل از افزودن هر DDD Term باید ablation کنیم:

> آیا `Function/Capability/Concept/Design` همین responsibility را بدون ambiguity پوشش می‌دهد یا نه؟

اگر نه، آن Term جدید باید مثل هر semantic addition دیگری با reference + reason + necessity review وارد شود.

# آن چیزی که الآن در UI اشتباه است

کد فعلی `GraphPanel.svelte` را دوباره خواندم. همه‌ی Nodeها عملاً این‌اند:

```text
shape = round-rectangle
same background color
same visual grammar
Bezier edges
```

و label فقط این ترکیب است:

```text
name
types
Attention: N
```

پس چیزی که شما می‌بینید دقیقاً نتیجه‌ی renderer است، نه محدودیت graph.

حتی کامنت UI فعلی می‌گوید:

> position, layout and color add no meaning

در حالی‌که خواست شما برعکس است:

> **shape + color + label باید semantic type را سریع نشان دهند.**

این یک تغییر Product/UI intent واقعی است.

# پیشنهادم برای نمایش: یک graph، چند projection typed

اگر همه‌ی Requirement، Source، Criterion، API field، DB field، Decision و Domain object را هم‌زمان روی یک canvas بریزیم، هر layoutی دوباره شلوغ می‌شود.

راه صحیح به‌نظر من شبیه IDE است:

```text
Product
  ↓ expand
Bounded Contexts
  ↓ expand
Aggregates / Services / Events
  ↓ expand
Entities / Value Objects
  ↓ expand
Fields / Operations / Contracts
  ↓ expand
DB / API / Code projections
```

همه در **یک canonical graph** هستند؛ فقط view depth عوض می‌شود.

### Viewهای مشتق‌شده، نه truth جدا

**Domain Map**  
فقط Bounded Contextها + Context Map relationها.

**Context View**  
Aggregateها، Services، Events و Interfaces.

**Aggregate/Data View**  
Entity، Value Object، fieldها، invariants.

**Behavior / Flow View**  
Application Services، Functions، Decisions، Events، external calls.

**Contract View**  
API operation → schema → fields → DB/code mappings.

**Trace View**  
Requirement → Decision → Design → implementation artifact → verification/evidence.

این دقیقاً مشکل تصویر فعلی را حل می‌کند: Requirementها دیگر در top-level architecture view کنار Product/Capabilityها قرار نمی‌گیرند و hierarchy را شلوغ نمی‌کنند، ولی حذف هم نمی‌شوند.

# visual grammar پیشنهادی

من semantic type را با **سه سیگنال هم‌زمان** نشان می‌دهم، نه فقط رنگ:

| Type | شکل | رنگ خانواده | label |
|---|---|---|---|
| Bounded Context | container با header | آبی تیره | `BC · Coach` |
| Aggregate | card/container | سبز/teal | `AGG · GrowthPlan` |
| Entity | rectangle | بنفش | `ENTITY · Campaign` |
| Value Object | capsule | بنفش روشن | `VO · TimeWindow` |
| Domain Service | hex/rounded service | نارنجی | `DOMAIN SERVICE · PlanCompiler` |
| Application Service | rounded action | آبی | `USE CASE · SchedulePlan` |
| Domain Event | event/tag shape | زرد | `EVENT · PlanActivated` |
| Interface/Port | outlined card | cyan | `PORT · InstagramPublishing` |
| Decision | diamond | amber | سؤال/choice |
| External System | grey external card | خاکستری | `EXT · Instagram` |
| Requirement/Criterion | annotation/badge، نه معماری اصلی | neutral | expandable |
| DB/API/Type | table-style expandable card | distinct technical palette | field rows |

هر Node علاوه بر type باید **وضعیت** و **attention** را هم جدا نشان دهد:

```text
┌────────────────────────────┐
│ AGG · GrowthPlan           │
│ Active model               │
│                            │
│ ● 2 blockers   ◉ 1 review │
│ ▾ 6 members                │
└────────────────────────────┘
```

رنگ type با رنگ status قاطی نمی‌شود. مثلاً border/stripe type را نشان دهد و badge status/attention را.

# field-level graph دقیقاً چطور می‌شود؟

یک Entity/DTO/Table باید expand شود و **تمام fieldهای واقعی** را نشان دهد:

```text
┌──────────────────────────────────┐
│ ENTITY · Customer                │
├──────────────────────────────────┤
│ id            CustomerId         │
│ instagramId   InstagramId?       │
│ status        CustomerStatus     │
│ timezone      Timezone           │
└──────────────────────────────────┘
```

API:

```text
┌──────────────────────────────────┐
│ API · POST /customers            │
├──────────────────────────────────┤
│ request                          │
│   instagramId : InstagramId      │
│   timezone    : Timezone         │
│ response                         │
│   id          : CustomerId       │
│   status      : CustomerStatus   │
└──────────────────────────────────┘
```

DB:

```text
┌──────────────────────────────────┐
│ DB · customers                   │
├──────────────────────────────────┤
│ id           uuid       PK       │
│ instagram_id text       nullable │
│ status       text       NOT NULL │
│ timezone     text       NOT NULL │
└──────────────────────────────────┘
```

و traceها:

```text
Customer.id
   ↓ implemented-as
POST /customers.response.id
   ↓ persisted-as
customers.id
```

این همان چیزی است که TypeScript-style graph را واقعی می‌کند.

# inheritance را چطور ببینیم؟

اینجا هم باید محتاط باشیم.

TypeScript کلاس‌ها را عمدتاً structural مقایسه می‌کند؛ explicit inheritance تنها راه compatibility نیست.

در DDD هم inheritance معمولاً هسته‌ی طراحی نیست؛ boundaries، composition، aggregates و contracts مهم‌ترند.

پس graph باید distinction داشته باشد:

```text
extends            → nominal/code inheritance
implements         → contract conformance
structurallyFits   → structural compatibility result
contains           → DDD containment
references         → domain relation
dependsOn          → dependency
mapsTo             → representation mapping
```

ولی این relation nameها را **هنوز schema proposal نمی‌کنم**؛ فقط vocabulary conceptual برای تحقیق بعدی‌اند.

# درباره‌ی layout: چرا current Cytoscape کافی نیست؟

Cytoscape برای generic graph inspection خوب است، ولی چیزی که شما می‌خواهید **semantic diagram renderer** است.

ELK Layered دقیقاً چیزهایی را پشتیبانی می‌کند که در تصاویر شما مهم‌اند:

- layered directed layout؛
- orthogonal routing؛
- ports؛
- edge labels؛
- compound/hierarchical nodes؛
- cross-hierarchy edges؛
- کاهش crossingها.

خود ELK renderer نیست؛ position و route می‌دهد. بنابراین می‌توانیم Svelte/SVG/HTML semantic cards خودمان را render کنیم، ولی layout deterministic و تمیز را ELK محاسبه کند.

از نظر **کمترین effort**، candidate جدی من این است:

```text
canonical prodpro graph
        ↓
typed view projection
        ↓
ELK layout
        ↓
SVG/HTML semantic renderer
```

به‌جای اینکه Cytoscape را مجبور کنیم class diagram + flowchart + DDD context map + database diagram همه را با یک generic node style انجام دهد.

# پیش‌نمایش متنی Vitreum با این مدل

این هنوز **illustrative preview** است، نه reconstruction نهایی Product:

```text
┌──────────────────────────────────── VITREUM PRODUCT ────────────────────────────────────┐
│                                                                                         │
│  ┌──────────── KNOWLEDGE STUDIO · BOUNDED CONTEXT ────────────┐                        │
│  │  AGG BusinessProfile                                       │                        │
│  │    ▸ fields                                                 │                        │
│  │                                                             │                        │
│  │  EVENT KnowledgeUpdated ─────────────────────────────┐      │                        │
│  └──────────────────────────────────────────────────────┼──────┘                        │
│                                                         │                               │
│     ┌──────── COACH · BOUNDED CONTEXT ───────┐          │                               │
│     │ AGG GrowthPlan                         │          │                               │
│     │  ├─ ENTITY Goal                        │          │                               │
│     │  └─ VO TimeWindow                      │          │                               │
│     │                                        │          │                               │
│     │ DOMAIN SERVICE PlanCompiler            │◄─────────┘                               │
│     │      ● 1 research blocker              │                                          │
│     └───────────────┬────────────────────────┘                                          │
│                     │ emits ExecutionPlan                                                │
│                     ▼                                                                    │
│        ┌──── EXECUTION · BOUNDED CONTEXT ──────────────────────────┐                    │
│        │ USE CASE SchedulerOrchestrator                             │                    │
│        │        │                                                    │                    │
│        │        ├────────────→ PORT BookingOperations                │                    │
│        │        └────────────→ PORT InstagramPublishing              │                    │
│        └───────────────────────────────┬─────────────────────────────┘                    │
│                                        │                                                  │
│                           ┌────────────▼────────────┐                                     │
│                           │ EXT · Zernio           │                                     │
│                           │ EXT · Instagram        │                                     │
│                           └─────────────────────────┘                                     │
│                                                                                         │
│     ┌──── CONTENT STUDIO · BC ────┐       ┌──── MEASURE / ATTRIBUTION · BC ─────┐       │
│     │ AGG ContentPlan             │       │ EVENT OutcomeMeasured               │       │
│     │ USE CASE GenerateStory      │       │ ───────────────────────────────→ Coach│       │
│     └─────────────────────────────┘       └──────────────────────────────────────┘       │
│                                                                                         │
├──────────────── CROSS-CUTTING: AI RUNTIME · POLICY · AUDIT · HUMAN ESCALATION ──────────┤
└─────────────────────────────────────────────────────────────────────────────────────────┘
```

این به چیزی که در تصاویر فرستادید خیلی نزدیک‌تر است: **containers مشخص، flow خوانا، type معلوم، status/attention روی خود node، expand به جزئیات**.

# نتیجه‌ی پژوهش

به‌نظر من جهت درست این نیست که «current graph را فقط زیباتر کنیم». باید **visual grammar آن با semantic typing یکسان شود**.

چیزی که می‌خواهم در مرحله‌ی بعد ثابت کنیم این است:

> **یک canonical typed Product graph، با DDD برای semantic role و TypeScript-style contracts برای shape/compatibility، و چند view مشتق‌شده که با expand/collapse از Product → Context → Aggregate → Field پایین می‌روند.**

این برخلاف current UI است که تقریباً همه‌ی Nodeها را یک rounded rectangle هم‌سطح می‌بیند.

و مهم‌تر: این تغییر می‌تواند با effort نسبتاً محدود شروع شود چون prodpro از قبل `Term/kinds`, hierarchy, relations, views و source tracing دارد. بخش اصلی کار احتمالاً **semantic view model + renderer/layout** است؛ نه بازنویسی graph store.

من یک mockup تصویری هم بر اساس همین synthesis ساختم تا دقیقاً تفاوت «generic graph فعلی» با «typed DDD diagram» دیده شود.

## Generated image record

Generated visual preview from this turn:
- Conversation file id: `file_00000000040c81f595bbf94b7c10829a`
- Runtime/sandbox path: `/mnt/data/wide_clean_infographic_diagram_screenshot_on_a_whi.png`
- Note: this preview is illustrative only and was explicitly criticized in the next owner turn for insufficient tree/containment clarity; it is preserved here as part of the conversation record.


---

# FINAL DECISION REGISTER — chronological reconciliation of the conversation

Status: **DECISION/RESEARCH REGISTER — implementation requires the tasks listed below and the existing Product/Profile authority rules.**

This section reconciles, in chronological order, the distinct subjects raised through the owner messages, the assistant investigations, the completed Shrimp studies, the later live Vitreum UI audit, and the current implementation-plan evidence.

The status vocabulary is:

- **RESOLVED** — the design/behavior decision is sufficiently supported; no new research is required before implementation.
- **IMPLEMENTATION-READY** — research/decision is complete; only implementation/qualification remains.
- **NEEDS BOUNDED RESEARCH** — the desired behavior is clear but one technical/authority question still lacks sufficient evidence.
- **REJECTED** — explicitly not part of the baseline unless new evidence changes the decision.
- **DEFERRED/CONDITIONAL** — not justified now; revisit only if an acceptance test demonstrates need.
- **SUPERSEDED** — an earlier proposal was replaced by a later, simpler conclusion.

## D01 — Owner-bound vs engineering-bound ambiguity routing

Chronology:
1. Owner asked when prodpro should ask the owner and how alternatives are produced.
2. Current Matter model was inspected: `authority_needed`, `options[]`, source-backed option discovery and resolution are already represented.
3. Owner clarified that engineering/research ambiguity must not be handed back to the owner.
4. Later discussion simplified the rule further: when active graph work encounters research-bound ambiguity, research should begin immediately.

Decision:
- **RESOLVED.**
- OWNER ambiguity is only Product meaning/choice that cannot be established from engineering evidence.
- ENGINEERING ambiguity is not an owner question and must enter research/evidence resolution.
- The model may not create multiple choices merely because it is uncertain.
- Evidence-backed options remain valid only when bounded discovery finds real alternatives.

Further research:
- None for the semantic routing rule itself.
- Cross-host reliability of the *immediate research transition* is handled separately in D04.

## D02 — Local blocking and deterministic continuation

Chronology:
1. Initial answer stated an unresolved Matter blocks only affected dependency scope, not the whole graph.
2. Owner required this behavior to be deterministic and predefined.
3. Owner then clarified that on the actively explored branch, research-bound ambiguity should cause immediate resolution before continuing deeper.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- Unresolved material work blocks only the affected current scope/dependents.
- Unrelated graph work need not stop.
- On an active path, an admitted ENGINEERING ambiguity is not merely a passive blocker; it transitions to the research-resolution workflow.
- After evidence/disposition, prodpro revalidates and the same graph work continues.

Further research:
- No research on scope-blocking semantics.
- D04 must qualify the cross-host transition behavior.

## D03 — Options, parallel scenario graphs, and conflict-aware choices

Chronology:
1. Owner proposed showing alternative scenarios and making later choices invalid when they conflict with earlier accepted decisions.
2. Current Proposal/Preview/currentness machinery was inspected.
3. Assistant initially proposed Option → Proposal → parallel Preview graphs.
4. Owner explicitly rejected unnecessary complexity unless current behavior proved insufficient.
5. Later answer simplified the baseline to current owner reply → explicit reconciliation/Proposal/Preview.

Decision:
- **Parallel persistent scenario graphs are REJECTED as baseline.**
- Current option/reply/proposal/preview separation is retained.
- Alternatives must be evaluated against the **current accepted revision**.
- A choice may be disabled only when the conflict is deterministically supported by represented constraints/rules/evidence.
- Unsupported prose inference may not eliminate an option.

Further research:
- **DEFERRED/CONDITIONAL.**
- Generic constraint-aware option narrowing is only revisited if a real fixture proves current option + effect + tradeoff + proposal preview inadequate.
- No task is created now for a scenario engine.

## D04 — Immediate ENGINEERING research loop across ChatGPT, Codex and Developer

Chronology:
1. Two live Vitreum ENGINEERING Matters were found unresolved and passive.
2. Owner objected that engineering work must not be left open without action.
3. Initial reconciliation proposal considered host/agent loop + Shrimp.
4. Owner simplified the requirement: active graph work → research ambiguity → research immediately → record evidence → continue.
5. Current MCP/OpenAI evidence established that prodpro need not embed its own LLM/agent; tool results/server instructions can direct the calling model.
6. Current evidence also establishes that MCP alone cannot prove every arbitrary host will follow instructions.

Decision:
- Desired architecture is **RESOLVED**:
  - prodpro owns detection, exact Matter/target/revision, hard affected-scope gate, evidence/disposition requirement and revalidation;
  - the host model owns execution of research with available research tools;
  - prodpro must not become a persistent task executor or internal agent.
- The minimal candidate signal is an exact structured response such as `ENGINEERING_RESEARCH_REQUIRED` with Matter refs and required next steps.
- Shrimp is optional execution persistence when available; absence of Shrimp must not break correctness.

Further research:
- **NEEDS BOUNDED RESEARCH / QUALIFICATION.**
- Must prove whether `tool result + server instructions + host guidance + hard scope gate` reliably produces immediate research in:
  - ChatGPT;
  - Codex CLI;
  - Developer.
- Only if that fails may a stronger host-specific enforcement seam be justified.
- Do not add hook/daemon/orchestrator before this qualification.

## D05 — One graph, purpose-bound completeness, Admin-first delivery

Chronology:
1. Owner clarified that Vitreum remains one evolving graph.
2. A near-term objective may require deep Admin plus only the minimum Coach/Content responsibilities required for functional Admin.
3. Earlier concern that this might need separate Products/Feature sets/phases was researched.
4. Completed top-down study and final minimal plan proved current purpose-bound routing/refinement can span subjects from multiple branches at unequal depth.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- One canonical Product graph only.
- No second Product for Admin/Coach/Content.
- No persisted Phase/ReleaseSlice/FeatureSet just to represent delivery focus.
- A purpose may include Admin + selected Coach + selected Content responsibilities while unrelated sibling work remains open.
- Subtree/purpose terminality can support implementation projection independently.
- Existing whole-root `publish` remains root-only; task/implementation readiness must not be confused with whole-Product publication.

Further research:
- None for the architecture.
- Synthetic acceptance fixture still required to prove the exact cross-branch Vitreum behavior.

## D06 — Product graph → executable Shrimp task DAG

Chronology:
1. Owner rejected node=task and asked whether Feature could anchor tasks/subtasks.
2. Multiple completed Shrimp research tasks studied WBS, requirement allocation, product realization, integration, verification and task dependencies.
3. Corrective top-down study removed the redundant post-terminal "is Product complete?" enrichment pass.
4. Final minimal implementation plan defines the projection workflow.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- Product graph remains Product truth.
- Shrimp remains sole persistent task/status authority.
- Node != task; hierarchy != dependency.
- Task anchors are lowest coherent purpose-terminal realization scopes; often Function, sometimes narrow Capability.
- No Feature Type is required unless future evidence proves Function/Capability insufficient.
- Codebase topology determines executable partitioning after Product meaning is terminal.
- Integration, enabling and verification work are separate when required.
- Existing Shrimp fields are sufficient; no Shrimp schema change is currently justified.
- Graph revision reopens/reprojects only affected work.

Further research:
- None on transformation method.
- Implementation/acceptance required.
- D04 determines how an **immediate research Matter** uses the same external work-projection convention before terminal Product implementation work.

## D07 — Standard MCP presence / planning-mode boundary

Chronology:
1. Earlier discussion considered integrating prodpro into Developer or a planning-mode attribute.
2. Completed MCP/OpenAI study proved there is no standard MCP "planning mode" attribute that universally forces use.
3. Final minimal plan establishes prodpro as an independent stdio MCP server usable by Codex/ChatGPT/Developer/other hosts.
4. Latest conversation further simplified the active-graph research workflow.

Decision:
- **RESOLVED.**
- No Developer-specific prodpro architecture.
- No universal always-on gate.
- prodpro remains a standard MCP server.
- Host/project instructions may steer Product-planning requests through prodpro.
- A host may expose an owner-controlled planning mode if useful, but that is host guidance/state, not Product truth and not an MCP universal guarantee.
- Ordinary diagnostics/inspection do not need to pass through prodpro merely because prodpro exists.

Further research:
- No general protocol research required.
- D04 qualification remains necessary for the specific immediate-research loop.

## D08 — Semantic necessity before adding Types/Relations/fields

Chronology:
1. Owner explicitly rejected arbitrary fields/attributes such as conventional timestamps/IDs without necessity/evidence.
2. Current runtime was inspected.
3. Final minimal plan found existing source/type/review constraints strong but insufficient to prove target-specific necessity/non-redundancy for every new semantic Term.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- New/changed semantic vocabulary must have target-specific necessity/non-redundancy review using existing primitives.
- Do not add convenience justification fields to every record.
- Product Profile fields remain governed only by `planning/PRODUCT_PROFILE_SCHEMA.md`.
- Source backing alone is not sufficient to justify a semantic addition.

Further research:
- None for the invariant.
- Any concrete new DDD/typed/field semantic item proposed by D10/D11 must separately satisfy this admission rule before implementation.

## D09 — Graph visualization interaction model

Chronology:
1. Owner rejected generic draggable graph behavior and supplied flow/diagram examples.
2. Owner later clarified the output must be visually clean, fixed, separable, and expandable.
3. Generated mockup was then criticized because containment/tree structure was still not explicit enough.
4. Current Cytoscape renderer was inspected and shown to render generic rounded nodes and generic edge layout.

Decision:
- **Desired interaction model is RESOLVED.**
- Owner does not edit topology by dragging nodes.
- Layout is deterministic/automatic.
- Pan/zoom is acceptable for inspection.
- Expand/collapse is required.
- **Containment/hierarchy is primary and must be visually unmistakable.**
- Flow/cross-context relations are overlaid without obscuring parent/child structure.
- Type, readiness/status and attention are independent visual channels.
- No persisted coordinates/layout state are justified.

Further research:
- **NEEDS BOUNDED TECHNICAL SPIKE.**
- Compare current Cytoscape capabilities versus ELK(or equivalent deterministic hierarchical layout) + Svelte/SVG/HTML semantic renderer.
- Must test nested/compound hierarchy, orthogonal routing, edge labels, expand/collapse, focus, accessibility/non-canvas equivalent path and field cards.
- Renderer choice is not yet final.

## D10 — DDD + TypeScript-style typed Product graph

Chronology:
1. Owner asked to imagine the entire Product layout as a typed codebase.
2. Requested DDD classification (Bounded Context, Aggregate, Entity, Value Object, services/events) plus TypeScript-style shape/contract/inheritance reasoning.
3. Initial synthesis separated DDD semantic role from TypeScript structural typing.
4. Mockup demonstrated candidate semantics but was explicitly non-final.

Decision:
- **Owner intent is clear; ontology design is NOT final.**
- DDD role and TypeScript-style contract/compatibility must be separate dimensions.
- Bounded Context must not be equated with class; Entity must not be equated with table.
- Class/interface/type/function are implementation/contract representations, not replacements for DDD semantics.
- Composition/boundaries/contracts take priority over gratuitous inheritance.
- Existing prodpro Terms must be reused wherever they already cover the responsibility.

Further research:
- **NEEDS BOUNDED AUTHORITATIVE RESEARCH.**
- Determine which DDD concepts are necessary and applicable as universal prodpro semantics versus view-only mappings.
- Map each candidate concept to existing prodpro Terms and prove any ontology delta by ablation.
- Define relation semantics and claim ceilings.
- Determine whether the owner's "TypeScript" requirement is a structural-type model for the graph, a code-language requirement, or both at each layer.
- No DDD/TypeScript Term may be added merely for conceptual neatness.

## D11 — Full field-level DB/API/code projection and traceability

Chronology:
1. Assistant initially suggested not copying entire DB/API schemas into prodpro.
2. Owner explicitly corrected this: every real field must be visible and traceable.
3. Later answer corrected the architecture: full display is required, but authoritative schema must not be manually duplicated.
4. Current runtime was found not to provide a generic source-derived DB/API/code field projection.

Decision:
- **Owner requirement is RESOLVED; architecture needs research.**
- Every real relevant field/property/member must be inspectable in the graph/view.
- Concrete representations keep their own identities.
- Shared semantic concepts/contracts provide traceability across DB/API/code.
- The authoritative implementation artifact remains source of truth.
- prodpro must not create a manually duplicated shadow schema.

Further research:
- **NEEDS BOUNDED AUTHORITATIVE RESEARCH.**
- Define source-derived adapters/projections for at least:
  - relational DB schema/migrations/introspection;
  - Mongo/document schema with explicit claim ceiling for observed vs declared fields;
  - OpenAPI/JSON Schema;
  - language/compiler type information where applicable.
- Define stable identities, mapping/compatibility semantics, missing/optional/nullability behavior and cross-boundary validation.
- Determine the minimum runtime/view representation without duplicating authority.

## D12 — Owner dashboard / Attention Center routing

Chronology:
1. Owner supplied screenshots and stated they could not understand what many items meant or what action to take.
2. Live UI source and Vitreum state were inspected.
3. Current implementation was found to misclassify some engineering findings as owner review and to inflate node counts through broad association.
4. Independent audit documented the defects in `research/PRODPRO_OWNER_UI_COMPREHENSION_AUDIT_2026-10-18.md`.

Decision:
- **RESOLVED / IMPLEMENTATION-READY for the identified defects.**
- Owner dashboard must project **operational responsibility**, not every raw canonical warning.
- Default categories must clearly distinguish:
  - owner action;
  - engineering/model work;
  - real result ready for review;
  - blocked/upstream dependency;
  - informational.
- `UNQUALIFIED Source` must not automatically mean `Received · review next`.
- Shared/raw findings must be grouped by root cause/work obligation and must not look like many independent owner tasks.
- If owner action is none, UI must explicitly say so.
- Raw findings stay available as advanced evidence.

Further research:
- No external research needed for these P0 semantic-routing defects.
- D04 may supply the exact "engineering research in progress/required" state shown in the UI.

## D13 — Concern coverage, Sources and Inspector authority/context

Chronology:
1. Owner asked what `Intent & outcomes`, Sources and generic inspector actions actually mean.
2. Live canonical state and action code were inspected.
3. Audit established that Concern definition and Product-specific applicability are being visually conflated, and method/project/external Sources are flattened.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- Concern UI must separate generic method definition from applicability/basis in the current Product.
- Comment on a current Concern targets that record in the current Product workspace/revision; it is not a global comment on NASA or all projects.
- Sources must be grouped/explained by authority/use:
  - Product/project evidence;
  - method/kernel;
  - external engineering standards/methods.
- Inspector must show record class, authority layer, project/global scope, and owner-relevant next action before advanced governance actions.
- Generic `Comment / question this element` is insufficient as default copy.

Further research:
- None required for the identified UX correction.

## D14 — Comprehension-level acceptance testing

Chronology:
1. Earlier baseline claimed 32 owner-UX scenarios PASS.
2. Real owner use still failed to answer basic meaning/action questions.
3. Audit showed prior acceptance was too structural/syntactic.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- Owner-facing acceptance must verify from rendered UI alone:
  1. What is this?
  2. Why is it shown?
  3. Is it Product-specific, method, or external authority?
  4. Does the owner need to act?
  5. If yes, what exact action?
  6. If no, who/what owns next action?
  7. What is blocked?
  8. What changes after the action?
  9. How does owner return to Product context?
- Passing accessibility/DOM reachability is necessary but not sufficient.

Further research:
- None. This is a verification requirement.

## D15 — Event timeline / Git correlation / history

Chronology:
1. Earlier owner requested exact historical graph snapshots and optional relation to source-code history.
2. Final minimal plan verified full immutable Product snapshots already exist.
3. It found one genuine history gap: events lack canonical server-owned time.
4. Git correlation can remain optional and external.

Decision:
- **RESOLVED / IMPLEMENTATION-READY.**
- Keep SQLite revision snapshots as authoritative Product history.
- Add only the already-justified server-owned `Event.recorded_at` field when implemented under the required schema/admission rules.
- Do not add per-node timestamps.
- Git Notes are optional for graph-revision ↔ code-commit correlation; no `git_commit` field is required in Product records.

Further research:
- None unless Git integration becomes mandatory rather than optional.

---

# Final disposition summary

## Fully resolved; no further research before implementation
- D01 ambiguity authority routing;
- D02 local deterministic blocking semantics;
- D05 one graph / purpose-bound Admin-first delivery;
- D06 Product graph → Shrimp task projection method;
- D07 standard MCP independence / no universal forced planning mode;
- D08 semantic necessity gate;
- D12 owner Attention/dashboard semantic-routing defects;
- D13 Concern/Source/Inspector context;
- D14 comprehension acceptance;
- D15 history/timestamp/Git policy.

## Resolved negative/deferred decisions
- D03 persistent parallel scenario graphs: **REJECTED**.
- Generic constraint-aware scenario narrowing: **DEFERRED** until a real inadequacy proves need.

## Still require bounded research/qualification
- D04 immediate ENGINEERING research loop across ChatGPT/Codex/Developer;
- D09 hierarchical semantic renderer/layout choice;
- D10 DDD + TypeScript-style semantic/type model;
- D11 full source-derived field-level projection.

## Implementation dependency rule

No implementation may promote a research candidate from D04/D09/D10/D11 into prodpro semantics merely because it is convenient.

Any schema/ontology/Product Profile delta discovered during these tasks must:
1. read `STUDY_PROTOCOL.md`;
2. read `planning/PRODUCT_PROFILE_SCHEMA.md`;
3. record exact authority, necessity, shape, reason and claim ceiling;
4. remain UNRESOLVED if evidence is insufficient;
5. run `python3 harness/product_profile_schema/validate.py --self-test` after any Product Profile schema change and require PASS.

## Task-system authority

- prodpro remains Product authority.
- Shrimp remains task/status authority.
- The Shrimp tasks created from this register are execution/research work only; they do not become Product truth.


# Shrimp task mapping created from this register

The following tasks were created in Shrimp with existing completed history preserved:

1. `4dd34d1a-148c-4802-a218-bc8138871be2` — **Qualify immediate ENGINEERING research loop across MCP hosts**
   - resolves: D04;
   - also qualifies the implementation boundary used by D02/D07/D12.

2. `04ac9dfd-5afd-4bcc-84cb-e1854c31abec` — **Research DDD and TypeScript-style typed Product graph semantics**
   - resolves: D10;
   - prerequisite for D11/D09 final design.

3. `4522c776-c3eb-4a5e-80bc-ec7360cd7161` — **Research authoritative full-field DB API code projection**
   - resolves: D11;
   - depends on D10 research.

4. `d230af62-ccf8-4fa4-8b08-8337ccfff678` — **Spike deterministic hierarchical semantic graph renderer**
   - resolves the remaining technical choice in D09;
   - depends on D10 research.

5. `d1890aa7-d7b0-4a4d-bc17-a9025eecdef6` — **Finalize owner dashboard and authority-context UX contract**
   - converts D12-D14 from audit findings into an implementation-ready contract;
   - depends on D04 qualification so engineering-work states are represented truthfully.

6. `1631b5b2-0969-4edb-9288-dc9a191d096f` — **Synthesize final prodpro implementation handoff and Shrimp implementation DAG**
   - depends on all five tasks above;
   - must reconcile every D01-D15 decision with the existing minimal evolution plan;
   - must produce the final implementation handoff and implementation task DAG without creating duplicate authorities.

Already-completed prior Shrimp research remains authoritative supporting evidence and was not duplicated:
- `8c9ba79e-9308-41a2-bd20-ebd45ba04975` selective prodpro governance boundary;
- `aa30eeaa-3c97-4ab5-abfb-e31565e30664` Product graph → task DAG;
- `a4496cbc-3fa6-4ebf-af18-6865ae065229` MCP/OpenAI planning-mode research;
- `dfe0c936-dc5d-49df-a604-20020b572c37` feature-oriented projection research;
- `4973a847-6724-4255-8c22-f34e77799705` purpose-bound/Admin-first corrective review.

No task was created for D03 parallel scenario graphs because the baseline was explicitly rejected; creating a task for a rejected feature would reintroduce unnecessary scope.

