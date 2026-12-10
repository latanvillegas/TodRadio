use super::AppState;
use crate::api::data::ApiLanguage;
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
pub struct ApiLanguageParameters {
    pub order: Option<String>,
    pub reverse: Option<bool>,
    pub hidebroken: Option<bool>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

impl ApiLanguageParameters {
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

pub async fn endpoint_get_languages(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ApiLanguageParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    match get_languages(connection_readonly, limits, params, None) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Languages endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_get_languages_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(params): Query<ApiLanguageParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    match get_languages(connection_readonly, limits, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Languages endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_post_languages(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(mut params): Query<ApiLanguageParameters>,
    jsonparams: JsonOrForm<ApiLanguageParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    match get_languages(connection_readonly, limits, params, None) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Languages endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

pub async fn endpoint_post_languages_filtered(
    State(appstate): State<AppState>,
    Path((format, filter)): Path<(String, String)>,
    Query(mut params): Query<ApiLanguageParameters>,
    jsonparams: JsonOrForm<ApiLanguageParameters>,
) -> Response<Body> {
    let limits = (appstate.config.api_default_limit, appstate.config.api_max_limit);
    let connection_readonly = appstate.db_readonly;
    params.merge(jsonparams.into_inner());
    match get_languages(connection_readonly, limits, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Languages endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

fn get_languages(
    connection_readonly: MysqlConnection,
    // default and maximum of the option `limit`, from the config
    limits: (u64, u64),
    params: ApiLanguageParameters,
    filter: Option<String>,
) -> Result<Vec<ApiLanguage>> {
    Ok(connection_readonly
        .get_extra(
            "LanguageCache",
            "LanguageName",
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

fn str_to_response(format: &str, languages: Vec<ApiLanguage>) -> Response<Body> {
    match format {
        "xml" => match ApiLanguage::serialize_to_xml(languages) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "json" => match ApiLanguage::serialize_to_json(languages) {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "encoding error").into_response(),
        },
        "csv" => match ApiLanguage::serialize_to_csv(languages) {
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
