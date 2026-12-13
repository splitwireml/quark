//! Lists a database's datasets and describes the columns of a relation.

use duckdb::{Connection, ToSql};
use serde::Serialize;

use crate::shared::columns::ColumnMeta;
use crate::shared::ids::dataset_id;

/// One table or view in an engine, as listed by `GET /datasets`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatasetInfo {
    pub id: String,
    pub name: String,
    pub schema: String,
    #[serde(rename = "type")]
    pub kind: String,
}

/// Marks a workbook node's view of a sheet, followed by the attached cache's quoted alias. The
/// sheet is listed as a `TABLE`, as it was when nodes copied it into memory (SPL-24 T10), but only
/// while that cache is attached in this engine: a user's own view carrying the comment stays a
/// `VIEW`.
pub(crate) const SHEET_VIEW: &str = "quark:sheet:";

/// Lists user tables and views, ordered by schema then name.
pub fn datasets(conn: &Connection) -> duckdb::Result<Vec<DatasetInfo>> {
    // The attached columnar caches hold the same rows as the views over them. A view of this
    // database whose comment starts with `SHEET_VIEW` brings the comment back, to be checked below.
    // Both statements are cached per connection: planning, not the catalog scan, is their cost.
    let mut statement = conn.prepare_cached(
        "SELECT schema_name, table_name, 'TABLE', NULL FROM duckdb_tables()
         WHERE NOT internal AND schema_name NOT IN ('information_schema', 'pg_catalog', 'quark_results')
           AND NOT regexp_full_match(database_name, 'cache_[0-9a-f]{16}')
         UNION ALL
         SELECT schema_name, view_name, 'VIEW',
                CASE WHEN database_name = current_database() AND starts_with(comment, ?)
                     THEN comment END
         FROM duckdb_views()
         WHERE NOT internal AND schema_name NOT IN ('information_schema', 'pg_catalog', 'quark_results')
           AND NOT regexp_full_match(database_name, 'cache_[0-9a-f]{16}')
         ORDER BY 1, 2",
    )?;
    let rows = statement
        .query_map([SHEET_VIEW], |row| {
            let schema: String = row.get(0)?;
            let name: String = row.get(1)?;
            let info = DatasetInfo {
                id: dataset_id(&schema, &name),
                name,
                schema,
                kind: row.get(2)?,
            };
            Ok((info, row.get::<_, Option<String>>(3)?))
        })?
        .collect::<duckdb::Result<Vec<_>>>()?;
    // Only an engine with a sheet comment pays for the catalog list (SPL-24 T10, L132).
    let caches: Vec<String> = if rows.iter().any(|(_, comment)| comment.is_some()) {
        conn.prepare_cached(
            "SELECT database_name FROM duckdb_databases()
             WHERE regexp_full_match(database_name, 'cache_[0-9a-f]{16}')",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<duckdb::Result<_>>()?
    } else {
        Vec::new()
    };
    Ok(rows
        .into_iter()
        .map(|(mut info, comment)| {
            let attached = comment.as_deref().and_then(|comment| {
                comment
                    .strip_prefix(SHEET_VIEW)?
                    .strip_prefix('"')?
                    .strip_suffix('"')
            });
            if attached.is_some_and(|alias| caches.iter().any(|cache| cache == alias)) {
                info.kind = "TABLE".to_owned();
            }
            info
        })
        .collect())
}

/// Column names and types of `relation`, which may contain `?` placeholders bound from `params`.
pub fn describe(
    conn: &Connection,
    relation: &str,
    params: &[&dyn ToSql],
) -> duckdb::Result<Vec<ColumnMeta>> {
    let mut statement = conn.prepare(&format!("DESCRIBE SELECT * FROM {relation}"))?;
    statement
        .query_map(params, |row| {
            Ok(ColumnMeta {
                name: row.get(0)?,
                type_name: row.get(1)?,
            })
        })?
        .collect()
}

#[cfg(test)]
mod tests;
