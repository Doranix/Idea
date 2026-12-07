use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::models::InsertPosition;

pub const RANK_STEP: f64 = 1024.0;
pub const MIN_RANK_GAP: f64 = 1e-9;

#[derive(Debug, Clone)]
pub struct RankedSibling {
    pub id: Uuid,
    pub rank: f64,
}

/// Fetches ordered siblings under a given `(parent_id, in_basket)` scope.
pub fn fetch_siblings(
    conn: &Connection,
    parent_id: Option<Uuid>,
    in_basket: bool,
) -> PmResult<Vec<RankedSibling>> {
    let parent_str = parent_id.map(|u| u.to_string());
    let basket_flag = i64::from(in_basket);

    let mut stmt = conn.prepare(
        "SELECT id, position_rank
         FROM nodes
         WHERE parent_id IS ?1 AND in_basket = ?2
         ORDER BY position_rank ASC, created_at ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![parent_str, basket_flag], |row| {
        let id_str: String = row.get(0)?;
        let rank: f64 = row.get(1)?;
        Ok((id_str, rank))
    })?;

    let mut out = Vec::new();
    for row in rows {
        let (id_str, rank) = row?;
        let id = Uuid::parse_str(&id_str)
            .map_err(|e| PmError::Validation(format!("Невалідний UUID у БД: {e}")))?;
        out.push(RankedSibling { id, rank });
    }
    Ok(out)
}

/// Computes the `position_rank` to append a new node at the end of its sibling group.
pub fn next_append_rank(
    conn: &Connection,
    parent_id: Option<Uuid>,
    in_basket: bool,
) -> PmResult<f64> {
    let parent_str = parent_id.map(|u| u.to_string());
    let basket_flag = i64::from(in_basket);
    let max_rank: Option<f64> = conn
        .query_row(
            "SELECT MAX(position_rank) FROM nodes WHERE parent_id IS ?1 AND in_basket = ?2",
            params![parent_str, basket_flag],
            |row| row.get(0),
        )
        .optional()?
        .flatten();

    Ok(match max_rank {
        Some(r) if r.is_finite() => r + RANK_STEP,
        _ => RANK_STEP,
    })
}

/// Computes a new rank for `moving_id` inside `siblings` (which may or may not already contain
/// `moving_id`) at `position`. Returns `(new_rank, needs_renormalize)`.
pub fn compute_target_rank(
    siblings: &[RankedSibling],
    moving_id: Uuid,
    position: InsertPosition,
) -> PmResult<(f64, bool)> {
    let others: Vec<&RankedSibling> = siblings.iter().filter(|s| s.id != moving_id).collect();
    if others.is_empty() {
        return Ok((RANK_STEP, false));
    }

    match position {
        InsertPosition::First => {
            let first = others[0].rank;
            if !first.is_finite() {
                return Ok((RANK_STEP, true));
            }
            Ok((first - RANK_STEP, false))
        }
        InsertPosition::Last => {
            let last = others[others.len() - 1].rank;
            if !last.is_finite() {
                return Ok((RANK_STEP, true));
            }
            Ok((last + RANK_STEP, false))
        }
        InsertPosition::After(anchor_id) => {
            let idx = others
                .iter()
                .position(|s| s.id == anchor_id)
                .ok_or(PmError::NotFound {
                    kind: "вузол-орієнтир",
                    id: anchor_id,
                })?;
            let prev = others[idx].rank;
            if idx + 1 == others.len() {
                Ok((prev + RANK_STEP, !prev.is_finite()))
            } else {
                let next = others[idx + 1].rank;
                Ok(midpoint_or_renorm(prev, next))
            }
        }
        InsertPosition::Before(anchor_id) => {
            let idx = others
                .iter()
                .position(|s| s.id == anchor_id)
                .ok_or(PmError::NotFound {
                    kind: "вузол-орієнтир",
                    id: anchor_id,
                })?;
            let next = others[idx].rank;
            if idx == 0 {
                Ok((next - RANK_STEP, !next.is_finite()))
            } else {
                let prev = others[idx - 1].rank;
                Ok(midpoint_or_renorm(prev, next))
            }
        }
    }
}

fn midpoint_or_renorm(prev: f64, next: f64) -> (f64, bool) {
    if !prev.is_finite() || !next.is_finite() {
        return (RANK_STEP, true);
    }
    let gap = next - prev;
    let mid = (prev + next) / 2.0;
    let needs_renorm = gap < MIN_RANK_GAP || mid <= prev || mid >= next || !mid.is_finite();
    (mid, needs_renorm)
}

/// Rewrites `position_rank` for all siblings in exact deterministic order (`1024.0, 2048.0, ...`).
/// Must be invoked inside an open SQLite transaction.
pub fn renormalize_sibling_ids(conn: &Connection, ordered_ids: &[Uuid]) -> PmResult<()> {
    let mut stmt = conn.prepare("UPDATE nodes SET position_rank = ?1 WHERE id = ?2")?;
    for (idx, id) in ordered_ids.iter().enumerate() {
        let rank = ((idx + 1) as f64) * RANK_STEP;
        stmt.execute(params![rank, id.to_string()])?;
    }
    Ok(())
}

/// Builds the exact post-move ordered slice of sibling IDs so renormalization preserves exact intent.
pub fn build_ordered_ids_after_move(
    siblings: &[RankedSibling],
    moving_id: Uuid,
    position: InsertPosition,
) -> PmResult<Vec<Uuid>> {
    let mut ids: Vec<Uuid> = siblings
        .iter()
        .filter(|s| s.id != moving_id)
        .map(|s| s.id)
        .collect();

    match position {
        InsertPosition::First => ids.insert(0, moving_id),
        InsertPosition::Last => ids.push(moving_id),
        InsertPosition::After(anchor_id) => {
            let idx = ids
                .iter()
                .position(|&id| id == anchor_id)
                .ok_or(PmError::NotFound {
                    kind: "вузол-орієнтир",
                    id: anchor_id,
                })?;
            ids.insert(idx + 1, moving_id);
        }
        InsertPosition::Before(anchor_id) => {
            let idx = ids
                .iter()
                .position(|&id| id == anchor_id)
                .ok_or(PmError::NotFound {
                    kind: "вузол-орієнтир",
                    id: anchor_id,
                })?;
            ids.insert(idx, moving_id);
        }
    }
    Ok(ids)
}
