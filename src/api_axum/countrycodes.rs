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
pub struct ApiCountryCodeParameters {
    pub order: Option<String>,
    pub reverse: Option<bool>,
    pub hidebroken: Option<bool>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

impl ApiCountryCodeParameters {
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

pub async fn endpoint_get_countrycodes(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiCountryCodeParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;

    let countrycodes = match get_countrycodes(connection_readonly, limits, params, None) {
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
    Query(params): Query<ApiCountryCodeParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;

    let countrycodes = match get_countrycodes(connection_readonly, limits, params, Some(filter)) {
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
    Query(mut params): Query<ApiCountryCodeParameters>,
    jsonparams: JsonOrForm<ApiCountryCodeParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    let countrycodes = match get_countrycodes(connection_readonly, limits, params, None) {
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
    Query(mut params): Query<ApiCountryCodeParameters>,
    jsonparams: JsonOrForm<ApiCountryCodeParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    let countrycodes = match get_countrycodes(connection_readonly, limits, params, Some(filter)) {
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
    // default and maximum of the option `limit`, from the config
    limits: (u64, u64),
    params: ApiCountryCodeParameters,
    filter: Option<String>,
) -> Result<Vec<ExtraInfo>> {
    connection_readonly.get_1_n(
        "CountryCode",
        filter,
        params.order.unwrap_or(String::from("name")),
        params.reverse.unwrap_or(false),
        params.hidebroken.unwrap_or(false),
        params.offset.unwrap_or(0),
        params.limit.unwrap_or(limits.0).min(limits.1),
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
