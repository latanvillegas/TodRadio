use super::AppState;
use crate::{api::data::ApiConfig, config::Config};
use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use std::ops::Deref;

pub async fn endpoint_get_config(
    State(appstate): State<AppState>,
    Path(format): Path<String>,
) -> impl IntoResponse {
    let config: Config = appstate.config.deref().clone();
    let apiconfig: ApiConfig = config.into();

    match format.as_str() {
        "xml" => match apiconfig.get_text_xml() {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "decoding error").into_response(),
        },
        "json" => match apiconfig.get_text_json() {
            Ok(body) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response(),
            Err(_err) => (StatusCode::INTERNAL_SERVER_ERROR, "decoding error").into_response(),
        },
        _ => (StatusCode::NOT_ACCEPTABLE,).into_response(),
    }
}
