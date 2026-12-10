use super::AppState;
use crate::api::data::ApiCountry;
use crate::db::MysqlConnection;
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
pub struct ApiCountryParameters {
    pub order: Option<String>,
    pub reverse: Option<bool>,
    pub hidebroken: Option<bool>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

impl ApiCountryParameters {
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

pub async fn endpoint_get_countries(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiCountryParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;

    let countries = match get_countries(connection_readonly, limits, params, None) {
        Ok(status) => status,
        Err(err) => {
            error!("Stats endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countries)
}

pub async fn endpoint_get_countries_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ApiCountryParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;

    let countries = match get_countries(connection_readonly, limits, params, Some(filter)) {
        Ok(status) => status,
        Err(err) => {
            error!("Stats endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };

    str_to_response(&format, countries)
}

pub async fn endpoint_post_countries(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(mut params): Query<ApiCountryParameters>,
    jsonparams: JsonOrForm<ApiCountryParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    let countries = match get_countries(connection_readonly, limits, params, None) {
        Ok(status) => status,
        Err(err) => {
            error!("Stats endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countries)
}

pub async fn endpoint_post_countries_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(mut params): Query<ApiCountryParameters>,
    jsonparams: JsonOrForm<ApiCountryParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    let countries = match get_countries(connection_readonly, limits, params, Some(filter)) {
        Ok(status) => status,
        Err(err) => {
            error!("Stats endpoint: {}", err);
            return (StatusCode::INTERNAL_SERVER_ERROR,).into_response();
        }
    };
    str_to_response(&format, countries)
}

fn get_countries(
    connection_readonly: MysqlConnection,
    // default and maximum of the option `limit`, from the config
    limits: (u64, u64),
    params: ApiCountryParameters,
    filter: Option<String>,
) -> Result<Vec<ApiCountry>> {
    Ok(connection_readonly
        .get_countries(
            filter,
            params.order.unwrap_or(String::from("name")),
            params.reverse.unwrap_or(false),
            params.hidebroken.unwrap_or(false),
            params.offset.unwrap_or(0),
            params.limit.unwrap_or(limits.0).min(limits.1),
        )?
        .into_iter()
        .map(|x| x.into())
        .collect())
}

fn str_to_response(format: &str, countries: Vec<ApiCountry>) -> Response<Body> {
    match format {
        "xml" => match ApiCountry::serialize_to_xml(countries) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "decoding error").into_response(),
        },
        "json" => match ApiCountry::serialize_to_json(countries) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "decoding error").into_response(),
        },
        "csv" => match ApiCountry::serialize_to_csv(countries) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "decoding error").into_response(),
        },
        _ => (StatusCode::NOT_ACCEPTABLE,).into_response(),
    }
}
