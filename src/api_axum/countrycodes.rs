use super::AppState;
use crate::db::MysqlConnection;
use crate::db::models::ExtraInfo;
use crate::{DbConnection, api_axum::paramtype::{JsonOrForm, ListParameters}};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{Response, StatusCode, header},
    response::IntoResponse,
};

pub async fn endpoint_get_countrycodes(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;

    let countrycodes = match get_countrycodes(connection_readonly, &appstate.config, params, None) {
        Ok(items) => items,
        Err(err) => {
            error!("Countrycodes endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countrycodes)
}

pub async fn endpoint_get_countrycodes_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;

    let countrycodes = match get_countrycodes(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => items,
        Err(err) => {
            error!("Countrycodes endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countrycodes)
}

pub async fn endpoint_post_countrycodes(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    let countrycodes = match get_countrycodes(connection_readonly, &appstate.config, params, None) {
        Ok(items) => items,
        Err(err) => {
            error!("Countrycodes endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countrycodes)
}

pub async fn endpoint_post_countrycodes_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    let countrycodes = match get_countrycodes(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => items,
        Err(err) => {
            error!("Countrycodes endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countrycodes)
}

fn get_countrycodes(
    connection_readonly: MysqlConnection,
    config: &crate::config::Config,
    params: ListParameters,
    filter: Option<String>,
) -> Result<Vec<ExtraInfo>> {
    connection_readonly.get_1_n(
        "CountryCode",
        filter,
        params.order(),
        params.reverse(),
        params.hidebroken(),
        params.offset(),
        params.limit(config),
    )
}

fn str_to_response(format: &str, countrycodes: Vec<ExtraInfo>) -> Response<Body> {
    match format {
        "xml" => match ExtraInfo::serialize_extra_list(countrycodes, "countrycode") {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "json" => match serde_json::to_string(&countrycodes) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "csv" => match ExtraInfo::serialize_extra_list_csv(countrycodes) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        _ => (StatusCode::NOT_ACCEPTABLE,).into_response(),
    }
}
