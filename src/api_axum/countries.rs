use super::AppState;
use crate::api::data::ApiCountry;
use crate::db::MysqlConnection;
use crate::{DbConnection, api_axum::paramtype::{JsonOrForm, ListParameters}};
use anyhow::Result;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{Response, StatusCode, header},
    response::IntoResponse,
};

pub async fn endpoint_get_countries(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;

    let countries = match get_countries(connection_readonly, &appstate.config, params, None) {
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
    Query(params): Query<ListParameters>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;

    let countries = match get_countries(connection_readonly, &appstate.config, params, Some(filter)) {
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
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    let countries = match get_countries(connection_readonly, &appstate.config, params, None) {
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
    Query(params): Query<ListParameters>,
    body: Option<JsonOrForm<ListParameters>>,
) -> Response<Body> {
    let connection_readonly = appstate.db_readonly;
    let params = params.merged(body);
    let countries = match get_countries(connection_readonly, &appstate.config, params, Some(filter)) {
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
    config: &crate::config::Config,
    params: ListParameters,
    filter: Option<String>,
) -> Result<Vec<ApiCountry>> {
    Ok(connection_readonly
        .get_countries(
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
