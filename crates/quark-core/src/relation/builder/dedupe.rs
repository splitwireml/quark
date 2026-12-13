//! Hidden dedupe positions and late fetching of only the cached rows kept on a page.

use crate::shared::columns::ColumnMeta;
use crate::shared::sql::quote_ident;

pub(super) fn position(columns: &[ColumnMeta]) -> String {
    let mut position = "__quark_position".to_owned();
    while columns
        .iter()
        .any(|meta| meta.name.eq_ignore_ascii_case(&position))
    {
        position.push('_');
    }
    quote_ident(&position)
}

pub(super) fn cached(
    table: &str,
    columns: &[ColumnMeta],
    position: &str,
    filters: &str,
    qualify: &str,
    order: &str,
) -> (String, String, String) {
    let kept = format!("SELECT rowid AS {position} FROM {table}{filters}{qualify}");
    // An unsorted cache scan already follows insertion order; sort only the fetched page.
    let page_order = if qualify.is_empty() && order == format!("{position} ASC") {
        String::new()
    } else {
        format!(" ORDER BY {order}")
    };
    let page = fetch(
        table,
        columns,
        &format!("{kept}{page_order} LIMIT ? OFFSET ?"),
    );
    // Limit the narrow rowids before fetching payloads, including when nearly every key is unique.
    (
        fetch(table, columns, &kept),
        format!("SELECT * EXCLUDE ({position}) FROM {page} ORDER BY {order}"),
        kept,
    )
}

/// Fetches payloads only for the supplied cached rowids (a query or a bounded numeric list).
pub(crate) fn fetch(table: &str, columns: &[ColumnMeta], rows: &str) -> String {
    let position = position(columns);
    let select = columns
        .iter()
        .map(|meta| quote_ident(&meta.name))
        .collect::<Vec<_>>()
        .join(", ");
    format!("(SELECT rowid AS {position}, {select} FROM {table} WHERE rowid IN ({rows}))")
}
