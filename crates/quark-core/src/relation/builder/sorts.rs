//! Spells user sort terms and total all-column tie-breaks for generic SQL targets.

use crate::error::{ApiError, ApiResult};
use crate::relation::request::{Direction, QueryRequest};
use crate::shared::columns::ColumnMeta;
use crate::shared::sql::quote_ident;

pub(super) fn terms(columns: &[ColumnMeta], request: &QueryRequest) -> ApiResult<Vec<String>> {
    let mut orders = Vec::with_capacity(request.sorts.len());
    for sort in &request.sorts {
        if !columns.iter().any(|meta| meta.name == sort.column) {
            return Err(ApiError::unprocessable("Invalid sort column"));
        }
        let direction = match sort.direction {
            Direction::Asc => "ASC",
            Direction::Desc => "DESC",
        };
        orders.push(format!("{} {direction}", quote_ident(&sort.column)));
    }
    Ok(orders)
}

pub(super) fn tie_breaks(columns: &[ColumnMeta]) -> impl Iterator<Item = String> + '_ {
    columns.iter().map(|meta| {
        let column = quote_ident(&meta.name);
        // Inherited collations can equate distinct strings; CHAR/TEXT describe as VARCHAR.
        if meta.type_name == "VARCHAR" {
            format!("{column} COLLATE \"binary\" ASC")
        } else {
            format!("{column} ASC")
        }
    })
}
