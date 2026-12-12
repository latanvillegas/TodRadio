use super::AppState;
use crate::api::data::ApiLanguage;
use crate::db::MysqlConnection;
use crate::{DbConnection, api_axum::paramtype::{JsonOrForm, ListParameters}};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{Response, StatusCode, header},
    response::IntoResponse,
};

pub async fn endpoint_get_languages(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    match get_languages(connection_readonly, &appstate.config, params, None) {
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
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    match get_languages(connection_readonly, &appstate.config, params, Some(filter)) {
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
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    match get_languages(connection_readonly, &appstate.config, params, None) {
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
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    match get_languages(connection_readonly, &appstate.config, params, Some(filter)) {
        Ok(items) => str_to_response(&format, items),
        Err(err) => {
            error!("Languages endpoint: {}", err);
            (StatusCode::INTERNAL_SERVER_ERROR,).into_response()
        }
    }
}

fn get_languages(
    connection_readonly: MysqlConnection,
    config: &crate::config::Config,
    params: ListParameters,
    filter: Option<String>,
) -> Result<Vec<ApiLanguage>> {
    Ok(connection_readonly
        .get_extra(
            "LanguageCache",
            "LanguageName",
            filter,
            params.order(),
            params.reverse(),
            params.hidebroken(),
            params.offset(),
            params.limit(config),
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
