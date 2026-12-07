use chrono::Utc;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::PmResult;
use crate::evolution::{
    BubbleSpaceSummary, ClarityRadar, DilemmaOption, PoolQuestionItem,
};

// ============================================================================
// Question Bank v2 (54 sharp Ukrainian questions) + «Цеглинки досвіду» (LEGO)
// ============================================================================

pub(crate) struct BuiltinAspectSeed {
    pub key: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    pub anchor_example: &'static str,
    pub color_hex: &'static str,
    pub sort_order: i32,
    pub questions: &'static [BuiltinQuestionSeed],
}

pub(crate) struct BuiltinQuestionSeed {
    pub question_key: &'static str,
    pub passport_label: &'static str,
    pub prompt: &'static str,
    pub placeholder: &'static str,
    pub tier: u8,
    pub sort_order: i32,
    pub topic_group: &'static str,
    pub followup_prompt: &'static str,
    pub min_words: u8,
}

/// Cross-aspect bonus card (6 Stress-Challenges + 3 Turn Questions + 3 Tech Skeleton = 12 cards).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeCard {
    pub card_key: String,
    /// `"stress"` | `"turn"` | `"tech"`
    pub scope: String,
    pub scope_title: String,
    pub passport_label: String,
    pub prompt: String,
    pub placeholder: String,
    pub followup_prompt: String,
    pub sort_order: i32,
    pub answer_text: String,
}

/// Live depth-challenger guidance computed inside `pm_core` (editable per question in SQLite).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepthHint {
    pub message: String,
    pub is_clear: bool,
}

/// Pre-built starter Dilemma brick for 1-click insertion into Dilemma Laboratory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrickDilemma {
    pub question: String,
    pub options: Vec<DilemmaOption>,
}

/// «Цеглинки досвіду» (LEGO bricks) tailored to an idea's active aspects so a solo creator
/// never stares at a blank sheet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceBricks {
    pub capabilities: Vec<String>,
    pub taboos: Vec<String>,
    pub steps: Vec<String>,
    pub dilemmas: Vec<BrickDilemma>,
}

struct BuiltinCardSeed {
    card_key: &'static str,
    scope: &'static str,
    passport_label: &'static str,
    prompt: &'static str,
    placeholder: &'static str,
    followup_prompt: &'static str,
    sort_order: i32,
}

struct BrickDilemmaSeed {
    question: &'static str,
    opt_a: (&'static str, &'static str, &'static str),
    opt_b: (&'static str, &'static str, &'static str),
}

struct AspectBricksSeed {
    aspect_key: &'static str,
    capabilities: &'static [&'static str],
    taboos: &'static [&'static str],
    steps: &'static [&'static str],
    dilemmas: &'static [BrickDilemmaSeed],
}

/// 7 Aspects × 6 Questions = 42 core + depth questions (100% compatible with existing v3/v4/v5 keys!).
pub(crate) const BUILTIN_ASPECTS: &[BuiltinAspectSeed] = &[
    BuiltinAspectSeed {
        key: "tool",
        title: "Інструмент",
        hint: "Відкрив, виконав конкретну дію за пів хвилини й закрив — фокус на швидкості, користі та мінімумі кліків.",
        anchor_example: "Їжа, Гроші, Щоденник",
        color_hex: "#D8B168",
        sort_order: 10,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "tool.goal",
                passport_label: "Головна задача",
                prompt: "Яку конкретну щоденну задачу чи біль вирішує цей інструмент у 3 рази легше?",
                placeholder: "Напр.: за 10 секунд записати витрату або прийом їжі без зайвих екранів...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Спробуй глибше: що саме тебе дратує у звичайному блокноті чи існуючих додатках, через що потрібна ця програма?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "tool.scenario",
                passport_label: "Сценарій (30 сек)",
                prompt: "Ти відкрив програму на 30 секунд — що саме натиснув і який результат побачив?",
                placeholder: "Відкрив → натиснув одну дію → одразу бачу підсумок дня...",
                tier: 1,
                sort_order: 20,
                topic_group: "core_loop",
                followup_prompt: "Додай конкретики: 1) що ти натиснув, 2) що ввів, 3) який саме результат побачив за ці 30 секунд?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "tool.io",
                passport_label: "Вхід і формат",
                prompt: "У якому вигляді ти закидаєш дані (текст, цифри, вибір, голос) і що на виході?",
                placeholder: "На вході — короткий запис; на виході — баланс, графік або готовий звіт...",
                tier: 2,
                sort_order: 30,
                topic_group: "data_unit",
                followup_prompt: "Уточни формат: це текст, голос, теги, числа чи файли — і як виглядає ідеальний результат на екрані?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "tool.instant_view",
                passport_label: "Миттєвий вихід",
                prompt: "Яку одну цифру, стан або картину ти хочеш бачити одразу після відкриття без кліків?",
                placeholder: "Залишок бюджету на сьогодні, серія днів або 3 найважливіші пункти...",
                tier: 2,
                sort_order: 35,
                topic_group: "retrieval",
                followup_prompt: "Назви один головний індикатор, який економить твій час у перші 2 секунди.",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "tool.rhythm",
                passport_label: "Ритм використання",
                prompt: "Коли саме й на якому пристрої рука тягнеться відкрити цей інструмент?",
                placeholder: "Щодня ввечері з ПК або на ходу за кілька секунд...",
                tier: 2,
                sort_order: 40,
                topic_group: "rhythm",
                followup_prompt: "У який конкретний момент дня й на якому пристрої ти відкриєш його найчастіше?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "tool.friction",
                passport_label: "Точка тертя",
                prompt: "Яка дрібна незручність змусить тебе закинути цей інструмент через тиждень?",
                placeholder: "Довгий старт, забагато обов’язкових полів або ручний ввід одного й того ж...",
                tier: 2,
                sort_order: 50,
                topic_group: "friction",
                followup_prompt: "Згадай попередній додаток, який ти закинув — яка саме дрібниця зламала звичку?",
                min_words: 5,
            },
        ],
    },
    BuiltinAspectSeed {
        key: "knowledge",
        title: "База знань",
        hint: "Накопичує, структурує та розвиває думки, позиції або артефакти в часі — фокус на основі й моделі знань.",
        anchor_example: "Xenor, Віра, Документи",
        color_hex: "#9C84E8",
        sort_order: 20,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "knowledge.position",
                passport_label: "Позиція / Що зберігає",
                prompt: "Який головний тип смислів, життєвих позицій або артефактів тут живе?",
                placeholder: "Напр.: моє бачення життєвих ситуацій, особисті принципи, документи або розбір Писання...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Чим це принципово відрізняється від простої стрічки нотаток за датами? Додай 1 ключову рису.",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "knowledge.foundation",
                passport_label: "Основа під записами",
                prompt: "На якій опорі чи структурі стоїть кожен запис (аргумент, принцип, джерело, гілки)?",
                placeholder: "Напр.: кожна позиція спирається на досвід/аргумент і може мати гілки в різних контекстах...",
                tier: 1,
                sort_order: 20,
                topic_group: "foundation",
                followup_prompt: "На чому саме стоїть запис (принцип, факт, досвід, джерело) і чи може одна тема мати кілька гілок?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "knowledge.unit",
                passport_label: "Атом знання",
                prompt: "Що є мінімальною одиницею запису і які 2–3 поля для неї справді обов’язкові?",
                placeholder: "Атом — ситуація/теза/документ; обов’язково лише суть + джерело/контекст...",
                tier: 2,
                sort_order: 30,
                topic_group: "data_unit",
                followup_prompt: "Назви мінімальну форму запису, яку не ліньки заповнити навіть втомленим увечері.",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "knowledge.search",
                passport_label: "Пошук серед 1 000",
                prompt: "Уяви, що записів уже 1 000 — як ти знайдеш потрібну думку через рік за 5 секунд?",
                placeholder: "Миттєвий повнотекстовий пошук, контекстні теги або зв’язок із темою...",
                tier: 2,
                sort_order: 35,
                topic_group: "retrieval",
                followup_prompt: "Що ти згадаєш першим через рік — одне слово, ситуацію, дату чи зв’язану тему?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "knowledge.growth",
                passport_label: "Еволюція в часі",
                prompt: "Коли твоя думка зміниться — старий погляд збережеться в історії чи перезапишеться?",
                placeholder: "Старі погляди не стираються, а зберігають історію переосмислення...",
                tier: 2,
                sort_order: 40,
                topic_group: "evolution",
                followup_prompt: "Опиши коротко: чи хочеш ти бачити, як твої погляди виросли порівняно з минулим роком?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "knowledge.longevity",
                passport_label: "Довговічність і приватність",
                prompt: "Як ти прочитаєш цю базу через 10 років і від кого вона має бути закрита?",
                placeholder: "Локальний SQLite + експорт у чистий Markdown; жодної хмари без шифрування...",
                tier: 2,
                sort_order: 50,
                topic_group: "safety",
                followup_prompt: "Якщо твоя програма колись перестане запускатись — у якому форматі ти відкриєш свої знання?",
                min_words: 5,
            },
        ],
    },
    BuiltinAspectSeed {
        key: "control",
        title: "Контроль",
        hint: "Пульт керування іншим пристроєм, ОС, сервісом чи залізом — фокус на каналах зв’язку, станах і запобіжниках.",
        anchor_example: "Зв’язок (GSM), пульт ПК/телефона",
        color_hex: "#58B8D8",
        sort_order: 30,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "control.target",
                passport_label: "Об’єкт і топ-3 команди",
                prompt: "Чим саме ти керуєш і які 3 команди мають працювати безвідмовно?",
                placeholder: "Напр.: GSM-шлюз або телефон — набрати контакт, прийняти дзвінок, надіслати повідомлення...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Назви 2–3 конкретні команди, які мають спрацьовувати безвідмовно навіть без ідеального інтернету.",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "control.channel",
                passport_label: "Канал і запобіжники",
                prompt: "Через який канал іде зв’язок і як захиститись від хибної або небезпечної команди?",
                placeholder: "Локальна мережа / USB / SSH; підтвердження критичних дій, таймаути...",
                tier: 1,
                sort_order: 20,
                topic_group: "safety",
                followup_prompt: "А якщо натиснеш не туди або прийде зайва команда — який запобіжник вбереже від біди?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "control.feedback",
                passport_label: "Зворотний зв’язок",
                prompt: "Як система підтверджує, що команда реально виконалась на іншому боці?",
                placeholder: "Зелений статус-відповідь, оновлення стану в реальному часі або звук/лог...",
                tier: 2,
                sort_order: 30,
                topic_group: "core_loop",
                followup_prompt: "Як ти відрізниш «команда пішла і спрацювала» від «команда зависла дорогою»?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "control.disconnect",
                passport_label: "Обрив зв’язку",
                prompt: "Що робить програма, якщо зв’язок зник посеред дії (черга, відкат, таймаут)?",
                placeholder: "Безпечний таймаут 5 сек, чіткий статус «офлайн», жодних повторних сліпих команд...",
                tier: 2,
                sort_order: 35,
                topic_group: "failure",
                followup_prompt: "Що НЕ має статись, якщо Wi-Fi чи USB мигне рівно на пів секунди?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "control.access",
                passport_label: "Автентифікація і доступ",
                prompt: "Як ти гарантуєш, що ніхто сторонній у мережі не перехопить пульт?",
                placeholder: "Прив’язка ключів по QR, шифрування каналу або робота лише по USB/localhost...",
                tier: 2,
                sort_order: 40,
                topic_group: "access",
                followup_prompt: "Як саме пристрої впізнають, що команда прийшла точно від тебе?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "control.override",
                passport_label: "Аварійний ручний обхід",
                prompt: "Як виконати те саме вручну, якщо твоя програма зависла чи не запустилась?",
                placeholder: "Прямий доступ до телефона/термінала без блокування заліза...",
                tier: 2,
                sort_order: 50,
                topic_group: "override",
                followup_prompt: "Переконайся, що пульт не замикає систему на себе у критичний момент.",
                min_words: 5,
            },
        ],
    },
    BuiltinAspectSeed {
        key: "automation",
        title: "Автоматизація",
        hint: "Виконує ланцюжок «тригер → дія → результат» за правилом чи розкладом — фокус на надійності та звітах.",
        anchor_example: "Бекапи, синхронізація, розклад",
        color_hex: "#E5A24C",
        sort_order: 40,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "automation.chain",
                passport_label: "Тригер → Дія → Результат",
                prompt: "Що запускає ланцюжок, які кроки він виконує і що дає на виході?",
                placeholder: "Щодня о 22:00 → зібрати бекапи баз → перевірити цілісність і зберегти копію...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Пропиши всі 3 ланки: 1) що запускає, 2) що робиться, 3) який готовий артефакт з’являється.",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "automation.failure",
                passport_label: "Обробка збоїв",
                prompt: "Як ти дізнаєшся про тихе падіння і чи безпечний повторний запуск?",
                placeholder: "Сповіщення при помилці, атомарний запис без битих файлів...",
                tier: 1,
                sort_order: 20,
                topic_group: "failure",
                followup_prompt: "Найгірше в автоматизації — коли вона мовчки не працює місяць. Як ти помітиш збій?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "automation.idempotency",
                passport_label: "Ідемпотентність",
                prompt: "Що станеться, якщо сценарій запуститься двічі поспіль на тих самих даних?",
                placeholder: "Дедуплікація по хешу/ID — жодних подвійних копій або повторних відправок...",
                tier: 2,
                sort_order: 30,
                topic_group: "safety",
                followup_prompt: "Чи безпечно натиснути «Запустити ще раз» без страху щось продублювати?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "automation.dry_run",
                passport_label: "Сухий прогін (Dry-run)",
                prompt: "Як перевірити, що саме зробить правило, не зіпсувавши живі дані?",
                placeholder: "Режим попереднього перегляду: показує список дій без змін на диску...",
                tier: 2,
                sort_order: 35,
                topic_group: "preview",
                followup_prompt: "Що має показати тестовий запуск, щоб ти спокійно ввімкнув це на реальних файлах?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "automation.override",
                passport_label: "Ручний перехват",
                prompt: "Як зупинити, поставити на паузу або запустити сценарій поза розкладом?",
                placeholder: "Одна кнопка запуску/паузи в треї або CLI-команда...",
                tier: 2,
                sort_order: 40,
                topic_group: "override",
                followup_prompt: "Як швидко ти зможеш вимкнути автоматику, якщо сьогодні нетиповий день?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "automation.audit_log",
                passport_label: "Журнал довіри",
                prompt: "Які 3 короткі рядки журналу покажуть, що все відпрацювало чисто?",
                placeholder: "Час запуску, скільки файлів/записів оброблено, статус ОК/Помилка...",
                tier: 2,
                sort_order: 50,
                topic_group: "retrieval",
                followup_prompt: "Без довгих простирадл логів — які 2–3 факти заспокоять тебе за секунду?",
                min_words: 5,
            },
        ],
    },
    BuiltinAspectSeed {
        key: "daemon",
        title: "Слухач (Демон)",
        hint: "Тихо висить у фоні, слухає події ОС, порти, сигнали чи датчики — фокус на лімітах ресурсів і режимі тиші.",
        anchor_example: "Фоновий GSM-слухач, watchdog",
        color_hex: "#4CC4A0",
        sort_order: 50,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "daemon.events",
                passport_label: "Що слухає у фоні",
                prompt: "Які події ОС, порти, сигнали чи датчики цей слухач моніторить у фоні?",
                placeholder: "Вхідні дзвінки/SMS, стан мережі, зміна файлів або буфер обміну...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Яка саме подія в ОС чи мережі є сигналом до дії, а що демон має ігнорувати?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "daemon.limits",
                passport_label: "Ліміти й режим тиші",
                prompt: "Бюджет CPU/RAM/батареї і правило: коли він мовчить, а коли має право покликати тебе?",
                placeholder: "До 20 МБ RAM, без активного опитування; тривога лише при реальній події...",
                tier: 1,
                sort_order: 20,
                topic_group: "limits",
                followup_prompt: "Коли цей слухач має право перебити тебе сповіщенням, а коли мусить мовчки писати в журнал?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "daemon.noise",
                passport_label: "Фільтр шуму",
                prompt: "Як відрізнити справжню важливу подію від хибних спрацювань і спаму?",
                placeholder: "Дебаунс подій, білий список джерел або поріг повторів...",
                tier: 2,
                sort_order: 30,
                topic_group: "data_unit",
                followup_prompt: "Що завадить демону засипати тебе 50 однаковими сповіщеннями за хвилину?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "daemon.lifecycle",
                passport_label: "Живучість і автозапуск",
                prompt: "Як він стартує разом із системою та автоматично піднімається після збою?",
                placeholder: "systemd user service із Restart=on-failure або автозапуск у Windows...",
                tier: 2,
                sort_order: 35,
                topic_group: "lifecycle",
                followup_prompt: "Чи підніметься він сам після перезавантаження ПК без твоєї участі?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "daemon.degrade",
                passport_label: "Деградація без ресурсу",
                prompt: "Як поводиться демон, якщо порт/пристрій відключили або ПК вийшов зі сну?",
                placeholder: "Спокійно чекає перепідключення з паузою, не вантажить процесор у циклі...",
                tier: 2,
                sort_order: 40,
                topic_group: "failure",
                followup_prompt: "Подумай про вихід ноутбука зі сну чи витягнутий USB — демон має це переживати м’яко.",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "daemon.health",
                passport_label: "Компактна діагностика",
                prompt: "Як за 10 секунд побачити, чи слухач живий і що він зловив за добу?",
                placeholder: "Іконка стану або коротка команда status із останніми 5 подіями...",
                tier: 2,
                sort_order: 50,
                topic_group: "retrieval",
                followup_prompt: "Який найпростіший спосіб переконатись, що демон справді працює прямо зараз?",
                min_words: 5,
            },
        ],
    },
    BuiltinAspectSeed {
        key: "agent",
        title: "Агент",
        hint: "Реагує на події та сам приймає рішення на основі контексту й цілей — фокус на повноваженнях і червоних лініях.",
        anchor_example: "Синевія, розумний сторож",
        color_hex: "#E86F9A",
        sort_order: 60,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "agent.mission",
                passport_label: "Ціль і роль агента",
                prompt: "Яку роль виконує агент і на які події чи запити він реагує?",
                placeholder: "Помічає патерни/події на пристрої та пропонує або виконує доречну дію...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Яку конкретну рутину чи рішення ти готовий довірити цьому агенту вже в першому витку?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "agent.boundaries",
                passport_label: "Повноваження і червоні лінії",
                prompt: "Що агент може робити сам, а що НІКОЛИ без твого явного кліку?",
                placeholder: "Може читати/сортувати сам; видалення, дзвінки й зовнішні відправки — тільки з дозволу...",
                tier: 1,
                sort_order: 20,
                topic_group: "autonomy",
                followup_prompt: "Проведи чітку червону лінію: яку дію агент НІКОЛИ не сміє виконати без твого дозволу?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "agent.context",
                passport_label: "Пам’ять і контекст",
                prompt: "На які твої дані, історію чи бази знань агент спирається перед рішенням?",
                placeholder: "Спирається на локальну пам’ять Xenor і стан поточних проєктів...",
                tier: 2,
                sort_order: 30,
                topic_group: "foundation",
                followup_prompt: "Уточни, які саме джерела даних агент має право читати для якісного контексту.",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "agent.explain",
                passport_label: "Прозорість рішення",
                prompt: "Як агент коротко пояснює, ЧОМУ він запропонував або зробив саме це?",
                placeholder: "1–2 рядки причини + посилання на подію чи правило, без «чорної скриньки»...",
                tier: 2,
                sort_order: 35,
                topic_group: "explainability",
                followup_prompt: "Якщо агент зробить неочікувану пропозицію — як ти за 3 секунди зрозумієш його логіку?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "agent.undo",
                passport_label: "Відкат помилки",
                prompt: "Як однією дією скасувати те, що агент зробив не так?",
                placeholder: "Журнал дій із кнопкою «Відкотити» або робота спершу через чернетку...",
                tier: 2,
                sort_order: 40,
                topic_group: "safety",
                followup_prompt: "Навіть найкращий агент помиляється — як зробити кожну його дію безпечно зворотною?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "agent.learning",
                passport_label: "Навчання на правках",
                prompt: "Як агент запам’ятовує твоє «більше так не роби» або «ось так краще»?",
                placeholder: "Зберігає коротке правило-уподобання в локальну базу без перенавчання моделі...",
                tier: 2,
                sort_order: 50,
                topic_group: "evolution",
                followup_prompt: "Як зафіксувати твою корекцію так, щоб не повторювати її агенту вдруге?",
                min_words: 5,
            },
        ],
    },
    BuiltinAspectSeed {
        key: "ecosystem",
        title: "Екосистема",
        hint: "Об’єднує кілька незалежних ідей у спільне середовище — фокус на великій меті, спільній пам’яті й правилах.",
        anchor_example: "Життя",
        color_hex: "#6ED48A",
        sort_order: 70,
        questions: &[
            BuiltinQuestionSeed {
                question_key: "ecosystem.vision",
                passport_label: "Велика мета",
                prompt: "Яке бачення об’єднує модулі в один цілісний організм?",
                placeholder: "Напр.: єдиний особистий помічник «Життя», що тримає Думку, Ідею, Гроші, Віру, Xenor...",
                tier: 1,
                sort_order: 10,
                topic_group: "purpose",
                followup_prompt: "Що реально зміниться у твоєму житті, коли модулі працюватимуть разом, а не поодинці?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "ecosystem.parts",
                passport_label: "Складові й спільний фундамент",
                prompt: "Які модулі входять і що в них спільне (профіль, пам’ять, стиль, пошук)?",
                placeholder: "Спільний профіль, чисті Rust-ядра без GUI-залежностей, єдина філософія local-first...",
                tier: 1,
                sort_order: 20,
                topic_group: "foundation",
                followup_prompt: "Що точно має бути спільним між модулями, а що лишається ізольованим усередині кожного?",
                min_words: 6,
            },
            BuiltinQuestionSeed {
                question_key: "ecosystem.sovereignty",
                passport_label: "Незалежність частин",
                prompt: "Чи працює кожен модуль окремо, якщо решту модулів вимкнено або ще не написано?",
                placeholder: "Кожен модуль самодостатній як окремий крейт і додаток із власною БД...",
                tier: 2,
                sort_order: 30,
                topic_group: "autonomy",
                followup_prompt: "Перевір себе: чи не перетвориться падіння одного модуля на падіння всього середовища?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "ecosystem.contract",
                passport_label: "Контракт обміну",
                prompt: "Які саме дані чи події модулі передають одне одному (напр. Думка → Ідея)?",
                placeholder: "Публічний Rust API + чисті JSON/події без прямого лазіння в чужі таблиці...",
                tier: 2,
                sort_order: 35,
                topic_group: "integration",
                followup_prompt: "Назви 1–2 конкретні потоки даних між двома модулями (звідки й куди).",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "ecosystem.synergy",
                passport_label: "Порядок синергії",
                prompt: "Яка перша зв’язка двох модулів дасть тобі найбільший практичний ефект уже зараз?",
                placeholder: "Напр.: Думка → Ідея (виділив запис у щоденнику — він став бульбашкою ідеї)...",
                tier: 2,
                sort_order: 40,
                topic_group: "sequence",
                followup_prompt: "Не об’єднуй усе одразу — яка одна пара модулів заграє найсильніше першою?",
                min_words: 5,
            },
            BuiltinQuestionSeed {
                question_key: "ecosystem.anti_monolith",
                passport_label: "Захист від моноліту",
                prompt: "Де межа, за якою нову фічу краще винести в окремий модуль, а не роздувати поточний?",
                placeholder: "Якщо з’являється власна сутність/ритм користування — це окремий модуль...",
                tier: 2,
                sort_order: 50,
                topic_group: "friction",
                followup_prompt: "Сформулюй просте правило, яке не дасть екосистемі перетворитися на важкий комбайн.",
                min_words: 5,
            },
        ],
    },
];

/// 12 Cross-Aspect Challenge Cards (6 Stress + 3 Turn + 3 Tech) = brings total catalog to 54 questions!
const BUILTIN_CHALLENGE_CARDS: &[BuiltinCardSeed] = &[
    // 6 Stress-Challenge Cards
    BuiltinCardSeed {
        card_key: "stress.anti_notepad",
        scope: "stress",
        passport_label: "Тест «Анти-блокнот»",
        prompt: "Чим твоя програма принципово краща за звичайний текстовий файл чи таблицю?",
        placeholder: "Не треба вручну форматувати, є живий зв’язок даних, швидкий пошук або автоматика...",
        followup_prompt: "Назви одну конкретну дію, яку в простому блокноті робити боляче або неможливо.",
        sort_order: 10,
    },
    BuiltinCardSeed {
        card_key: "stress.first_week",
        scope: "stress",
        passport_label: "Тест першого тижня",
        prompt: "Уяви, що минуло 7 днів — через яку конкретну незручність ти можеш перестати нею користуватись?",
        placeholder: "Якщо запуск займає понад 2 секунди або треба заповнювати зайві поля...",
        followup_prompt: "Як прибрати цю незручність уже в першому витку?",
        sort_order: 20,
    },
    BuiltinCardSeed {
        card_key: "stress.offline",
        scope: "stress",
        passport_label: "Тест без інтернету",
        prompt: "Що зламається, якщо вимкнути мережу на тиждень? Чи припустимо це для цієї ідеї?",
        placeholder: "100% ядра працює офлайн; мережа потрібна лише для опціональної синхронізації...",
        followup_prompt: "Уточни, які функції обов’язково мусять працювати автономно.",
        sort_order: 30,
    },
    BuiltinCardSeed {
        card_key: "stress.scale_10x",
        scope: "stress",
        passport_label: "Тест масштабу 10×",
        prompt: "Що почне дратувати або гальмувати, коли записів/даних стане у 10 разів більше?",
        placeholder: "Потрібен швидкий пошук/фільтр замість довгого прокручування списку...",
        followup_prompt: "Яка проста зміна архітектури зніме це вузьке місце заздалегідь?",
        sort_order: 40,
    },
    BuiltinCardSeed {
        card_key: "stress.weekend_mvp",
        scope: "stress",
        passport_label: "Серце за 1 вихідний",
        prompt: "Якби ти мав запустити мінімальну живу версію за 48 годин — що єдине залишив би?",
        placeholder: "Лише 1 головна дія й збереження на диск — без тем, плагінів і графіків...",
        followup_prompt: "Це і є справжній Виток 1! Усе інше можна спокійно відкласти в «На майбутнє».",
        sort_order: 50,
    },
    BuiltinCardSeed {
        card_key: "stress.life_bridge",
        scope: "stress",
        passport_label: "Міст у «Життя»",
        prompt: "Яку частину цього ядра ти точно захочеш перевикористати всередині Універсального Помічника?",
        placeholder: "Чистий Rust-крейт core із SQLite та JSON-експортом без прив’язки до вікон...",
        followup_prompt: "Відокремлення ядра зараз зекономить тижні під час об’єднання в екосистему.",
        sort_order: 60,
    },
    // 3 Turn Questions
    BuiltinCardSeed {
        card_key: "turn.focus",
        scope: "turn",
        passport_label: "Фокус витку",
        prompt: "Що нове почне вміти ідея саме після завершення поточного витку?",
        placeholder: "Одне конкретне вміння, яке можна потримати в руках і перевірити...",
        followup_prompt: "Спробуй вкластися в 1 речення без слова «і ще ось це».",
        sort_order: 70,
    },
    BuiltinCardSeed {
        card_key: "turn.cut",
        scope: "turn",
        passport_label: "Чесне відсікання",
        prompt: "Які 2–3 спокусливі речі ти свідомо відкладаєш у наступний виток, щоб не роздути старт?",
        placeholder: "Хмарний синк, мобільний додаток, кастомні теми...",
        followup_prompt: "Відкласти зараз — не означає відмовитись, а означає швидше побачити живий результат.",
        sort_order: 80,
    },
    BuiltinCardSeed {
        card_key: "turn.alive",
        scope: "turn",
        passport_label: "Сценарій «Ожило!»",
        prompt: "Який конкретний сценарій ти пройдеш руками, щоб сказати: «Виток справді ожив»?",
        placeholder: "Створив запис → перезапустив програму → знайшов його за 2 секунди...",
        followup_prompt: "Це твоя жива перевірка готовності без бюрократії.",
        sort_order: 90,
    },
    // 3 Technical Skeleton Questions
    BuiltinCardSeed {
        card_key: "tech.data",
        scope: "tech",
        passport_label: "Ключові дані",
        prompt: "Які 2–4 головні сутності/об’єкти програма зберігає між запусками?",
        placeholder: "Запис, Категорія, Налаштування профілю — у локальному SQLite...",
        followup_prompt: "Не малюй складних схем — просто назви 2–4 головні речі, які не мають зникнути.",
        sort_order: 100,
    },
    BuiltinCardSeed {
        card_key: "tech.risk",
        scope: "tech",
        passport_label: "Найризикованіший вузол",
        prompt: "Яка одна технічна задача викликає найбільше невідомості — з чого зробити 1-денний прототип?",
        placeholder: "Робота з COM-портом модему / швидкий канвас / шифрування каналу...",
        followup_prompt: "Зняти головний ризик першим — найкращий спосіб відчувати легкість далі.",
        sort_order: 110,
    },
    BuiltinCardSeed {
        card_key: "tech.runtime",
        scope: "tech",
        passport_label: "Середовище запуску",
        prompt: "Де саме житиме програма (Linux ПК, Windows, Android, фоновий сервіс, локальна мережа)?",
        placeholder: "Desktop Linux + Windows (Rust), без інтернету й зовнішніх серверів...",
        followup_prompt: "Уточни основну платформу для першого витку, щоб не розпорошуватись.",
        sort_order: 120,
    },
];

/// «Цеглинки досвіду» (LEGO bricks) per aspect — 1-click cure for the blank-page problem!
const ASPECT_BRICKS: &[AspectBricksSeed] = &[
    AspectBricksSeed {
        aspect_key: "tool",
        capabilities: &[
            "Швидке додавання запису за 1 дію (Enter / гаряча клавіша)",
            "Миттєвий локальний пошук без затримок",
            "Експорт даних у читабельний Markdown / JSON",
        ],
        taboos: &[
            "Жодної обов’язкової реєстрації чи хмари",
            "Без 10 обов’язкових полів на старті",
        ],
        steps: &[
            "Створити мінімальний екран головної дії (30-секундний сценарій)",
            "Підключити локальне збереження й перевірити після перезапуску",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "Де зберігати дані на першому витку?",
            opt_a: ("Локальний SQLite", "Швидкий пошук, транзакції, 1 файл", "Потрібні міграції схеми"),
            opt_b: ("Файли Markdown/TOML", "Легко відкрити в будь-якому редакторі", "Повільніший пошук на 1000+ записів"),
        }],
    },
    AspectBricksSeed {
        aspect_key: "knowledge",
        capabilities: &[
            "Повнотекстовий пошук по всіх записах (включно з кирилицею)",
            "Історія еволюції записів без стирання старих поглядів",
            "Експорт бази знань у відкритий формат (.md / .json)",
        ],
        taboos: &[
            "Жодних закритих форматів, які неможливо прочитати через 10 років",
            "Не змушувати розкладати все по жорстких теках перед записом",
        ],
        steps: &[
            "Визначити структуру одного «атома знання» (3 поля)",
            "Реалізувати швидкий пошук і перегляд зв’язаних записів",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "Як організовувати записи в базі знань?",
            opt_a: ("Вільні зв’язки / теги + пошук", "Не гальмує думку на вході", "Потрібен якісний пошук"),
            opt_b: ("Ієрархічне дерево тем", "Чіткий візуальний порядок", "Важко класти думку на стику тем"),
        }],
    },
    AspectBricksSeed {
        aspect_key: "control",
        capabilities: &[
            "Живий індикатор зв’язку (онлайн / офлайн) і підтвердження команд",
            "Безпечний таймаут і ручне підтвердження критичних дій",
            "Компактний журнал останніх виконаних команд",
        ],
        taboos: &[
            "Не виконувати небезпечні команди наосліп після обриву зв’язку",
            "Не відкривати порт керування назовні без шифрування",
        ],
        steps: &[
            "Зробити мінімальний прототип 1 тестової команди туди-назад",
            "Додати обробку обриву зв’язку й таймаут",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "Який канал зв’язку обрати першим?",
            opt_a: ("Локальна мережа (LAN / WebSocket)", "Без кабелів, працює з будь-якої кімнати", "Потрібна авторизація й перепідключення"),
            opt_b: ("Прямий USB / Serial", "Максимальна надійність і простота", "Прив’язка до дроту"),
        }],
    },
    AspectBricksSeed {
        aspect_key: "automation",
        capabilities: &[
            "Режим сухого прогону (Dry-run) перед зміною живих даних",
            "Ідемпотентний повторний запуск без дублів",
            "Компактний журнал виконань + сповіщення при збої",
        ],
        taboos: &[
            "Жодних тихих падінь без запису в журнал",
            "Не видаляти файли без можливості відкату",
        ],
        steps: &[
            "Описати один ланцюжок «тригер → дія» і прогнати в dry-run",
            "Додати перевірку повторного запуску без дублікатів",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "Як запускати автоматизацію?",
            opt_a: ("Системний планувальник (systemd/cron)", "Нуль споживання RAM між запусками", "Прив’язка до ОС"),
            opt_b: ("Вбудований фоновий планувальник", "Кросплатформно (Linux + Windows)", "Програма має висіти у фоні"),
        }],
    },
    AspectBricksSeed {
        aspect_key: "daemon",
        capabilities: &[
            "Тихий фоновий моніторинг із лімітом RAM/CPU",
            "Фільтр шуму (дебаунс повторних подій)",
            "Автозапуск із системою й відновлення після сну",
        ],
        taboos: &[
            "Жодного активного опитування в нескінченному циклі (100% CPU)",
            "Не будити користувача дрібним спамом сповіщень",
        ],
        steps: &[
            "Підписатися на 1 системну подію і вивести її в компактний лог",
            "Перевірити поведінку при відключенні ресурсу й виході зі сну",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "Як показати стан фонового слухача?",
            opt_a: ("Іконка в системному треї", "Завжди перед очима в 1 клік", "Різна поведінка у Wayland/Windows"),
            opt_b: ("Чистий сервіс + легкий CLI/UI статус", "Максимальна стабільність у фоні", "Треба відкривати перевірку окремо"),
        }],
    },
    AspectBricksSeed {
        aspect_key: "agent",
        capabilities: &[
            "Чіткий режим підтвердження перед ризикованими діями",
            "Коротке пояснення причини кожної пропозиції агента",
            "Відкат останньої дії агента в 1 клік",
        ],
        taboos: &[
            "Ніколи не видаляти дані й не надсилати зовнішні повідомлення без дозволу",
            "Жодної «чорної скриньки» без прозорої причини рішення",
        ],
        steps: &[
            "Описати червоні лінії та безпечний режим чернеток",
            "Реалізувати 1 корисну реакцію агента на локальну подію",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "На чому працює логіка агента на старті?",
            opt_a: ("Локальні правила + евристики", "Миттєво, передбачувано, 0 МБ моделі", "Менше гнучкості в текстах"),
            opt_b: ("Опціональний міст до локальної LLM", "Глибокий аналіз природної мови", "Потребує GPU/RAM і окремого сервісу"),
        }],
    },
    AspectBricksSeed {
        aspect_key: "ecosystem",
        capabilities: &[
            "Ізольовані Rust-ядра модулів без взаємних GUI-залежностей",
            "Єдиний формат профілів та JSON-експорту",
            "Перша місткова зв’язка двох модулів",
        ],
        taboos: &[
            "Не лізти напряму в чужі таблиці БД іншого модуля",
            "Не робити падіння одного модуля критичним для всієї системи",
        ],
        steps: &[
            "Зафіксувати спільний контракт подій/даних між першими 2 модулями",
            "Перевірити автономний запуск кожного модуля окремо",
        ],
        dilemmas: &[BrickDilemmaSeed {
            question: "Як модулі обмінюються даними в екосистемі?",
            opt_a: ("Публічні Rust-крейти core у спільному workspace", "Типобезпечно й без мережевих витрат", "Потрібна перекомпіляція при зміні контракту"),
            opt_b: ("Локальна шина JSON-подій / IPC", "Модулі повністю незалежні процеси", "Більше коду на серіалізацію й запуск"),
        }],
    },
];

pub fn scope_label_uk(scope: &str) -> &'static str {
    match scope {
        "stress" => "Стрес-виклик",
        "turn" => "Фокус витку",
        "tech" => "Технічний скелет",
        _ => "Виклик",
    }
}

/// Idempotently synchronizes the 7 built-in aspects, all 42 aspect questions (with v2 metadata),
/// and the 12 cross-aspect challenge cards (total 54 questions).
///
/// **Zero-Loss Guarantee:**
/// - Existing `question_key`s are NEVER overwritten if the user edited their prompt/label.
/// - Only empty v2 metadata (`topic_group`, `followup_prompt`) is backfilled on existing rows!
pub fn sync_builtin_catalog(conn: &Connection) -> PmResult<()> {
    let now_str = Utc::now().to_rfc3339();

    let has_v6_cols: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('aspect_questions') WHERE name = 'topic_group'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;

    for a in BUILTIN_ASPECTS {
        conn.execute(
            "INSERT OR IGNORE INTO aspect_definitions
                (key, title, hint, anchor_example, color_hex, is_builtin, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7)",
            params![
                a.key,
                a.title,
                a.hint,
                a.anchor_example,
                a.color_hex,
                a.sort_order,
                now_str,
            ],
        )?;
        for q in a.questions {
            if has_v6_cols {
                conn.execute(
                    "INSERT OR IGNORE INTO aspect_questions
                        (id, aspect_key, question_key, passport_label, prompt, placeholder,
                         tier, sort_order, topic_group, followup_prompt, min_words, question_scope)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'idea')",
                    params![
                        q.question_key,
                        a.key,
                        q.question_key,
                        q.passport_label,
                        q.prompt,
                        q.placeholder,
                        i64::from(q.tier),
                        q.sort_order,
                        q.topic_group,
                        q.followup_prompt,
                        i64::from(q.min_words),
                    ],
                )?;
                // Non-destructively backfill ONLY empty metadata on already-existing questions
                conn.execute(
                    "UPDATE aspect_questions
                     SET topic_group = CASE WHEN TRIM(topic_group) = '' THEN ?1 ELSE topic_group END,
                         followup_prompt = CASE WHEN TRIM(followup_prompt) = '' THEN ?2 ELSE followup_prompt END,
                         min_words = CASE WHEN min_words <= 0 THEN ?3 ELSE min_words END
                     WHERE question_key = ?4",
                    params![
                        q.topic_group,
                        q.followup_prompt,
                        i64::from(q.min_words),
                        q.question_key,
                    ],
                )?;
            } else {
                conn.execute(
                    "INSERT OR IGNORE INTO aspect_questions
                        (id, aspect_key, question_key, passport_label, prompt, placeholder, tier, sort_order)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        q.question_key,
                        a.key,
                        q.question_key,
                        q.passport_label,
                        q.prompt,
                        q.placeholder,
                        i64::from(q.tier),
                        q.sort_order,
                    ],
                )?;
            }
        }
    }

    let has_cards_table: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'challenge_cards'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;

    if has_cards_table {
        for c in BUILTIN_CHALLENGE_CARDS {
            conn.execute(
                "INSERT OR IGNORE INTO challenge_cards
                    (card_key, scope, passport_label, prompt, placeholder, followup_prompt, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    c.card_key,
                    c.scope,
                    c.passport_label,
                    c.prompt,
                    c.placeholder,
                    c.followup_prompt,
                    c.sort_order,
                ],
            )?;
        }
    }

    Ok(())
}

// ============================================================================
// Pure Domain Heuristics (shared across pm_ui, future CLI, and Synevia!)
// ============================================================================

/// Warm, non-scolding local Depth Challenger driven by SQLite `followup_prompt` & `min_words`.
pub fn evaluate_answer_depth(q: &PoolQuestionItem, current_text: &str) -> DepthHint {
    let trimmed = current_text.trim();
    if trimmed.is_empty() {
        return DepthHint {
            message: "Напиши так, як пояснив би другу за 20 секунд — без сухої документації.".into(),
            is_clear: false,
        };
    }
    let threshold = usize::from(q.min_words.max(3));
    let word_count = trimmed.split_whitespace().count();
    if word_count >= threshold {
        return DepthHint {
            message: "Гарна конкретика — Паспорт праворуч уже оновився.".into(),
            is_clear: true,
        };
    }

    let nudge = if !q.followup_prompt.trim().is_empty() {
        q.followup_prompt.trim().to_string()
    } else {
        "Трохи стисло — додай 1 живу деталь (формат даних, обмеження або приклад), щоб Паспорт став по-справжньому ясним."
            .to_string()
    };
    DepthHint {
        message: nudge,
        is_clear: false,
    }
}

/// Computes normalized clarity ratio (`0.0..=1.0`) for an idea's Clarity Radar.
pub fn compute_clarity_ratio(c: &ClarityRadar) -> f32 {
    let mut score = 0.0f32;
    if c.core_total > 0 {
        score += 0.35 * (c.core_answered as f32 / c.core_total as f32).min(1.0);
    }
    if c.capabilities_count > 0 {
        score += 0.25 * (c.capabilities_count as f32 / 3.0).min(1.0);
    }
    if c.resolved_dilemmas_count > 0 || (c.open_dilemmas_count == 0 && c.capabilities_count > 0) {
        score += 0.15;
    }
    if c.active_steps_total > 0 {
        score += 0.10 + 0.15 * (c.active_steps_done as f32 / c.active_steps_total as f32);
    }
    score.clamp(0.0, 1.0)
}

/// Generates the crisp hover caption shown underneath an Idea bubble in Space.
pub fn build_bubble_caption(s: &BubbleSpaceSummary) -> String {
    if s.primary_aspect_title.is_none() {
        return "Клікни, щоб обрати аспекти та розвіяти туман".into();
    }
    let mut parts = Vec::new();
    if s.clarity.core_total > 0 {
        parts.push(format!(
            "Ядро {}/{}",
            s.clarity.core_answered, s.clarity.core_total
        ));
    }
    if s.clarity.capabilities_count > 0 {
        parts.push(format!("Вміє: {}", s.clarity.capabilities_count));
    }
    if s.clarity.open_dilemmas_count > 0 {
        parts.push(format!("Дилем: {}", s.clarity.open_dilemmas_count));
    }
    if s.clarity.active_steps_total > 0 {
        parts.push(format!(
            "Кроки {}/{}",
            s.clarity.active_steps_done, s.clarity.active_steps_total
        ));
    }
    if parts.is_empty() {
        format!("Виток {} • Почати розпаковку", s.active_turn_number)
    } else {
        parts.join(" · ")
    }
}

/// Recommends the best next question key to focus (prefers unanswered Tier 1, then Tier 2).
pub fn next_recommended_question(pool: &[PoolQuestionItem]) -> Option<String> {
    pool.iter()
        .find(|q| q.tier == 1 && q.answer_text.trim().is_empty())
        .or_else(|| pool.iter().find(|q| q.answer_text.trim().is_empty()))
        .or_else(|| pool.first())
        .map(|q| q.question_key.clone())
}

/// Collects deduplicated LEGO experience bricks for a given ordered list of attached aspect keys.
pub(crate) fn collect_bricks_for_aspects(aspect_keys: &[String]) -> ExperienceBricks {
    let mut out = ExperienceBricks::default();
    let keys: Vec<&str> = if aspect_keys.is_empty() {
        vec!["tool"]
    } else {
        aspect_keys.iter().map(String::as_str).collect()
    };

    for key in keys {
        let Some(seed) = ASPECT_BRICKS.iter().find(|b| b.aspect_key == key) else {
            continue;
        };
        for &c in seed.capabilities {
            if !out.capabilities.iter().any(|x| x == c) {
                out.capabilities.push(c.to_string());
            }
        }
        for &t in seed.taboos {
            if !out.taboos.iter().any(|x| x == t) {
                out.taboos.push(t.to_string());
            }
        }
        for &s in seed.steps {
            if !out.steps.iter().any(|x| x == s) {
                out.steps.push(s.to_string());
            }
        }
        for d in seed.dilemmas {
            if !out.dilemmas.iter().any(|x| x.question == d.question) {
                out.dilemmas.push(BrickDilemma {
                    question: d.question.to_string(),
                    options: vec![
                        DilemmaOption::new(d.opt_a.0, d.opt_a.1, d.opt_a.2),
                        DilemmaOption::new(d.opt_b.0, d.opt_b.1, d.opt_b.2),
                    ],
                });
            }
        }
    }
    out
}
