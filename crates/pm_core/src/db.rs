use std::path::Path;
use std::time::Duration;

use chrono::Utc;
use rusqlite::{Connection, OpenFlags, backup, params};
use uuid::Uuid;

use crate::error::{PmError, PmResult};

pub const CURRENT_SCHEMA_VERSION: u32 = 6;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS nodes (
    id TEXT PRIMARY KEY NOT NULL,
    parent_id TEXT REFERENCES nodes(id) ON DELETE CASCADE,
    node_type TEXT NOT NULL CHECK (node_type IN ('project', 'milestone', 'step')),
    title TEXT NOT NULL,
    short_description TEXT NOT NULL DEFAULT '',
    in_basket INTEGER NOT NULL DEFAULT 0 CHECK (in_basket IN (0, 1)),
    is_completed INTEGER NOT NULL DEFAULT 0 CHECK (is_completed IN (0, 1)),
    position_rank REAL NOT NULL DEFAULT 1024.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (node_type = 'step' OR is_completed = 0),
    CHECK (in_basket = 0 OR (node_type = 'project' AND parent_id IS NULL))
);

CREATE INDEX IF NOT EXISTS idx_nodes_parent_rank
    ON nodes(parent_id, in_basket, position_rank, created_at, id);
CREATE INDEX IF NOT EXISTS idx_nodes_type
    ON nodes(node_type);

CREATE TABLE IF NOT EXISTS project_passports (
    node_id TEXT PRIMARY KEY NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    state TEXT NOT NULL DEFAULT 'idea'
        CHECK (state IN ('idea', 'design', 'in_progress', 'released', 'on_hold', 'archived')),
    previous_active_state TEXT NOT NULL DEFAULT 'idea'
        CHECK (previous_active_state IN ('idea', 'design', 'in_progress', 'released')),
    needs_backend INTEGER NOT NULL DEFAULT 0 CHECK (needs_backend IN (0, 1)),
    summary TEXT NOT NULL DEFAULT '',
    workflow_scenario TEXT NOT NULL DEFAULT '',
    scope_in TEXT NOT NULL DEFAULT '',
    scope_out TEXT NOT NULL DEFAULT '',
    architecture_notes TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS project_adrs (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    question TEXT NOT NULL,
    chosen_option TEXT NOT NULL,
    rejected_reasons TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'accepted' CHECK (status IN ('accepted', 'superseded')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_adrs_project
    ON project_adrs(project_id, created_at);

CREATE TABLE IF NOT EXISTS project_entities (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(project_id, name)
);

CREATE INDEX IF NOT EXISTS idx_entities_project
    ON project_entities(project_id);

CREATE TABLE IF NOT EXISTS entity_attributes (
    id TEXT PRIMARY KEY NOT NULL,
    entity_id TEXT NOT NULL REFERENCES project_entities(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    explanation TEXT NOT NULL DEFAULT '',
    data_type TEXT NOT NULL CHECK (data_type IN (
        'text', 'number', 'money', 'boolean', 'datetime', 'enum', 'file_or_image', 'reference'
    )),
    enum_options_json TEXT NOT NULL DEFAULT '[]',
    target_entity_id TEXT REFERENCES project_entities(id) ON DELETE SET NULL,
    is_required INTEGER NOT NULL DEFAULT 0 CHECK (is_required IN (0, 1)),
    is_unique INTEGER NOT NULL DEFAULT 0 CHECK (is_unique IN (0, 1)),
    position_rank REAL NOT NULL DEFAULT 1024.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_attrs_entity
    ON entity_attributes(entity_id, position_rank, created_at);

CREATE TABLE IF NOT EXISTS entity_relations (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    source_entity_id TEXT NOT NULL REFERENCES project_entities(id) ON DELETE CASCADE,
    target_entity_id TEXT NOT NULL REFERENCES project_entities(id) ON DELETE CASCADE,
    relation_kind TEXT NOT NULL CHECK (relation_kind IN ('one_to_one', 'one_to_many', 'many_to_many')),
    description TEXT NOT NULL DEFAULT '',
    source_attribute_id TEXT REFERENCES entity_attributes(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_relations_project
    ON entity_relations(project_id);
CREATE UNIQUE INDEX IF NOT EXISTS idx_relations_attr
    ON entity_relations(source_attribute_id)
    WHERE source_attribute_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS shared_modules (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'ready')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS project_module_links (
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    module_id TEXT NOT NULL REFERENCES shared_modules(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('uses', 'produces')),
    created_at TEXT NOT NULL,
    PRIMARY KEY (project_id, module_id, role)
);

CREATE INDEX IF NOT EXISTS idx_module_links_module
    ON project_module_links(module_id);

CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(
    doc_id UNINDEXED,
    doc_kind UNINDEXED,
    project_id UNINDEXED,
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);
"#;

const MIGRATION_V2: &str = r#"
CREATE TABLE IF NOT EXISTS project_quest_states (
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    stage TEXT NOT NULL CHECK (stage IN (
        'capabilities', 'scope', 'entities', 'architecture', 'plan', 'passport'
    )),
    resolution TEXT NOT NULL CHECK (resolution IN ('completed', 'skipped')),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (project_id, stage)
);
"#;

const MIGRATION_V3: &str = r#"
CREATE TABLE IF NOT EXISTS aspect_definitions (
    key TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    hint TEXT NOT NULL DEFAULT '',
    anchor_example TEXT NOT NULL DEFAULT '',
    color_hex TEXT NOT NULL DEFAULT '#D8B168',
    is_builtin INTEGER NOT NULL DEFAULT 0 CHECK (is_builtin IN (0, 1)),
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS aspect_questions (
    id TEXT PRIMARY KEY NOT NULL,
    aspect_key TEXT NOT NULL REFERENCES aspect_definitions(key) ON DELETE CASCADE,
    question_key TEXT NOT NULL UNIQUE,
    passport_label TEXT NOT NULL,
    prompt TEXT NOT NULL,
    placeholder TEXT NOT NULL DEFAULT '',
    tier INTEGER NOT NULL DEFAULT 1 CHECK (tier IN (1, 2)),
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_aspect_questions_aspect
    ON aspect_questions(aspect_key, tier, sort_order);

CREATE TABLE IF NOT EXISTS project_aspects (
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    aspect_key TEXT NOT NULL REFERENCES aspect_definitions(key) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    PRIMARY KEY (project_id, aspect_key)
);

CREATE TABLE IF NOT EXISTS idea_answers (
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    question_key TEXT NOT NULL,
    aspect_key TEXT NOT NULL DEFAULT '',
    passport_label TEXT NOT NULL DEFAULT '',
    question_prompt TEXT NOT NULL DEFAULT '',
    answer_text TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    PRIMARY KEY (project_id, question_key)
);

CREATE INDEX IF NOT EXISTS idx_idea_answers_project
    ON idea_answers(project_id);

CREATE TABLE IF NOT EXISTS idea_turns (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    turn_number INTEGER NOT NULL,
    title TEXT NOT NULL,
    goal TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed')),
    summary TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    completed_at TEXT,
    UNIQUE(project_id, turn_number)
);

CREATE INDEX IF NOT EXISTS idx_idea_turns_project
    ON idea_turns(project_id, turn_number);

CREATE TABLE IF NOT EXISTS idea_analogues (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    take_good TEXT NOT NULL DEFAULT '',
    reject_bad TEXT NOT NULL DEFAULT '',
    my_edge TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_idea_analogues_project
    ON idea_analogues(project_id);

CREATE TABLE IF NOT EXISTS idea_contour_items (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    turn_id TEXT REFERENCES idea_turns(id) ON DELETE SET NULL,
    kind TEXT NOT NULL CHECK (kind IN ('capability', 'taboo', 'edge')),
    text TEXT NOT NULL,
    source_analogue_id TEXT REFERENCES idea_analogues(id) ON DELETE SET NULL,
    linked_step_id TEXT REFERENCES nodes(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_idea_contour_project
    ON idea_contour_items(project_id, kind);

CREATE TABLE IF NOT EXISTS idea_dilemmas (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    turn_id TEXT REFERENCES idea_turns(id) ON DELETE SET NULL,
    question TEXT NOT NULL,
    options_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved')),
    chosen_option TEXT NOT NULL DEFAULT '',
    rationale TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_idea_dilemmas_project
    ON idea_dilemmas(project_id, status);

ALTER TABLE nodes ADD COLUMN turn_id TEXT REFERENCES idea_turns(id) ON DELETE SET NULL;
"#;

const MIGRATION_V4: &str = r#"
ALTER TABLE idea_turns ADD COLUMN alive_criteria TEXT NOT NULL DEFAULT '';
ALTER TABLE idea_turns ADD COLUMN version_tag TEXT NOT NULL DEFAULT '';
ALTER TABLE idea_turns ADD COLUMN resume_note TEXT NOT NULL DEFAULT '';
ALTER TABLE idea_turns ADD COLUMN focus_step_id TEXT REFERENCES nodes(id) ON DELETE SET NULL;
"#;

const MIGRATION_V5: &str = r#"
ALTER TABLE idea_contour_items ADD COLUMN bucket TEXT NOT NULL DEFAULT 'active_turn'
    CHECK (bucket IN ('active_turn', 'future'));
ALTER TABLE idea_dilemmas ADD COLUMN chosen_option_id TEXT NOT NULL DEFAULT '';
"#;

const MIGRATION_V6: &str = r#"
ALTER TABLE aspect_questions ADD COLUMN topic_group TEXT NOT NULL DEFAULT '';
ALTER TABLE aspect_questions ADD COLUMN followup_prompt TEXT NOT NULL DEFAULT '';
ALTER TABLE aspect_questions ADD COLUMN min_words INTEGER NOT NULL DEFAULT 6;
ALTER TABLE aspect_questions ADD COLUMN question_scope TEXT NOT NULL DEFAULT 'idea';

CREATE TABLE IF NOT EXISTS challenge_cards (
    card_key TEXT PRIMARY KEY NOT NULL,
    scope TEXT NOT NULL CHECK (scope IN ('stress', 'turn', 'tech')),
    passport_label TEXT NOT NULL,
    prompt TEXT NOT NULL,
    placeholder TEXT NOT NULL DEFAULT '',
    followup_prompt TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0
);
"#;

/// Applies required SQLite pragmas for every connection (SPEC v2.0 section 2).
pub fn configure_connection(conn: &Connection, enable_wal: bool) -> PmResult<()> {
    conn.busy_timeout(Duration::from_millis(5000))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    if enable_wal {
        let _mode: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| {
            row.get(0)
        })?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
    }
    Ok(())
}

/// Opens a file-backed SQLite database, enforces pragmas, and runs schema migrations.
pub fn open_file(path: &Path) -> PmResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    configure_connection(&conn, true)?;
    migrate(&conn)?;
    Ok(conn)
}

/// Opens an in-memory SQLite database with full schema (ideal for unit/integration tests).
pub fn open_in_memory() -> PmResult<Connection> {
    let conn = Connection::open_in_memory()?;
    configure_connection(&conn, false)?;
    migrate(&conn)?;
    Ok(conn)
}

/// Reads `PRAGMA user_version` and runs forward migrations atomically.
pub fn migrate(conn: &Connection) -> PmResult<()> {
    let mut version: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(PmError::UnsupportedSchemaVersion {
            found: version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }

    if version == 0 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(MIGRATION_V1)?;
        tx.pragma_update(None, "user_version", 1u32)?;
        tx.commit()?;
        version = 1;
    }

    if version == 1 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(MIGRATION_V2)?;
        tx.pragma_update(None, "user_version", 2u32)?;
        tx.commit()?;
        version = 2;
    }

    if version == 2 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(MIGRATION_V3)?;
        crate::evolution::seed_default_aspects(&tx)?;
        tx.pragma_update(None, "user_version", 3u32)?;
        tx.commit()?;
        version = 3;
    }

    if version == 3 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(MIGRATION_V4)?;
        migrate_v3_to_v4_data(&tx)?;
        crate::manager::search::rebuild_search_index_tx(&tx)?;
        tx.pragma_update(None, "user_version", 4u32)?;
        tx.commit()?;
        version = 4;
    }

    if version == 4 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(MIGRATION_V5)?;
        tx.pragma_update(None, "user_version", 5u32)?;
        tx.commit()?;
        version = 5;
    }

    if version == 5 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(MIGRATION_V6)?;
        crate::catalog::sync_builtin_catalog(&tx)?;
        tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
        tx.commit()?;
    }

    Ok(())
}

/// Non-destructively migrates legacy v1/v2/v3 user data into the single canonical v4 model:
/// - Unifies `in_basket` rows into the single idea space (`in_basket = 0`)
/// - Ensures every top-level idea has at least Turn 1 (`Виток 1: Основа`)
/// - Backfills `nodes.turn_id` for existing child milestones/steps whose `turn_id IS NULL`
/// - Migrates any legacy `project_adrs` -> `idea_dilemmas` (resolved)
/// - Migrates any unique non-empty legacy `project_passports` fields -> `idea_answers`
fn migrate_v3_to_v4_data(conn: &Connection) -> PmResult<()> {
    let now_str = Utc::now().to_rfc3339();

    // 1. Unify idea space (no hidden Basket vs Map split).
    conn.execute("UPDATE nodes SET in_basket = 0 WHERE in_basket != 0", [])?;

    // 2. Ensure every top-level idea has Turn 1.
    let project_ids: Vec<String> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM nodes WHERE parent_id IS NULL AND node_type = 'project'",
        )?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?
    };

    for pid in &project_ids {
        let has_turn: i64 = conn.query_row(
            "SELECT COUNT(*) FROM idea_turns WHERE project_id = ?1",
            [pid],
            |r| r.get(0),
        )?;
        if has_turn == 0 {
            let turn_id = Uuid::now_v7().to_string();
            conn.execute(
                "INSERT INTO idea_turns
                    (id, project_id, turn_number, title, goal, status, summary, created_at, completed_at)
                 VALUES (?1, ?2, 1, 'Основа', '', 'active', '', ?3, NULL)",
                params![turn_id, pid, now_str],
            )?;
        }
    }

    // 3. Backfill `turn_id` for existing untagged milestones/steps under each project's Turn 1.
    for pid in &project_ids {
        let turn1_id: Option<String> = conn
            .query_row(
                "SELECT id FROM idea_turns WHERE project_id = ?1 ORDER BY turn_number ASC LIMIT 1",
                [pid],
                |r| r.get(0),
            )
            .ok();
        if let Some(tid) = turn1_id {
            conn.execute(
                "WITH RECURSIVE sub(id) AS (
                    SELECT id FROM nodes WHERE parent_id = ?1
                    UNION ALL
                    SELECT n.id FROM nodes n JOIN sub s ON n.parent_id = s.id
                 )
                 UPDATE nodes
                 SET turn_id = ?2
                 WHERE id IN (SELECT id FROM sub) AND turn_id IS NULL",
                params![pid, tid],
            )?;
        }
    }

    // 4. Preserve legacy `project_adrs` inside `idea_dilemmas` (as resolved decisions).
    let has_adrs: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'project_adrs'",
        [],
        |r| r.get(0),
    )?;
    if has_adrs > 0 {
        let adrs: Vec<(String, String, String, String, String, String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT id, project_id, question, chosen_option, rejected_reasons, created_at, updated_at
                 FROM project_adrs",
            )?;
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        for (id, pid, question, chosen, rationale, created, updated) in adrs {
            let turn_id: Option<String> = conn
                .query_row(
                    "SELECT id FROM idea_turns WHERE project_id = ?1 ORDER BY turn_number ASC LIMIT 1",
                    [&pid],
                    |r| r.get(0),
                )
                .ok();
            let opts_json = serde_json::to_string(&vec![crate::evolution::DilemmaOption::new(
                chosen.clone(),
                "",
                "",
            )])
            .unwrap_or_else(|_| "[]".into());
            conn.execute(
                "INSERT OR IGNORE INTO idea_dilemmas
                    (id, project_id, turn_id, question, options_json, status, chosen_option, rationale, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'resolved', ?6, ?7, ?8, ?9)",
                params![id, pid, turn_id, question, opts_json, chosen, rationale, created, updated],
            )?;
        }
    }

    // 5. Preserve unique non-empty legacy `project_passports` fields inside `idea_answers`.
    let has_passports: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'project_passports'",
        [],
        |r| r.get(0),
    )?;
    if has_passports > 0 {
        let rows: Vec<(String, String, String, String, String, String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT node_id, summary, workflow_scenario, scope_in, scope_out, architecture_notes, updated_at
                 FROM project_passports",
            )?;
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };

        for (pid, summary, scenario, scope_in, scope_out, arch, updated) in rows {
            let existing_texts: Vec<String> = {
                let mut stmt = conn.prepare(
                    "SELECT answer_text FROM idea_answers WHERE project_id = ?1",
                )?;
                stmt.query_map([&pid], |r| r.get(0))?
                    .collect::<Result<Vec<_>, _>>()?
            };
            let fields = [
                ("legacy.summary", "Суть (збережено)", summary),
                ("legacy.scenario", "Сценарій (збережено)", scenario),
                ("legacy.scope_in", "Входить у v1 (збережено)", scope_in),
                ("legacy.scope_out", "Відсікаємо (збережено)", scope_out),
                ("legacy.architecture", "Архітектурні нотатки (збережено)", arch),
            ];
            for (q_key, label, value) in fields {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    continue;
                }
                // Avoid duplicating text that v3 previously synced into `project_passports.summary`.
                if existing_texts.iter().any(|t| t.trim() == trimmed) {
                    continue;
                }
                conn.execute(
                    "INSERT OR IGNORE INTO idea_answers
                        (project_id, question_key, aspect_key, passport_label, question_prompt, answer_text, updated_at)
                     VALUES (?1, ?2, 'legacy', ?3, ?3, ?4, ?5)",
                    params![pid, q_key, label, trimmed, updated],
                )?;
            }
        }
    }

    Ok(())
}

/// Validates an external `.db` or backup file before attaching or restoring:
/// checks SQLite integrity, schema version compatibility, and presence of core tables.
pub fn validate_database_file(path: &Path) -> PmResult<u32> {
    if !path.exists() {
        return Err(PmError::InvalidDatabaseFile(format!(
            "Файл не існує: {}",
            path.display()
        )));
    }

    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| PmError::InvalidDatabaseFile(e.to_string()))?;

    let integrity: String = conn
        .pragma_query_value(None, "integrity_check", |row| row.get(0))
        .map_err(|e| PmError::InvalidDatabaseFile(e.to_string()))?;

    if integrity.to_lowercase() != "ok" {
        return Err(PmError::InvalidDatabaseFile(format!(
            "Порушена цілісність SQLite: {integrity}"
        )));
    }

    let version: u32 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|e| PmError::InvalidDatabaseFile(e.to_string()))?;

    if version == 0 {
        return Err(PmError::InvalidDatabaseFile(
            "База даних порожня або не належить Менеджеру проєктів (user_version = 0)".into(),
        ));
    }

    if version > CURRENT_SCHEMA_VERSION {
        return Err(PmError::UnsupportedSchemaVersion {
            found: version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }

    let nodes_exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'nodes'",
        [],
        |row| row.get(0),
    )?;
    if nodes_exists == 0 {
        return Err(PmError::InvalidDatabaseFile(
            "Відсутня обов'язкова таблиця 'nodes'".into(),
        ));
    }

    Ok(version)
}

/// Performs a WAL-safe online backup of `src_conn` into `dest_path` using SQLite Online Backup API.
pub fn backup_connection_to(src_conn: &Connection, dest_path: &Path) -> PmResult<()> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Write into a temporary sibling file first, then atomically rename.
    let tmp_path = dest_path.with_extension("db.tmp-backup");
    if tmp_path.exists() {
        let _ = std::fs::remove_file(&tmp_path);
    }

    {
        let mut dst_conn = Connection::open(&tmp_path)?;
        let bk = backup::Backup::new(src_conn, &mut dst_conn)?;
        bk.run_to_completion(100, Duration::from_millis(5), None)?;
    }

    if dest_path.exists() {
        std::fs::remove_file(dest_path)?;
    }
    std::fs::rename(&tmp_path, dest_path)?;

    // Clean any residual WAL/SHM next to destination if an older DB lived there.
    remove_wal_sidecars(dest_path);
    Ok(())
}

/// Removes SQLite `-wal` and `-shm` sidecar files for a given `.db` path.
pub fn remove_wal_sidecars(db_path: &Path) {
    let mut wal = db_path.as_os_str().to_os_string();
    wal.push("-wal");
    let _ = std::fs::remove_file(wal);

    let mut shm = db_path.as_os_str().to_os_string();
    shm.push("-shm");
    let _ = std::fs::remove_file(shm);
}
