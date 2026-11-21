use axum::{
    Form, Json,
    extract::{FromRequest, OptionalFromRequest},
    http::{Request, StatusCode, header::CONTENT_TYPE},
};

pub enum JsonOrForm<T> {
    Json(T),
    Form(T),
}

impl<S, T> FromRequest<S> for JsonOrForm<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = (StatusCode, String);

    async fn from_request(
        req: Request<axum::body::Body>,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let content_type = req.headers().get(CONTENT_TYPE);
        let content_type = content_type
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");

        if content_type.starts_with("application/json") {
            let Json(payload) = <Json<T> as FromRequest<S>>::from_request(req, state)
                .await
                .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
            Ok(Self::Json(payload))
        } else if content_type.starts_with("application/x-www-form-urlencoded") {
            let Form(payload) = <Form<T> as FromRequest<S>>::from_request(req, state)
                .await
                .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
            Ok(Self::Form(payload))
        } else {
            Err((
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Content-Type must be JSON or Form".into(),
            ))
        }
    }
}

/// A request without a content type has no parameters in the body
impl<S, T> OptionalFromRequest<S> for JsonOrForm<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = (StatusCode, String);

    async fn from_request(
        req: Request<axum::body::Body>,
        state: &S,
    ) -> Result<Option<Self>, Self::Rejection> {
        if req.headers().get(CONTENT_TYPE).is_none() {
            return Ok(None);
        }
        <Self as FromRequest<S>>::from_request(req, state)
            .await
            .map(Some)
    }
}

/// Value of a parameter that may arrive as text (query string, form) or as
/// number or boolean (json). Like the rouille endpoints, a value that can
/// not be understood is treated as if it was not sent.
#[derive(serde::Deserialize, Debug, Clone)]
#[serde(untagged)]
pub enum LooseValue {
    Bool(bool),
    Number(u64),
    Float(f64),
    Text(String),
}

impl LooseValue {
    pub fn as_string(&self) -> String {
        match self {
            LooseValue::Bool(value) => value.to_string(),
            LooseValue::Number(value) => value.to_string(),
            LooseValue::Float(value) => value.to_string(),
            LooseValue::Text(value) => value.clone(),
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        self.as_string().parse().ok()
    }
    pub fn as_u64(&self) -> Option<u64> {
        self.as_string().parse().ok()
    }
}

impl<T> JsonOrForm<T> {
    pub fn into_inner(self) -> T {
        match self {
            JsonOrForm::Json(data) => data,
            JsonOrForm::Form(data) => data,
        }
    }
}
