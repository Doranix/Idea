use pm_core::{
    AttachMode, ContourBucket, ContourKind, DeleteStrategy, DilemmaOption, InsertPosition,
    NodeType, PmError, ProfileRegistry, Progress, ProjectManager, SearchDocKind,
};
use rusqlite::Connection;
use tempfile::tempdir;

#[test]
fn manual_ordering_and_renormalization_under_extreme_bisection() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let a = pm.create_idea("Alpha", "").unwrap();
    let b = pm.create_idea("Beta", "").unwrap();
    let c = pm.create_idea("Gamma", "").unwrap();

    // Repeatedly bisect between the first two elements (`a` and `b`) by inserting `c` after `a`,
    // then `b` after `a`, forcing `< 1e-9` gap renormalization cleanly.
    for i in 0..60 {
        let moving = if i % 2 == 0 { c.id } else { b.id };
        pm.reorder_node(moving, InsertPosition::After(a.id))
            .unwrap();
        let list = pm.list_top_level_ideas().unwrap();
        assert_eq!(list.len(), 3);
        assert!(list[0].position_rank < list[1].position_rank);
        assert!(list[1].position_rank < list[2].position_rank);
    }

    // Move the last item to first position and verify strict ascending order
    let last_id = pm.list_top_level_ideas().unwrap()[2].id;
    pm.reorder_node(last_id, InsertPosition::First).unwrap();
    let final_list = pm.list_top_level_ideas().unwrap();
    assert_eq!(final_list[0].id, last_id);
    assert!(final_list[0].position_rank < final_list[1].position_rank);
    assert!(final_list[1].position_rank < final_list[2].position_rank);
}

#[test]
fn tree_validation_cycles_progress_safe_delete_and_step_undo_preserves_turn_id() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let proj = pm.create_idea("Фінансовий менеджер", "").unwrap();
    let ms = pm
        .create_child_node(proj.id, NodeType::Milestone, "MVP Ядра", "")
        .unwrap();
    let step1 = pm
        .create_child_node(ms.id, NodeType::Step, "Створити таблицю рахунків", "")
        .unwrap();
    let step2 = pm.create_turn_step(proj.id, "Написати імпорт CSV").unwrap();
    assert!(step2.turn_id.is_some());

    // Step cannot have children!
    let err = pm
        .create_child_node(step1.id, NodeType::Step, "Недопустимий підкрок", "")
        .unwrap_err();
    assert!(matches!(err, PmError::InvalidHierarchy { .. }));

    // Cycle detection: cannot reparent Milestone under its own child!
    let sub_ms = pm
        .create_child_node(ms.id, NodeType::Milestone, "Підціль", "")
        .unwrap();
    let cyc = pm
        .reparent_node(ms.id, Some(sub_ms.id), InsertPosition::Last)
        .unwrap_err();
    assert!(matches!(cyc, PmError::CycleDetected));

    // Progress rollup across arbitrary depth
    assert_eq!(
        pm.compute_progress(proj.id).unwrap(),
        Progress {
            completed: 0,
            total: 2
        }
    );
    pm.toggle_step_completed(step1.id, true).unwrap();
    assert_eq!(
        pm.compute_progress(proj.id).unwrap(),
        Progress {
            completed: 1,
            total: 2
        }
    );

    // Safe delete impact: cannot promote Milestone's Step up to root (None), CAN promote under Project
    let impact_ms = pm.inspect_delete_impact(ms.id).unwrap();
    assert!(impact_ms.can_promote);
    pm.delete_node(ms.id, Some(DeleteStrategy::PromoteChildren))
        .unwrap();
    let promoted_step = pm.get_node(step1.id).unwrap();
    assert_eq!(promoted_step.parent_id, Some(proj.id));

    // Instant Step delete + Undo restores `turn_id` too!
    let orig_turn_id = step2.turn_id;
    pm.delete_step(step2.id).unwrap();
    assert!(pm.has_undo_step());
    let restored = pm.undo_last_step_delete().unwrap();
    assert_eq!(restored.id, step2.id);
    assert_eq!(restored.turn_id, orig_turn_id);
    assert!(!pm.has_undo_step());
}

#[test]
fn fts5_ukrainian_search_survives_node_delete_and_rebuild() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let keep = pm.create_idea("Xenor", "Цифрова свідомість").unwrap();
    let doomed = pm.create_idea("Тимчасова ідея", "").unwrap();

    pm.set_project_aspects(keep.id, &["knowledge".into()])
        .unwrap();
    pm.save_idea_answer(
        keep.id,
        "knowledge.position",
        "knowledge",
        "Позиція / Що зберігає",
        "Яка позиція?",
        "Зашифроване відображення особистих принципів",
    )
    .unwrap();
    pm.create_dilemma(
        keep.id,
        "Як синхронізувати гілки?",
        vec![DilemmaOption::new(
            "Локальний протокол WebSocket",
            "Швидко",
            "Треба підняти сервер",
        )],
    )
    .unwrap();

    // Deleting another idea triggers full FTS5 rebuild — `keep`'s evolution data MUST remain searchable!
    pm.delete_node(doomed.id, Some(DeleteStrategy::DeleteWithChildren))
        .unwrap();

    let hits_cyr = pm.search_all("зашифров", 20).unwrap();
    assert!(
        hits_cyr
            .iter()
            .any(|h| h.project_id == Some(keep.id) && h.kind == SearchDocKind::IdeaEvolution)
    );

    let hits_dilemma = pm.search_all("синхроніз", 20).unwrap();
    assert!(hits_dilemma.iter().any(|h| h.project_id == Some(keep.id)));
}

#[test]
fn markdown_export_and_import_roundtrip() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let p = pm.create_idea("Менеджер ідей", "").unwrap();
    pm.set_project_aspects(p.id, &["tool".into()]).unwrap();
    pm.save_idea_answer(
        p.id,
        "tool.goal",
        "tool",
        "Головна задача",
        "Яку задачу вирішує?",
        "Перетворення сирих думок на живий Паспорт",
    )
    .unwrap();
    let s1 = pm.create_turn_step(p.id, "Схема БД").unwrap();
    pm.toggle_step_completed(s1.id, true).unwrap();
    pm.create_turn_step(p.id, "Інтерфейс Iced").unwrap();

    let md = pm.export_markdown().unwrap();
    assert!(md.contains("## Ідея: Менеджер ідей"));
    assert!(md.contains("- [x] Схема БД"));
    assert!(md.contains("Головна задача"));

    let mut pm2 = ProjectManager::open_in_memory().unwrap();
    let report = pm2.import_markdown(&md).unwrap();
    assert_eq!(report.projects_created, 1);
    assert_eq!(report.steps_created, 2);

    let ideas = pm2.list_top_level_ideas().unwrap();
    assert_eq!(ideas.len(), 1);
    assert_eq!(ideas[0].title, "Менеджер ідей");
    assert_eq!(
        pm2.compute_progress(ideas[0].id).unwrap(),
        Progress {
            completed: 1,
            total: 2
        }
    );
}

#[test]
fn profiles_backup_restore_and_attach_external_db() {
    let tmp = tempdir().unwrap();
    let reg_dir = tmp.path().join("registry");
    let mut reg =
        ProfileRegistry::load_from_dirs(reg_dir.clone(), reg_dir.join("profiles")).unwrap();

    let active_entry = reg.active_profile().unwrap().clone();
    {
        let mut pm = reg.open_active().unwrap();
        let idea = pm.create_idea("Проєкт перед бекапом", "").unwrap();
        pm.create_turn_step(idea.id, "Збережений крок").unwrap();

        let backup_file = tmp.path().join("snapshot.db");
        pm.backup_to(&backup_file).unwrap();

        // Mutate live DB after backup
        pm.create_idea("Після бекапу (має зникнути після restore)", "")
            .unwrap();
        assert_eq!(pm.list_top_level_ideas().unwrap().len(), 2);
    }

    // Restore from backup and verify live DB rolled back cleanly
    let backup_file = tmp.path().join("snapshot.db");
    {
        let pm = reg
            .restore_profile_from_backup(active_entry.id, &backup_file)
            .unwrap();
        let ideas = pm.list_top_level_ideas().unwrap();
        assert_eq!(ideas.len(), 1);
        assert_eq!(ideas[0].title, "Проєкт перед бекапом");
    }

    // Attach backup as a new isolated Copy profile
    let copied = reg
        .attach_external_db("Копія профілю", &backup_file, AttachMode::Copy)
        .unwrap();
    let pm_copy = reg.open_profile(copied.id).unwrap();
    assert_eq!(pm_copy.list_top_level_ideas().unwrap().len(), 1);
}

#[test]
fn aspects_composition_universal_answers_and_custom_templates() {
    let mut pm = ProjectManager::open_in_memory().unwrap();

    let aspects = pm.list_aspects().unwrap();
    assert_eq!(aspects.len(), 7);
    assert!(aspects.iter().any(|a| a.key == "knowledge"));
    assert!(aspects.iter().any(|a| a.key == "daemon"));

    let custom = pm
        .upsert_aspect(
            None,
            "Апаратний міст",
            "З'єднує фізичний пристрій із ПК через локальний протокол",
            "ESP32, GSM-модем",
            "#FF9955",
        )
        .unwrap();
    assert!(!custom.is_builtin);
    let custom_q = pm
        .upsert_aspect_question(
            &custom.key,
            None,
            "Фізичний інтерфейс",
            "Через який порт підключається залізо?",
            "USB-Serial 115200 baud",
            1,
        )
        .unwrap();
    assert_eq!(custom_q.tier, 1);

    let xenor = pm.create_idea("Xenor", "").unwrap();
    pm.toggle_project_aspect(xenor.id, "knowledge").unwrap();
    pm.toggle_project_aspect(xenor.id, "agent").unwrap();
    let pool = pm.get_project_question_pool(xenor.id).unwrap();
    assert!(pool.iter().any(|q| q.question_key == "knowledge.position"));
    assert!(pool.iter().any(|q| q.question_key == "agent.boundaries"));

    let first_t2 = pool.iter().position(|q| q.tier == 2).unwrap();
    assert!(pool[..first_t2].iter().all(|q| q.tier == 1));

    // Max 3 aspects cap is enforced cleanly
    pm.toggle_project_aspect(xenor.id, "tool").unwrap();
    assert!(pm.toggle_project_aspect(xenor.id, "control").is_err());

    // Answer survives aspect removal
    pm.save_idea_answer(
        xenor.id,
        "knowledge.position",
        "knowledge",
        "Позиція / Що зберігає",
        "Яка головна позиція?",
        "Цифрова модель моєї особистості та життєвих принципів",
    )
    .unwrap();
    pm.toggle_project_aspect(xenor.id, "knowledge").unwrap();

    let pool_after = pm.get_project_question_pool(xenor.id).unwrap();
    let preserved = pool_after
        .iter()
        .find(|q| q.question_key == "knowledge.position")
        .expect("Answer must survive aspect removal");
    assert!(preserved.is_preserved_history);
    assert!(preserved.answer_text.contains("особистості"));

    assert!(pm.delete_custom_aspect("tool").is_err());
    pm.delete_custom_aspect(&custom.key).unwrap();
}

#[test]
fn evolution_turns_analogues_dilemmas_and_six_block_passport() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let idea = pm.create_idea("Зв'язок", "").unwrap();
    pm.set_project_aspects(idea.id, &["control".into(), "daemon".into()])
        .unwrap();

    pm.save_idea_answer(
        idea.id,
        "control.target",
        "control",
        "Об’єкт керування",
        "Чим керуєш?",
        "Дзвінки та повідомлення з ПК через GSM-шлюз",
    )
    .unwrap();

    let an = pm
        .create_analogue(
            idea.id,
            "KDE Connect",
            "Миттєвий набір номера з ПК",
            "Немає єдиного журналу дзвінків і мостів",
            "Пряма інтеграція з контактами та майбутнім месенджером",
        )
        .unwrap();
    let cap = pm
        .add_contour_item(
            idea.id,
            ContourKind::Capability,
            "Набір номера з ПК в 1 клік",
            Some(an.id),
        )
        .unwrap();
    pm.add_contour_item(
        idea.id,
        ContourKind::Taboo,
        "Не зберігати аудіозаписи дзвінків у хмарі",
        Some(an.id),
    )
    .unwrap();
    pm.add_contour_item(
        idea.id,
        ContourKind::Edge,
        "Працює і з GSM-шлюзом, і без нього",
        Some(an.id),
    )
    .unwrap();
    let step = pm.convert_capability_to_step(cap.id).unwrap();
    assert_eq!(step.title, "Набір номера з ПК в 1 клік");
    assert_eq!(pm.convert_capability_to_step(cap.id).unwrap().id, step.id);

    // Solo-companion turn fields: resume_note, focus_step_id, alive_criteria, version_tag
    let turn1 = pm.list_turns(idea.id).unwrap().remove(0);
    pm.update_turn_resume_note(turn1.id, "Зупинився на перевірці AT-команд модему")
        .unwrap();
    pm.update_turn_alive_meta(turn1.id, "Можу набрати свій номер із ПК і почути гудок", "v0.1")
        .unwrap();
    pm.set_turn_focus_step(turn1.id, Some(step.id)).unwrap();

    let p_mid = pm.get_idea_passport(idea.id).unwrap();
    assert_eq!(
        p_mid.active_turn.resume_note,
        "Зупинився на перевірці AT-команд модему"
    );
    assert_eq!(p_mid.active_turn.version_tag, "v0.1");
    assert_eq!(p_mid.active_turn.focus_step_id, Some(step.id));

    // Dilemma flow
    let dilemma = pm
        .create_dilemma(
            idea.id,
            "Як підключати GSM-шлюз на першому витку?",
            vec![
                DilemmaOption::new(
                    "SIP / VoIP міст",
                    "Працює по локальній мережі",
                    "Складніше налаштування",
                ),
                DilemmaOption::new(
                    "USB AT-команди",
                    "Прямий контроль без посередників",
                    "Прив'язка до кабелю",
                ),
            ],
        )
        .unwrap();
    let p_open = pm.get_idea_passport(idea.id).unwrap();
    assert_eq!(p_open.clarity.open_dilemmas_count, 1);

    pm.resolve_dilemma(
        dilemma.id,
        "SIP / VoIP міст",
        "Легше масштабувати на месенджер у Витку 2",
    )
    .unwrap();
    pm.toggle_step_completed(step.id, true).unwrap();

    let turn2 = pm
        .complete_turn_and_start_next(
            idea.id,
            "Працюють базові дзвінки з ПК",
            "Мости месенджерів",
            "Підключити Telegram та Signal через локальні мости",
        )
        .unwrap();
    assert_eq!(turn2.turn_number, 2);

    let passport = pm.get_idea_passport(idea.id).unwrap();
    assert_eq!(passport.clarity.open_dilemmas_count, 0);
    assert_eq!(passport.clarity.resolved_dilemmas_count, 1);
    assert_eq!(passport.active_turn.turn_number, 2);
    assert_eq!(passport.completed_turns.len(), 1);
    assert_eq!(passport.completed_turns[0].steps_done, 1);
    assert!(passport.nerve_power >= 6);

    let md = pm.export_idea_passport_markdown(idea.id).unwrap();
    assert!(md.contains("# Зв'язок"));
    assert!(md.contains("Об’єкт керування"));
    assert!(md.contains("SIP / VoIP міст"));
    assert!(md.contains("## Літопис еволюції"));
}

#[test]
fn migration_v2_and_v3_to_v4_preserves_all_existing_user_data() {
    let tmp = tempdir().unwrap();
    let db_path = tmp.path().join("legacy_v3.db");

    // 1. Simulate a real existing v3 database (with legacy passport + ADR + v3 answers + untagged step)
    let p_legacy_id = uuid::Uuid::now_v7().to_string();
    let p_v3_id = uuid::Uuid::now_v7().to_string();
    let step_id = uuid::Uuid::now_v7().to_string();
    let adr_id = uuid::Uuid::now_v7().to_string();
    let turn_id = uuid::Uuid::now_v7().to_string();
    let now = "2026-12-05T10:00:00Z";

    {
        // Bootstrap full v4 first on a sibling, or build raw v3 tables directly
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE nodes (
                 id TEXT PRIMARY KEY NOT NULL,
                 parent_id TEXT REFERENCES nodes(id) ON DELETE CASCADE,
                 node_type TEXT NOT NULL,
                 title TEXT NOT NULL,
                 short_description TEXT NOT NULL DEFAULT '',
                 in_basket INTEGER NOT NULL DEFAULT 0,
                 is_completed INTEGER NOT NULL DEFAULT 0,
                 position_rank REAL NOT NULL DEFAULT 1024.0,
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL,
                 turn_id TEXT
             );
             CREATE TABLE project_passports (
                 node_id TEXT PRIMARY KEY NOT NULL,
                 state TEXT NOT NULL DEFAULT 'idea',
                 previous_active_state TEXT NOT NULL DEFAULT 'idea',
                 needs_backend INTEGER NOT NULL DEFAULT 0,
                 summary TEXT NOT NULL DEFAULT '',
                 workflow_scenario TEXT NOT NULL DEFAULT '',
                 scope_in TEXT NOT NULL DEFAULT '',
                 scope_out TEXT NOT NULL DEFAULT '',
                 architecture_notes TEXT NOT NULL DEFAULT '',
                 updated_at TEXT NOT NULL
             );
             CREATE TABLE project_adrs (
                 id TEXT PRIMARY KEY NOT NULL,
                 project_id TEXT NOT NULL,
                 question TEXT NOT NULL,
                 chosen_option TEXT NOT NULL,
                 rejected_reasons TEXT NOT NULL DEFAULT '',
                 status TEXT NOT NULL DEFAULT 'accepted',
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );
             CREATE TABLE aspect_definitions (
                 key TEXT PRIMARY KEY NOT NULL,
                 title TEXT NOT NULL,
                 hint TEXT NOT NULL DEFAULT '',
                 anchor_example TEXT NOT NULL DEFAULT '',
                 color_hex TEXT NOT NULL DEFAULT '#D8B168',
                 is_builtin INTEGER NOT NULL DEFAULT 0,
                 sort_order INTEGER NOT NULL DEFAULT 0,
                 created_at TEXT NOT NULL
             );
             CREATE TABLE aspect_questions (
                 id TEXT PRIMARY KEY NOT NULL,
                 aspect_key TEXT NOT NULL,
                 question_key TEXT NOT NULL UNIQUE,
                 passport_label TEXT NOT NULL,
                 prompt TEXT NOT NULL,
                 placeholder TEXT NOT NULL DEFAULT '',
                 tier INTEGER NOT NULL DEFAULT 1,
                 sort_order INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE project_aspects (
                 project_id TEXT NOT NULL,
                 aspect_key TEXT NOT NULL,
                 position INTEGER NOT NULL DEFAULT 0,
                 created_at TEXT NOT NULL,
                 PRIMARY KEY (project_id, aspect_key)
             );
             CREATE TABLE idea_answers (
                 project_id TEXT NOT NULL,
                 question_key TEXT NOT NULL,
                 aspect_key TEXT NOT NULL DEFAULT '',
                 passport_label TEXT NOT NULL DEFAULT '',
                 question_prompt TEXT NOT NULL DEFAULT '',
                 answer_text TEXT NOT NULL DEFAULT '',
                 updated_at TEXT NOT NULL,
                 PRIMARY KEY (project_id, question_key)
             );
             CREATE TABLE idea_turns (
                 id TEXT PRIMARY KEY NOT NULL,
                 project_id TEXT NOT NULL,
                 turn_number INTEGER NOT NULL,
                 title TEXT NOT NULL,
                 goal TEXT NOT NULL DEFAULT '',
                 status TEXT NOT NULL DEFAULT 'active',
                 summary TEXT NOT NULL DEFAULT '',
                 created_at TEXT NOT NULL,
                 completed_at TEXT
             );
             CREATE TABLE idea_analogues (
                 id TEXT PRIMARY KEY NOT NULL,
                 project_id TEXT NOT NULL,
                 name TEXT NOT NULL,
                 take_good TEXT NOT NULL DEFAULT '',
                 reject_bad TEXT NOT NULL DEFAULT '',
                 my_edge TEXT NOT NULL DEFAULT '',
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );
             CREATE TABLE idea_contour_items (
                 id TEXT PRIMARY KEY NOT NULL,
                 project_id TEXT NOT NULL,
                 turn_id TEXT,
                 kind TEXT NOT NULL,
                 text TEXT NOT NULL,
                 source_analogue_id TEXT,
                 linked_step_id TEXT,
                 created_at TEXT NOT NULL
             );
             CREATE TABLE idea_dilemmas (
                 id TEXT PRIMARY KEY NOT NULL,
                 project_id TEXT NOT NULL,
                 turn_id TEXT,
                 question TEXT NOT NULL,
                 options_json TEXT NOT NULL DEFAULT '[]',
                 status TEXT NOT NULL DEFAULT 'open',
                 chosen_option TEXT NOT NULL DEFAULT '',
                 rationale TEXT NOT NULL DEFAULT '',
                 created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL
             );
             CREATE VIRTUAL TABLE search_index USING fts5(
                 doc_id UNINDEXED, doc_kind UNINDEXED, project_id UNINDEXED, title, body,
                 tokenize = 'unicode61 remove_diacritics 2'
             );
             PRAGMA user_version = 3;",
        )
        .unwrap();

        pm_core::seed_default_aspects(&conn).unwrap();

        // Idea A: legacy basket idea with passport text + ADR + untagged step (no turn yet!)
        conn.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description, in_basket, is_completed, position_rank, created_at, updated_at, turn_id)
             VALUES (?1, NULL, 'project', 'Старий проєкт', '', 1, 0, 1024.0, ?2, ?2, NULL)",
            rusqlite::params![p_legacy_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description, in_basket, is_completed, position_rank, created_at, updated_at, turn_id)
             VALUES (?1, ?2, 'step', 'Старий крок без витку', '', 0, 0, 1024.0, ?3, ?3, NULL)",
            rusqlite::params![step_id, p_legacy_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO project_passports (node_id, summary, workflow_scenario, updated_at)
             VALUES (?1, 'Унікальна стара суть', 'Унікальний сценарій', ?2)",
            rusqlite::params![p_legacy_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO project_adrs (id, project_id, question, chosen_option, rejected_reasons, created_at, updated_at)
             VALUES (?1, ?2, 'Яка БД?', 'SQLite', 'Простіше без сервера', ?3, ?3)",
            rusqlite::params![adr_id, p_legacy_id, now],
        )
        .unwrap();

        // Idea B: v3 idea where `summary` was mirrored from `tool.goal` (must NOT duplicate!)
        conn.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description, in_basket, is_completed, position_rank, created_at, updated_at, turn_id)
             VALUES (?1, NULL, 'project', 'Щоденник', '', 1, 0, 2048.0, ?2, ?2, NULL)",
            rusqlite::params![p_v3_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO project_aspects (project_id, aspect_key, position, created_at)
             VALUES (?1, 'tool', 0, ?2)",
            rusqlite::params![p_v3_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO idea_turns (id, project_id, turn_number, title, goal, status, summary, created_at)
             VALUES (?1, ?2, 1, 'Основа', 'Швидкий запис', 'active', '', ?3)",
            rusqlite::params![turn_id, p_v3_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO idea_answers (project_id, question_key, aspect_key, passport_label, question_prompt, answer_text, updated_at)
             VALUES (?1, 'tool.goal', 'tool', 'Головна задача', 'Задача?', 'Фіксація думок на папір', ?2)",
            rusqlite::params![p_v3_id, now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO project_passports (node_id, summary, updated_at)
             VALUES (?1, 'Фіксація думок на папір', ?2)",
            rusqlite::params![p_v3_id, now],
        )
        .unwrap();
    }

    // 2. Open with v4+ `ProjectManager` -> runs v3 -> v5 migration atomically, then read-only!
    let pm = ProjectManager::open_file(&db_path).unwrap();
    let legacy_uuid = uuid::Uuid::parse_str(&p_legacy_id).unwrap();
    let v3_uuid = uuid::Uuid::parse_str(&p_v3_id).unwrap();
    let step_uuid = uuid::Uuid::parse_str(&step_id).unwrap();

    // Legacy idea received Turn 1, backfilled step turn_id, preserved passport & ADR!
    let p_legacy = pm.get_idea_passport(legacy_uuid).unwrap();
    assert_eq!(p_legacy.active_turn.turn_number, 1);
    assert_eq!(p_legacy.active_turn_steps.len(), 1);
    assert_eq!(pm.get_node(step_uuid).unwrap().turn_id, Some(p_legacy.active_turn.id));
    assert!(
        p_legacy
            .core_anchors
            .iter()
            .any(|a| a.answer_text == "Унікальна стара суть")
    );
    assert_eq!(p_legacy.resolved_dilemmas.len(), 1);
    assert_eq!(p_legacy.resolved_dilemmas[0].chosen_option, "SQLite");

    // V3 idea kept its Turn 1 and did NOT create a duplicate `legacy.summary` answer!
    let p_v3 = pm.get_idea_passport(v3_uuid).unwrap();
    assert_eq!(p_v3.active_turn.goal, "Швидкий запис");
    assert_eq!(p_v3.core_anchors.len(), 1);
    assert_eq!(p_v3.core_anchors[0].question_key, "tool.goal");

    // FTS5 search immediately finds both migrated legacy ADR and v3 answer!
    assert!(!pm.search_all("Унікальна", 10).unwrap().is_empty());
    assert!(!pm.search_all("Фіксація", 10).unwrap().is_empty());
}

#[test]
fn step2_turn_carryover_milestones_split_and_contour_buckets() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let idea = pm.create_idea("Morph", "Локальний робочий простір").unwrap();

    // 1. Hierarchical Goals (Milestones) + Steps inside Turn 1
    let ms = pm.create_turn_milestone(idea.id, "Базове сховище").unwrap();
    let sub1 = pm
        .create_step_under_milestone(ms.id, "Схема таблиць")
        .unwrap();
    let sub2 = pm
        .create_step_under_milestone(ms.id, "Мігратор версій")
        .unwrap();
    let big_step = pm
        .create_turn_step(idea.id, "Зробити складний UI канвас")
        .unwrap();

    let t1 = pm.list_turns(idea.id).unwrap().remove(0);
    pm.set_turn_focus_step(t1.id, Some(big_step.id)).unwrap();

    // Verify hierarchical tree depth & rollup
    let tree_before = pm.list_turn_tree(idea.id, &t1).unwrap();
    assert_eq!(tree_before.len(), 4);
    assert_eq!(tree_before[0].node.id, ms.id);
    assert_eq!(tree_before[0].depth, 0);
    assert_eq!(tree_before[0].progress.total, 2);
    assert_eq!(tree_before[1].depth, 1);

    // 2. «Я застряг» — Split daunting step into Goal + micro-steps atomically
    let micro_steps = pm
        .split_step_into_micro_steps(
            big_step.id,
            &[
                "Намалювати порожній канвас".into(),
                "Додати перетягування 1 бульбашки".into(),
            ],
        )
        .unwrap();
    assert_eq!(micro_steps.len(), 2);
    let split_ms = pm.get_node(micro_steps[0].parent_id.unwrap()).unwrap();
    assert_eq!(split_ms.node_type, NodeType::Milestone);
    // Focus step automatically migrated to the first micro-step!
    let p_after_split = pm.get_idea_passport(idea.id).unwrap();
    assert_eq!(p_after_split.active_turn.focus_step_id, Some(micro_steps[0].id));

    // 3. Capability Contour buckets + linked_step_completed auto-lightup + Simplify Turn
    let cap_done = pm
        .add_contour_item(idea.id, ContourKind::Capability, "Швидкий пошук", None)
        .unwrap();
    let cap_unstarted = pm
        .add_contour_item(idea.id, ContourKind::Capability, "Хмарна синхронізація", None)
        .unwrap();
    let cap_future = pm
        .add_contour_item(idea.id, ContourKind::Capability, "Мобільний клієнт", None)
        .unwrap();
    pm.set_contour_bucket(cap_future.id, ContourBucket::Future)
        .unwrap();

    let cap_step = pm.convert_capability_to_step(cap_done.id).unwrap();
    pm.toggle_step_completed(cap_step.id, true).unwrap();
    pm.toggle_step_completed(sub1.id, true).unwrap();

    let deferred = pm.defer_unstarted_capabilities(idea.id).unwrap();
    assert_eq!(deferred, 1); // Only `cap_unstarted` moved to Future

    let p_caps = pm.get_idea_passport(idea.id).unwrap();
    let c_done = p_caps.capabilities.iter().find(|c| c.id == cap_done.id).unwrap();
    assert!(c_done.linked_step_completed);
    assert_eq!(c_done.bucket, ContourBucket::ActiveTurn);
    let c_def = p_caps
        .capabilities
        .iter()
        .find(|c| c.id == cap_unstarted.id)
        .unwrap();
    assert_eq!(c_def.bucket, ContourBucket::Future);

    // 4. Dilemma resolved by stable option ID + one open dilemma to carry over
    let d_resolved = pm
        .create_dilemma(
            idea.id,
            "Рендерер графіки?",
            vec![
                DilemmaOption::new("Iced Canvas", "Рідний Rust", "Ручна фізика"),
                DilemmaOption::new("WebView", "Готовий HTML", "Важкий бінарник"),
            ],
        )
        .unwrap();
    let chosen_opt = d_resolved.options[0].clone();
    pm.resolve_dilemma(d_resolved.id, &chosen_opt.id, "Чистий Rust без WebView")
        .unwrap();
    let p_res = pm.get_idea_passport(idea.id).unwrap();
    let resolved = p_res
        .resolved_dilemmas
        .iter()
        .find(|d| d.id == d_resolved.id)
        .unwrap();
    assert_eq!(resolved.chosen_option_id, chosen_opt.id);
    assert_eq!(resolved.chosen_option, "Iced Canvas");

    let d_open = pm
        .create_dilemma(
            idea.id,
            "Шифрування бекапів?",
            vec![
                DilemmaOption::new("Age", "Сучасно", "Нова залежність"),
                DilemmaOption::new("SQLCipher", "Прозоро", "Складніша збірка"),
            ],
        )
        .unwrap();

    // 5. Turn Release Preview + Carry-over = true
    let preview = pm.inspect_turn_release(idea.id).unwrap();
    assert_eq!(preview.turn_number, 1);
    assert_eq!(preview.completed_steps, 2); // sub1 + cap_step
    assert_eq!(preview.unfinished_steps, 3); // sub2 + 2 micro_steps
    assert_eq!(preview.open_dilemmas, 1);

    let turn2 = pm
        .release_turn_and_start_next(
            idea.id,
            "v0.1",
            "Базове сховище та пошук уже працюють!",
            true,
            "Полірування простору",
            "Зручно працювати щодня",
        )
        .unwrap();
    assert_eq!(turn2.turn_number, 2);

    let p_t2 = pm.get_idea_passport(idea.id).unwrap();
    assert_eq!(p_t2.completed_turns.len(), 1);
    assert_eq!(p_t2.completed_turns[0].turn.version_tag, "v0.1");
    assert_eq!(p_t2.completed_turns[0].steps_done, 2);
    // Carried over: 3 unfinished steps + open dilemma + parent milestones!
    assert_eq!(p_t2.active_turn_steps.len(), 3);
    assert_eq!(p_t2.open_dilemmas.len(), 1);
    assert_eq!(p_t2.open_dilemmas[0].id, d_open.id);
    assert_eq!(p_t2.open_dilemmas[0].turn_id, Some(turn2.id));
    assert!(p_t2.active_turn_tree.iter().any(|r| r.node.id == ms.id));
    assert!(p_t2.active_turn_tree.iter().any(|r| r.node.id == sub2.id));
    // Completed steps stayed safely in Turn 1!
    assert_eq!(pm.get_node(sub1.id).unwrap().turn_id, Some(t1.id));

    // 6. Release Turn 2 with carry_over_unfinished = false -> Turn 3 starts completely clean!
    let turn3 = pm
        .release_turn_and_start_next(
            idea.id,
            "v0.2",
            "Звільнили голову перед новим етапом",
            false,
            "Чистий старт",
            "Нові експерименти",
        )
        .unwrap();
    assert_eq!(turn3.turn_number, 3);
    let p_t3 = pm.get_idea_passport(idea.id).unwrap();
    assert!(p_t3.active_turn_steps.is_empty());
    assert!(p_t3.active_turn_tree.is_empty());
}

#[test]
fn step3_readonly_api_and_batch_summary_parity_with_passport() {
    let mut pm = ProjectManager::open_in_memory().unwrap();

    // Idea 1: blank spark (0 aspects)
    let spark = pm.create_idea("Сира іскра", "").unwrap();

    // Idea 2: rich hybrid with removed-aspect preserved answer, analogues, contour, dilemmas, milestones
    let hybrid = pm.create_idea("Ксенор", "Цифрова пам’ять").unwrap();
    pm.set_project_aspects(hybrid.id, &["knowledge".into(), "agent".into()])
        .unwrap();
    pm.save_idea_answer(
        hybrid.id,
        "knowledge.position",
        "knowledge",
        "Позиція",
        "Яка позиція?",
        "Особиста база знань із версіонуванням переконань",
    )
    .unwrap();
    // Preserved answer from an aspect that is NOT currently attached
    pm.save_idea_answer(
        hybrid.id,
        "daemon.events",
        "daemon",
        "Події демона",
        "На що реагує?",
        "Фоновий індексатор локальних файлів",
    )
    .unwrap();
    pm.create_analogue(hybrid.id, "Obsidian", "Граф зв’язків", "Важкий Electron", "Чистий Rust")
        .unwrap();
    pm.add_contour_item(hybrid.id, ContourKind::Capability, "Миттєвий FTS5", None)
        .unwrap();
    pm.add_contour_item(hybrid.id, ContourKind::Taboo, "Жодної хмари", None)
        .unwrap();
    pm.add_contour_item(hybrid.id, ContourKind::Edge, "Локальний ШІ-агент", None)
        .unwrap();
    let d1 = pm
        .create_dilemma(
            hybrid.id,
            "Формат сховища?",
            vec![
                DilemmaOption::new("SQLite", "Швидко", "Бінарний"),
                DilemmaOption::new("Markdown", "Читабельно", "Повільно"),
            ],
        )
        .unwrap();
    pm.resolve_dilemma(d1.id, &d1.options[0].id, "Один файл").unwrap();
    pm.create_dilemma(
        hybrid.id,
        "Плагіни?",
        vec![DilemmaOption::new("WASM", "Безпечно", "Складніше")],
    )
    .unwrap();
    let ms = pm.create_turn_milestone(hybrid.id, "Ядро індексу").unwrap();
    let st1 = pm.create_step_under_milestone(ms.id, "Токенізатор").unwrap();
    let _st2 = pm.create_step_under_milestone(ms.id, "Ранжування").unwrap();
    pm.toggle_step_completed(st1.id, true).unwrap();

    // Idea 3: evolved across Turn 1 -> Turn 2 with carry-over
    let evolved = pm.create_idea("Зв’язок", "").unwrap();
    pm.set_project_aspects(evolved.id, &["control".into()]).unwrap();
    let e_done = pm.create_turn_step(evolved.id, "AT-команди").unwrap();
    let _e_todo = pm.create_turn_step(evolved.id, "Журнал дзвінків").unwrap();
    pm.toggle_step_completed(e_done.id, true).unwrap();
    pm.release_turn_and_start_next(evolved.id, "v0.1", "Дзвінки ожили", true, "Мости", "Signal")
        .unwrap();

    // Compile-time guarantee: ALL read APIs take immutable `&ProjectManager`!
    let ro: &ProjectManager = &pm;
    let summaries = ro.list_bubble_summaries().unwrap();
    assert_eq!(summaries.len(), 3);

    for s in &summaries {
        let p = ro.get_idea_passport(s.project_id).unwrap();
        assert_eq!(s.title, p.project.title);
        assert_eq!(
            s.aspect_keys,
            p.aspects.iter().map(|a| a.key.clone()).collect::<Vec<_>>()
        );
        assert_eq!(
            s.primary_aspect_title,
            p.aspects.first().map(|a| a.title.clone())
        );
        assert_eq!(
            s.primary_color_hex,
            p.aspects.first().map(|a| a.color_hex.clone())
        );
        assert_eq!(s.active_turn_number, p.active_turn.turn_number);
        assert_eq!(s.completed_turns_count, p.completed_turns.len() as u32);
        assert_eq!(s.clarity, p.clarity);
        assert_eq!(s.nerve_power, p.nerve_power);
    }

    // Verify other read-only APIs on `&ProjectManager` too
    assert_eq!(ro.inspect_turn_release(spark.id).unwrap().turn_number, 1);
    assert!(ro.export_idea_passport_markdown(hybrid.id).unwrap().contains("Ксенор"));
    assert!(ro.export_markdown().unwrap().contains("Зв’язок"));
    assert!(!ro.search_all("переконань", 10).unwrap().is_empty());
}

#[test]
fn step3_batch_summaries_100_ideas_performance() {
    let mut pm = ProjectManager::open_in_memory().unwrap();
    let aspects = ["tool", "knowledge", "control", "daemon", "agent"];

    for i in 0..100usize {
        let idea = pm.create_idea(&format!("Ідея #{i:03}"), "Опис").unwrap();
        pm.set_project_aspects(idea.id, &[aspects[i % aspects.len()].into()])
            .unwrap();
        pm.save_idea_answer(
            idea.id,
            "tool.goal",
            "tool",
            "Головна задача",
            "Яка задача?",
            "Швидкий локальний інструмент без зайвого тертя",
        )
        .unwrap();
        pm.add_contour_item(idea.id, ContourKind::Capability, "Функція 1", None)
            .unwrap();
        let st = pm.create_turn_step(idea.id, "Крок 1").unwrap();
        if i % 2 == 0 {
            pm.toggle_step_completed(st.id, true).unwrap();
        }
    }

    let ro: &ProjectManager = &pm;
    let started = std::time::Instant::now();
    let summaries = ro.list_bubble_summaries().unwrap();
    let elapsed = started.elapsed();

    assert_eq!(summaries.len(), 100);
    // Batch GROUP BY aggregation must stay blazing fast even in unoptimized debug builds!
    assert!(
        elapsed.as_millis() < 50,
        "list_bubble_summaries() for 100 ideas took {} ms (expected < 50 ms)",
        elapsed.as_millis()
    );
}

#[test]
fn step4_json_v2_lossless_roundtrip_fts5_and_starter_kit() {
    let mut pm1 = ProjectManager::open_in_memory().unwrap();

    // Custom aspect + custom question
    let custom = pm1
        .upsert_aspect(
            None,
            "Апаратний міст",
            "З’єднує фізичний пристрій із ПК",
            "GSM-модем",
            "#FF9955",
        )
        .unwrap();
    let custom_q = pm1
        .upsert_aspect_question(
            &custom.key,
            None,
            "Канал зв’язку",
            "Через який протокол працює пристрій?",
            "USB-Serial / SIP",
            1,
        )
        .unwrap();

    // Rich Idea spanning Turn 1 -> Turn 2 with all v5 fields populated
    let idea = pm1
        .create_idea("Ксенор-Зв’язок", "Єдиний локальний хаб")
        .unwrap();
    pm1.set_project_aspects(idea.id, &["knowledge".into(), custom.key.clone()])
        .unwrap();
    pm1.save_idea_answer(
        idea.id,
        "knowledge.position",
        "knowledge",
        "Позиція / Що зберігає",
        "Що зберігає?",
        "ЗАШИФРОВАНИЙ особистий граф думок і контактів",
    )
    .unwrap();
    pm1.save_idea_answer(
        idea.id,
        &custom_q.question_key,
        &custom.key,
        &custom_q.passport_label,
        &custom_q.prompt,
        "Локальний SIP-шлюз без хмарних серверів",
    )
    .unwrap();

    let an = pm1
        .create_analogue(
            idea.id,
            "KDE Connect",
            "Швидкий набір",
            "Немає історії рішень",
            "Власна локальна пам’ять",
        )
        .unwrap();
    let cap_now = pm1
        .add_contour_item(idea.id, ContourKind::Capability, "Локальний виклик", Some(an.id))
        .unwrap();
    let cap_later = pm1
        .add_contour_item(idea.id, ContourKind::Capability, "Відеодзвінки", None)
        .unwrap();
    pm1.set_contour_bucket(cap_later.id, ContourBucket::Future)
        .unwrap();
    pm1.add_contour_item(idea.id, ContourKind::Taboo, "Жодної телеметрії", None)
        .unwrap();
    pm1.add_contour_item(idea.id, ContourKind::Edge, "Працює повністю офлайн", None)
        .unwrap();

    let step_done = pm1.convert_capability_to_step(cap_now.id).unwrap();
    pm1.toggle_step_completed(step_done.id, true).unwrap();

    let ms = pm1.create_turn_milestone(idea.id, "Ядро протоколу").unwrap();
    let sub_todo = pm1
        .create_step_under_milestone(ms.id, "Підняти сокет")
        .unwrap();

    let d_res = pm1
        .create_dilemma(
            idea.id,
            "Сховище?",
            vec![
                DilemmaOption::new("SQLite WAL", "Один файл", "Потрібні міграції"),
                DilemmaOption::new("PostgreSQL", "Потужно", "Окремий демон"),
            ],
        )
        .unwrap();
    pm1.resolve_dilemma(d_res.id, &d_res.options[0].id, "Нуль налаштувань")
        .unwrap();
    pm1.create_dilemma(
        idea.id,
        "RPC між модулями?",
        vec![
            DilemmaOption::new("gRPC", "Типізовано", "Більше кодогенерації"),
            DilemmaOption::new("Unix JSON-RPC", "Просто", "Менше магії"),
        ],
    )
    .unwrap();

    // Release Turn 1 -> Turn 2 with carry-over + set Turn 2 solo-companion markers
    let t2 = pm1
        .release_turn_and_start_next(
            idea.id,
            "v0.1",
            "Базові дзвінки ожили",
            true,
            "Мости та інтеграція",
            "Зв’язати з іншими модулями",
        )
        .unwrap();
    pm1.update_turn_resume_note(t2.id, "Зупинився на перевірці рукостискання")
        .unwrap();
    pm1.update_turn_alive_meta(t2.id, "Можу надіслати тестовий пакет і отримати відповідь", "v0.2")
        .unwrap();
    pm1.set_turn_focus_step(t2.id, Some(sub_todo.id)).unwrap();

    // 1. Export JSON v2 snapshot from immutable `&ProjectManager`
    let ro1: &ProjectManager = &pm1;
    let json = ro1.export_json().unwrap();
    let parsed: pm_core::SpaceSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.format, pm_core::SNAPSHOT_FORMAT);
    assert_eq!(parsed.version, pm_core::SNAPSHOT_VERSION);
    assert_eq!(parsed.ideas_count, 1);

    // 2. Import into a brand-new empty DB -> 100% lossless round-trip!
    let mut pm2 = ProjectManager::open_in_memory().unwrap();
    let rep1 = pm2.import_json(&json).unwrap();
    assert_eq!(rep1.ideas_imported, 1);
    assert_eq!(rep1.ideas_skipped_existing, 0);
    assert_eq!(rep1.turns_imported, 2);
    assert_eq!(rep1.answers_imported, 2);
    assert_eq!(rep1.dilemmas_imported, 2);

    let p1 = pm1.get_idea_passport(idea.id).unwrap();
    let p2 = pm2.get_idea_passport(idea.id).unwrap();
    assert_eq!(p1, p2);

    // 3. Re-importing the exact same snapshot deduplicates cleanly by UUIDv7!
    let rep2 = pm2.import_json(&json).unwrap();
    assert_eq!(rep2.ideas_imported, 0);
    assert_eq!(rep2.ideas_skipped_existing, 1);
    assert_eq!(rep2.nodes_imported, 0);
    assert_eq!(rep2.turns_imported, 0);
    assert_eq!(pm2.list_top_level_ideas().unwrap().len(), 1);

    // 4. Reject invalid JSON format cleanly
    assert!(pm2.import_json(r#"{"format":"other","version":1}"#).is_err());

    // 5. FTS5 search after import finds:
    //    - Cyrillic mid-word case-insensitive match ("шифров" matches "ЗАШИФРОВАНИЙ"!)
    //    - Unresolved dilemma option ("gRPC")
    //    - Turn version_tag ("v0.1") & resume_note ("рукостискання")
    assert!(!pm2.search_all("шифров", 10).unwrap().is_empty());
    assert!(!pm2.search_all("gRPC", 10).unwrap().is_empty());
    assert!(!pm2.search_all("v0.1", 10).unwrap().is_empty());
    assert!(!pm2.search_all("рукостискання", 10).unwrap().is_empty());

    // 6. Starter Kit (`SPEC.md` + `TASKS.md`) export on `&ProjectManager`
    let tmp = tempdir().unwrap();
    let ro2: &ProjectManager = &pm2;
    let (spec_path, tasks_path) = ro2
        .write_idea_starter_kit_to_dir(idea.id, tmp.path())
        .unwrap();
    let spec_txt = std::fs::read_to_string(spec_path).unwrap();
    let tasks_txt = std::fs::read_to_string(tasks_path).unwrap();

    assert!(spec_txt.contains("# SPEC — Ксенор-Зв’язок"));
    assert!(spec_txt.contains("Жодної телеметрії"));
    assert!(spec_txt.contains("SQLite WAL"));
    assert!(spec_txt.contains("Відеодзвінки"));

    assert!(tasks_txt.contains("# TASKS — Ксенор-Зв’язок"));
    assert!(tasks_txt.contains("★ Фокус на сьогодні"));
    assert!(tasks_txt.contains("Підняти сокет"));
    assert!(tasks_txt.contains("Зупинився на перевірці рукостискання"));
    assert!(tasks_txt.contains("[v0.1]"));
}

#[test]
fn step5_question_bank_54_topic_dedup_challenge_deck_bricks_and_heuristics() {
    let mut pm = ProjectManager::open_in_memory().unwrap();

    // 1. Verify full 54-question catalog (42 aspect questions + 12 challenge cards)
    let aspects = pm.list_aspects().unwrap();
    assert_eq!(aspects.len(), 7);
    let mut aspect_q_count = 0usize;
    for a in &aspects {
        let qs = pm.list_aspect_questions(&a.key).unwrap();
        assert_eq!(qs.len(), 6, "Aspect {} must have 6 questions", a.key);
        aspect_q_count += qs.len();
    }
    assert_eq!(aspect_q_count, 42);

    let idea = pm.create_idea("Щоденник-Знань", "").unwrap();
    let all_cards = pm.list_challenge_cards(idea.id).unwrap();
    assert_eq!(all_cards.len(), 12);
    assert_eq!(all_cards.iter().filter(|c| c.scope == "stress").count(), 6);
    assert_eq!(all_cards.iter().filter(|c| c.scope == "turn").count(), 3);
    assert_eq!(all_cards.iter().filter(|c| c.scope == "tech").count(), 3);
    assert_eq!(aspect_q_count + all_cards.len(), 54);

    // 2. Smart `topic_group` deduplication on hybrid: `tool` + `knowledge`
    pm.set_project_aspects(idea.id, &["tool".into(), "knowledge".into()])
        .unwrap();
    let pool = pm.get_project_question_pool(idea.id).unwrap();
    let t1_keys: Vec<&str> = pool
        .iter()
        .filter(|q| q.tier == 1)
        .map(|q| q.question_key.as_str())
        .collect();
    // Primary `tool` gives `purpose` + `core_loop`; secondary `knowledge` adds ONLY `foundation`
    // (`knowledge.position` shares `purpose` -> shifted smoothly to Tier 2!)
    assert_eq!(t1_keys, vec!["tool.goal", "tool.scenario", "knowledge.foundation"]);
    assert!(
        pool.iter()
            .any(|q| q.question_key == "knowledge.position" && q.tier == 2)
    );

    // Batch summary parity matches deduplicated Tier-1 core_total = 3!
    let summary = pm.list_bubble_summaries().unwrap().remove(0);
    let passport = pm.get_idea_passport(idea.id).unwrap();
    assert_eq!(summary.clarity, passport.clarity);
    assert_eq!(summary.clarity.core_total, 3);

    // 3. Explicit Primary Aspect promotion flips Wave-1 priority without dropping `tool`
    let reordered = pm.set_primary_project_aspect(idea.id, "knowledge").unwrap();
    assert_eq!(reordered[0].key, "knowledge");
    assert_eq!(reordered[1].key, "tool");
    let pool2 = pm.get_project_question_pool(idea.id).unwrap();
    let t1_keys2: Vec<&str> = pool2
        .iter()
        .filter(|q| q.tier == 1)
        .map(|q| q.question_key.as_str())
        .collect();
    assert_eq!(
        t1_keys2,
        vec!["knowledge.position", "knowledge.foundation", "tool.scenario"]
    );

    // 4. On-demand Challenge Deck draw + answering crystallizes into Pool & Passport
    let card1 = pm
        .draw_next_challenge_card(idea.id, Some("stress"))
        .unwrap()
        .expect("First stress card must exist");
    assert_eq!(card1.card_key, "stress.anti_notepad");

    pm.save_idea_answer(
        idea.id,
        &card1.card_key,
        &card1.scope,
        &card1.passport_label,
        &card1.prompt,
        "Миттєвий FTS5-пошук по тисячі думок і зв’язок із вітками реалізації",
    )
    .unwrap();
    let card2 = pm
        .draw_next_challenge_card(idea.id, Some("stress"))
        .unwrap()
        .expect("Second stress card must advance");
    assert_eq!(card2.card_key, "stress.first_week");

    let pool_with_card = pm.get_project_question_pool(idea.id).unwrap();
    assert!(
        pool_with_card
            .iter()
            .any(|q| q.question_key == "stress.anti_notepad" && q.tier == 3)
    );

    // 5. LEGO Experience Bricks auto-filter already-applied items
    let bricks_before = pm.list_experience_bricks(idea.id).unwrap();
    assert!(!bricks_before.capabilities.is_empty());
    assert!(!bricks_before.taboos.is_empty());
    assert!(!bricks_before.dilemmas.is_empty());
    assert!(!bricks_before.steps.is_empty());

    let chosen_cap = bricks_before.capabilities[0].clone();
    pm.add_contour_item(idea.id, ContourKind::Capability, &chosen_cap, None)
        .unwrap();
    let bricks_after = pm.list_experience_bricks(idea.id).unwrap();
    assert!(!bricks_after.capabilities.contains(&chosen_cap));

    // 6. Core heuristics (`evaluate_answer_depth`, `compute_clarity_ratio`, `build_bubble_caption`)
    let first_q = &pool2[0];
    let short_hint = pm_core::evaluate_answer_depth(first_q, "нотатки");
    assert!(!short_hint.is_clear);
    assert!(!short_hint.message.is_empty());

    let rich_hint = pm_core::evaluate_answer_depth(
        first_q,
        "Особиста база життєвих принципів із миттєвим пошуком та історією змін",
    );
    assert!(rich_hint.is_clear);

    let ratio = pm_core::compute_clarity_ratio(&summary.clarity);
    assert!((0.0..=1.0).contains(&ratio));
    assert!(!pm_core::build_bubble_caption(&summary).is_empty());
    assert_eq!(
        pm_core::next_recommended_question(&pool2),
        Some("knowledge.position".to_string())
    );
}
