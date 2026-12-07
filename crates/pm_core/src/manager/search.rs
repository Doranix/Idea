use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::error::PmResult;
use crate::evolution::DilemmaOption;
use crate::manager::{ProjectManager, parse_uuid};
use crate::models::{SearchDocKind, SearchHit};

/// Builds an FTS5 prefix match expression from arbitrary user input (supports Ukrainian Cyrillic).
pub(crate) fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

pub(crate) fn upsert_doc(
    conn: &Connection,
    doc_id: Uuid,
    kind: SearchDocKind,
    project_id: Option<Uuid>,
    title: &str,
    body: &str,
) -> PmResult<()> {
    let doc_id_str = doc_id.to_string();
    let kind_str = kind.as_str();
    let proj_str = project_id.map(|u| u.to_string()).unwrap_or_default();

    conn.execute(
        "DELETE FROM search_index WHERE doc_id = ?1 AND doc_kind = ?2",
        params![doc_id_str, kind_str],
    )?;
    conn.execute(
        "INSERT INTO search_index (doc_id, doc_kind, project_id, title, body)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![doc_id_str, kind_str, proj_str, title, body],
    )?;
    Ok(())
}

pub(crate) fn delete_doc(conn: &Connection, doc_id: Uuid, kind: SearchDocKind) -> PmResult<()> {
    conn.execute(
        "DELETE FROM search_index WHERE doc_id = ?1 AND doc_kind = ?2",
        params![doc_id.to_string(), kind.as_str()],
    )?;
    Ok(())
}

impl ProjectManager {
    /// Completely rebuilds the FTS5 search index from all live canonical tables.
    pub fn rebuild_search_index(&self) -> PmResult<()> {
        let tx = self.conn.unchecked_transaction()?;
        rebuild_search_index_tx(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Performs full-text search across all indexed ideas, steps, answers, analogues, contour,
    /// dilemmas, and evolution turns.
    pub fn search_all(&self, query: &str, limit: usize) -> PmResult<Vec<SearchHit>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let limit_i64 = limit.max(1) as i64;
        let mut hits = Vec::new();

        if let Some(fts_expr) = build_fts_query(trimmed) {
            let mut stmt = self.conn.prepare(
                "SELECT doc_id, doc_kind, project_id, title,
                        snippet(search_index, 4, '[', ']', '...', 16)
                 FROM search_index
                 WHERE search_index MATCH ?1
                 ORDER BY bm25(search_index, 0.0, 0.0, 0.0, 3.0, 1.0)
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![fts_expr, limit_i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;

            for row in rows {
                let (doc_id_s, kind_s, proj_s, title, snippet) = row?;
                let doc_id = parse_uuid(&doc_id_s)?;
                let project_id = if proj_s.is_empty() {
                    None
                } else {
                    Some(parse_uuid(&proj_s)?)
                };
                hits.push(SearchHit {
                    doc_id,
                    kind: SearchDocKind::from_db(&kind_s),
                    project_id,
                    title,
                    snippet,
                });
            }
        }

        // Fallback substring match for mid-word Ukrainian Cyrillic queries (FTS5 unicode61 only
        // matches word prefixes, and SQLite's built-in `lower()` is ASCII-only — so we match in
        // Rust with full Unicode case-folding!).
        if hits.is_empty() {
            let needle = trimmed.to_lowercase();
            let mut stmt = self.conn.prepare(
                "SELECT doc_id, doc_kind, project_id, title, body FROM search_index",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            for row in rows {
                let (doc_id_s, kind_s, proj_s, title, body) = row?;
                if !title.to_lowercase().contains(&needle)
                    && !body.to_lowercase().contains(&needle)
                {
                    continue;
                }
                let doc_id = parse_uuid(&doc_id_s)?;
                let project_id = if proj_s.is_empty() {
                    None
                } else {
                    Some(parse_uuid(&proj_s)?)
                };
                let snippet: String = body.chars().take(120).collect();
                hits.push(SearchHit {
                    doc_id,
                    kind: SearchDocKind::from_db(&kind_s),
                    project_id,
                    title,
                    snippet,
                });
                if hits.len() >= limit.max(1) {
                    break;
                }
            }
        }

        Ok(hits)
    }
}

/// Rebuilds the entire FTS5 `search_index` from all canonical tables (`nodes` + evolution data).
pub(crate) fn rebuild_search_index_tx(conn: &Connection) -> PmResult<()> {
    conn.execute("DELETE FROM search_index", [])?;

    // 1. All nodes mapped to their enclosing project_id
    {
        let mut stmt = conn.prepare(
            "WITH RECURSIVE proj_owner(node_id, anc_id, anc_parent, anc_type, depth) AS (
                SELECT id, id, parent_id, node_type, 0 FROM nodes
                UNION ALL
                SELECT p.node_id, n.id, n.parent_id, n.node_type, p.depth + 1
                FROM proj_owner p
                JOIN nodes n ON n.id = p.anc_parent
                WHERE p.anc_type != 'project'
             )
             SELECT n.id,
                    COALESCE(
                        (SELECT po.anc_id FROM proj_owner po
                         WHERE po.node_id = n.id AND po.anc_type = 'project'
                         ORDER BY po.depth ASC LIMIT 1),
                        ''
                    ) AS project_id,
                    n.title,
                    n.short_description
             FROM nodes n",
        )?;
        let collected: Vec<(String, String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        for (id, proj, title, desc) in collected {
            conn.execute(
                "INSERT INTO search_index (doc_id, doc_kind, project_id, title, body)
                 VALUES (?1, 'node', ?2, ?3, ?4)",
                params![id, proj, title, desc],
            )?;
        }
    }

    // 2. All top-level ideas' canonical evolution content (answers, contour, analogues, dilemmas, turns)
    let projects: Vec<(String, String)> = {
        let mut stmt =
            conn.prepare("SELECT id, title FROM nodes WHERE node_type = 'project'")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?
    };

    for (pid, title) in projects {
        let body = collect_evolution_search_body(conn, &pid)?;
        if !body.is_empty() {
            conn.execute(
                "INSERT INTO search_index (doc_id, doc_kind, project_id, title, body)
                 VALUES (?1, ?2, ?1, ?3, ?4)",
                params![pid, SearchDocKind::IdeaEvolution.as_str(), title, body],
            )?;
        }
    }

    Ok(())
}

/// Gathers all searchable evolution text for one project inside an open connection or transaction.
pub(crate) fn collect_evolution_search_body(conn: &Connection, project_id: &str) -> PmResult<String> {
    let mut parts: Vec<String> = Vec::new();

    {
        let mut stmt = conn.prepare(
            "SELECT passport_label, answer_text FROM idea_answers WHERE project_id = ?1",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (label, ans) = r?;
            if !ans.trim().is_empty() {
                parts.push(label);
                parts.push(ans);
            }
        }
    }

    {
        let mut stmt =
            conn.prepare("SELECT text FROM idea_contour_items WHERE project_id = ?1")?;
        for r in stmt.query_map([project_id], |r| r.get::<_, String>(0))? {
            parts.push(r?);
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT name, take_good, reject_bad, my_edge FROM idea_analogues WHERE project_id = ?1",
        )?;
        for r in stmt.query_map([project_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })? {
            let (n, t, rej, e) = r?;
            parts.extend([n, t, rej, e]);
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT ad.title
             FROM project_aspects pa
             JOIN aspect_definitions ad ON ad.key = pa.aspect_key
             WHERE pa.project_id = ?1",
        )?;
        for r in stmt.query_map([project_id], |r| r.get::<_, String>(0))? {
            parts.push(r?);
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT question, options_json, chosen_option, rationale FROM idea_dilemmas WHERE project_id = ?1",
        )?;
        for r in stmt.query_map([project_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })? {
            let (q, opts_json, ch, rat) = r?;
            parts.extend([q, ch, rat]);
            if let Ok(opts) = serde_json::from_str::<Vec<DilemmaOption>>(&opts_json) {
                for opt in opts {
                    parts.extend([opt.label, opt.pros, opt.cost]);
                }
            }
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT title, goal, summary, alive_criteria, version_tag, resume_note FROM idea_turns WHERE project_id = ?1",
        )?;
        for r in stmt.query_map([project_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })? {
            let (t, g, s, ac, vt, rn) = r?;
            parts.extend([t, g, s, ac, vt, rn]);
        }
    }

    Ok(parts
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n"))
}
