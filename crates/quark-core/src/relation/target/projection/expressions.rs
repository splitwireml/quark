//! Accepts only deterministic, row-wise expressions when carrying source positions.

use std::collections::BTreeSet;

use serde_json::Value;

use super::empty;

pub(super) fn plain_star(expr: &Value) -> bool {
    expr["class"] == "STAR"
        && expr["alias"] == ""
        && expr["relation_name"] == ""
        && expr["columns"] == false
        && expr["expr"].is_null()
        && [
            "exclude_list",
            "replace_list",
            "qualified_exclude_list",
            "rename_list",
        ]
        .iter()
        .all(|key| empty(&expr[key]))
}

pub(super) fn row_wise(value: &Value, functions: &mut BTreeSet<String>) -> bool {
    // Unknown expressions stay generic: evaluating them after row selection may change results.
    match value {
        Value::Array(items) => items.iter().all(|item| row_wise(item, functions)),
        Value::Object(fields) => {
            if value["alias"]
                .as_str()
                .is_some_and(|alias| alias.eq_ignore_ascii_case("rowid"))
            {
                return false;
            }
            if let Some(class) = value["class"].as_str() {
                match class {
                    "WINDOW" if source_number(value) => {}
                    "COLUMN_REF" => {
                        if value["column_names"].as_array().is_none_or(|names| {
                            names
                                .last()
                                .and_then(Value::as_str)
                                .is_none_or(|name| name.eq_ignore_ascii_case("rowid"))
                        }) {
                            return false;
                        }
                    }
                    "FUNCTION" => {
                        if (value["schema"] != ""
                            && !(value["schema"] == "main"
                                && value["function_name"] == "list_value"))
                            || value["catalog"] != ""
                            || value["distinct"] != false
                            || !value["filter"].is_null()
                            || !empty(&value["order_bys"]["orders"])
                            || value["export_state"] != false
                        {
                            return false;
                        }
                        let Some(name) = value["function_name"].as_str() else {
                            return false;
                        };
                        functions.insert(name.to_owned());
                    }
                    "OPERATOR"
                        if matches!(
                            value["type"].as_str(),
                            Some(
                                "OPERATOR_NOT"
                                    | "OPERATOR_IS_NULL"
                                    | "OPERATOR_IS_NOT_NULL"
                                    | "OPERATOR_COALESCE"
                                    | "COMPARE_IN"
                                    | "COMPARE_NOT_IN"
                            )
                        ) => {}
                    "CONSTANT" | "CAST" | "CASE" | "COMPARISON" | "CONJUNCTION" | "BETWEEN" => {}
                    _ => return false,
                }
            }
            fields.values().all(|item| row_wise(item, functions))
        }
        _ => true,
    }
}

fn source_number(value: &Value) -> bool {
    value["type"] == "WINDOW_ROW_NUMBER"
        && value["function_name"] == "row_number"
        && value["schema"] == ""
        && value["catalog"] == ""
        && ["children", "partitions", "orders", "arg_orders"]
            .iter()
            .all(|key| empty(&value[key]))
        && [
            "start_expr",
            "end_expr",
            "offset_expr",
            "default_expr",
            "filter_expr",
        ]
        .iter()
        .all(|key| value[key].is_null())
        && value["start"] == "UNBOUNDED_PRECEDING"
        && value["end"] == "CURRENT_ROW_RANGE"
        && value["exclude_clause"] == "NO_OTHER"
        && value["ignore_nulls"] == false
        && value["distinct"] == false
}

pub(super) fn rewrite_numbers(value: &mut Value, number: &Value) {
    if source_number(value) {
        let alias = value["alias"].clone();
        *value = number.clone();
        value["alias"] = alias;
        return;
    }
    match value {
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|value| rewrite_numbers(value, number)),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|value| rewrite_numbers(value, number)),
        _ => {}
    }
}
