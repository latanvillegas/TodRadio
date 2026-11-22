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
    Signed(i64),
    Float(f64),
    Text(String),
    /// A list in a json body, its texts are joined by comma
    List(Vec<serde_json::Value>),
    /// Anything else, counts as not sent
    Other(serde_json::Value),
}

impl LooseValue {
    /// The value as text, None if it counts as not sent
    pub fn as_text(&self) -> Option<String> {
        match self {
            LooseValue::Bool(value) => Some(value.to_string()),
            LooseValue::Number(value) => Some(value.to_string()),
            LooseValue::Signed(value) => Some(value.to_string()),
            LooseValue::Float(value) => Some(value.to_string()),
            LooseValue::Text(value) => Some(value.clone()),
            LooseValue::List(list) => Some(
                list.iter()
                    .filter_map(|item| item.as_str())
                    .map(|item| item.trim())
                    .filter(|item| !item.is_empty())
                    .collect::<Vec<&str>>()
                    .join(","),
            ),
            LooseValue::Other(_) => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        self.as_text()?.parse().ok()
    }
    /// Like `as_bool`, but a value that is no boolean is an error
    pub fn as_bool_strict(&self) -> Result<Option<bool>, std::str::ParseBoolError> {
        self.as_text().map(|text| text.parse::<bool>()).transpose()
    }
    pub fn as_u64(&self) -> Option<u64> {
        self.as_text()?.parse().ok()
    }
    pub fn as_f64(&self) -> Option<f64> {
        self.as_text()?.parse().ok()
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
