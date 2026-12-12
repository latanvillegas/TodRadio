use super::AppState;
use crate::db::MysqlConnection;
use crate::db::models::State;
use crate::{DbConnection, api_axum::paramtype::{JsonOrForm, ListParameters}};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{Path, Query, State as AxumState},
    http::{Response, StatusCode, header},
    response::IntoResponse,
};

pub async fn endpoint_get_states(
    AxumState(appstate): AxumState<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    match get_states(connection_readonly, &appstate.config, params, None) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("States endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_get_states_filtered(
    AxumState(appstate): AxumState<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    match get_states(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("States endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_post_states(
    AxumState(appstate): AxumState<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    match get_states(connection_readonly, &appstate.config, params, None) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("States endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_post_states_filtered(
    AxumState(appstate): AxumState<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    match get_states(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("States endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

fn get_states(
    connection_readonly: MysqlConnection,
    config: &crate::config::Config,
    params: ListParameters,
    filter: Option<String>,
) -> Result<Vec<State>> {
    connection_readonly.get_states(
        None,
        filter,
        params.order(),
        params.reverse(),
        params.hidebroken(),
        params.offset(),
        params.limit(config),
    )
}

fn str_to_response(format: &str, states: Vec<State>) -> Response<Body> {
    match format {
        "xml" => match State::serialize_state_list(states) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "json" => match serde_json::to_string(&states) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "csv" => match State::serialize_state_list_csv(states) {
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
