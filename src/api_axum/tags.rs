use super::AppState;
use crate::db::MysqlConnection;
use crate::db::models::ExtraInfo;
use crate::{DbConnection, api_axum::paramtype::JsonOrForm};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{Response, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct ApiTagParameters {
    pub order: Option<String>,
    pub reverse: Option<bool>,
    pub hidebroken: Option<bool>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

impl ApiTagParameters {
    fn merge(&mut self, other: Self) {
        if other.order.is_some() {
            self.order = other.order;
        }
        if other.reverse.is_some() {
            self.reverse = other.reverse;
        }
        if other.hidebroken.is_some() {
            self.hidebroken = other.hidebroken;
        }
        if other.offset.is_some() {
            self.offset = other.offset;
        }
        if other.limit.is_some() {
            self.limit = other.limit;
        }
    }
}

pub async fn endpoint_get_tags(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiTagParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    match get_tags(connection_readonly, &appstate.config, params, None) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Tags endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_get_tags_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ApiTagParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    match get_tags(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Tags endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_post_tags(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(mut params): Query<ApiTagParameters>,
    jsonparams: JsonOrForm<ApiTagParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    match get_tags(connection_readonly, &appstate.config, params, None) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Tags endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_post_tags_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(mut params): Query<ApiTagParameters>,
    jsonparams: JsonOrForm<ApiTagParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    match get_tags(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Tags endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

fn get_tags(
    connection_readonly: MysqlConnection,
    config: &crate::config::Config,
    params: ApiTagParameters,
    filter: Option<String>,
) -> Result<Vec<ExtraInfo>> {
    connection_readonly.get_extra(
        "TagCache",
        "TagName",
        filter,
        params.order.unwrap_or(String::from("name")),
        params.reverse.unwrap_or(false),
        params.hidebroken.unwrap_or(false),
        params.offset.unwrap_or(0),
        params.limit.unwrap_or(config.api_default_limit).min(config.api_max_limit),
    )
}

fn str_to_response(format: &str, tags: Vec<ExtraInfo>) -> Response<Body> {
    match format {
        "xml" => match ExtraInfo::serialize_extra_list(tags, "tag") {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "json" => match serde_json::to_string(&tags) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "csv" => match ExtraInfo::serialize_extra_list_csv(tags) {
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
