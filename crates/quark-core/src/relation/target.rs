//! Resolves a dataset id or a SQL text to the relation, columns and parameters a query runs over.

use duckdb::Connection;
use serde_json::Value;

use super::describe::{SHEET_VIEW, datasets, describe};
use super::guard::parse_select;
use crate::error::{ApiError, ApiResult};
use crate::shared::columns::ColumnMeta;
use crate::shared::sql::quote_ident;

mod projection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Dataset(String),
    Sql(String),
}

/// What a target resolves to before the request's filters and sorts are applied.
pub(crate) struct Resolved {
    pub(crate) table: String,
    pub(crate) display_table: String,
    pub(crate) columns: Vec<ColumnMeta>,
    /// Table or cached projection carrying physical rowids for dedupe, sorts or filters.
    pub(crate) rowid_table: Option<String>,
    /// Parameters for placeholders inside `table`, bound before the filters'.
    pub(crate) lead: Vec<Value>,
    /// The `sql` to report when the request adds no filters, sorts or dedupe.
    pub(crate) plain_sql: Option<String>,
    pub(crate) error_prefix: &'static str,
}

pub(crate) fn internal(_: duckdb::Error) -> ApiError {
    ApiError::internal("Internal error")
}

/// DuckDB parser failures mean the text is not a single SELECT; anything else is a bad query.
pub(crate) fn describe_error(error: duckdb::Error) -> ApiError {
    let text = error.to_string();
    if text.starts_with("Parser Error") {
        ApiError::unprocessable("SQL accepts only one read-only SELECT query")
    } else {
        ApiError::unprocessable(format!("Invalid SQL query: {text}"))
    }
}

pub(crate) fn resolve(conn: &Connection, target: &Target) -> ApiResult<Resolved> {
    resolve_query(conn, target, false, false, false)
}

pub(crate) fn resolve_query(
    conn: &Connection,
    target: &Target,
    dedupe: bool,
    sorted: bool,
    filtered: bool,
) -> ApiResult<Resolved> {
    match target {
        Target::Dataset(id) => {
            let item = datasets(conn)
                .map_err(internal)?
                .into_iter()
                .find(|item| item.id == *id)
                .ok_or_else(|| ApiError::not_found("Dataset not found"))?;
            let table = format!("{}.{}", quote_ident(&item.schema), quote_ident(&item.name));
            let columns = describe(conn, &table, &[]).map_err(internal)?;
            // A real column named rowid shadows DuckDB's physical row id.
            let rowid_table = if (dedupe || sorted || filtered)
                && !columns
                    .iter()
                    .any(|meta| meta.name.eq_ignore_ascii_case("rowid"))
            {
                match item.kind.as_str() {
                    "VIEW" => cache_table(conn, &item.schema, &item.name)?,
                    "TABLE" if !dedupe && sorted => {
                        Some(sheet_table(conn, &item.schema, &item.name)?.unwrap_or(table.clone()))
                    }
                    _ => None,
                }
            } else {
                None
            };
            Ok(Resolved {
                display_table: table.clone(),
                table,
                columns,
                rowid_table,
                lead: Vec::new(),
                plain_sql: None,
                error_prefix: "Invalid filter value: ",
            })
        }
        Target::Sql(sql) => {
            let parsed = parse_select(conn, sql)?;
            let sql = sql.trim().to_owned();
            let columns = describe(conn, "query(?)", &[&sql]).map_err(describe_error)?;
            let mut resolved = Resolved {
                table: "query(?)".to_owned(),
                display_table: format!("({sql})"),
                columns,
                rowid_table: None,
                lead: vec![Value::String(sql.clone())],
                plain_sql: Some(sql.clone()),
                error_prefix: "Invalid SQL query: ",
            };
            if (dedupe || sorted || filtered)
                && !resolved
                    .columns
                    .iter()
                    .any(|meta| meta.name.eq_ignore_ascii_case("rowid"))
            {
                resolved.rowid_table = projection::cached(conn, parsed, &resolved.columns)?;
            }
            Ok(resolved)
        }
    }
}

fn cache_table(conn: &Connection, schema: &str, name: &str) -> ApiResult<Option<String>> {
    Ok(
        cache_hash(conn, schema, name, "quark:columnar:", ".main.data")?
            .map(|hash| format!("\"cache_{hash}\".main.data")),
    )
}

/// The cache table behind a workbook node's sheet view, whose rowids are the sheet's positions.
fn sheet_table(conn: &Connection, schema: &str, name: &str) -> ApiResult<Option<String>> {
    Ok(cache_hash(conn, schema, name, SHEET_VIEW, "")?
        .map(|hash| format!("\"cache_{hash}\".main.{}", quote_ident(name))))
}

/// The hash of the attached cache a view of the engine's own database reads, from the comment
/// Quark gave it: `<prefix>"cache_<hash>"<suffix>`.
fn cache_hash(
    conn: &Connection,
    schema: &str,
    name: &str,
    prefix: &str,
    suffix: &str,
) -> ApiResult<Option<String>> {
    let comment: Option<String> = conn
        .query_row(
            "SELECT max(v.comment) FROM duckdb_views() v JOIN duckdb_databases() d \
             ON v.comment = ? || '\"' || d.database_name || '\"' || ? \
             WHERE v.database_name = current_database() AND v.schema_name = ? AND v.view_name = ?",
            [prefix, suffix, schema, name],
            |row| row.get(0),
        )
        .map_err(internal)?;
    Ok(comment.and_then(|comment| {
        let hash = comment
            .strip_prefix(prefix)?
            .strip_prefix("\"cache_")?
            .strip_suffix(suffix)?
            .strip_suffix('"')?;
        (hash.len() == 16 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| hash.to_owned())
    }))
}

#[cfg(test)]
mod tests;
