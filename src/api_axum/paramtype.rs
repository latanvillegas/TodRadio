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

/// Parameters of the lists of categories (countries, country codes,
/// languages, tags, states, codecs). Every value is loose: clients send
/// booleans and numbers also as text in a json body (RadioDroid sends
/// `{"hidebroken":"true"}`), and a value that can not be read counts as not
/// sent, like the rouille endpoints did it.
#[derive(serde::Deserialize, Debug, Default)]
pub struct ListParameters {
    pub order: Option<LooseValue>,
    pub reverse: Option<LooseValue>,
    pub hidebroken: Option<LooseValue>,
    pub offset: Option<LooseValue>,
    pub limit: Option<LooseValue>,
}

impl ListParameters {
    /// The parameters of the query string with the ones of the body. A
    /// value of the body counts before the one of the query string.
    pub fn merged(mut self, body: Option<JsonOrForm<ListParameters>>) -> Self {
        if let Some(body) = body {
            let body = body.into_inner();
            if body.order.is_some() {
                self.order = body.order;
            }
            if body.reverse.is_some() {
                self.reverse = body.reverse;
            }
            if body.hidebroken.is_some() {
                self.hidebroken = body.hidebroken;
            }
            if body.offset.is_some() {
                self.offset = body.offset;
            }
            if body.limit.is_some() {
                self.limit = body.limit;
            }
        }
        self
    }
    pub fn order(&self) -> String {
        self.order
            .as_ref()
            .and_then(|value| value.as_text())
            .unwrap_or(String::from("name"))
    }
    pub fn reverse(&self) -> bool {
        self.reverse.as_ref().and_then(|value| value.as_bool()).unwrap_or(false)
    }
    pub fn hidebroken(&self) -> bool {
        self.hidebroken.as_ref().and_then(|value| value.as_bool()).unwrap_or(false)
    }
    pub fn offset(&self) -> u64 {
        self.offset.as_ref().and_then(|value| value.as_u64()).unwrap_or(0)
    }
    pub fn limit(&self, config: &crate::config::Config) -> u64 {
        self.limit_between(config.api_default_limit, config.api_max_limit)
    }
    fn limit_between(&self, default: u64, max: u64) -> u64 {
        self.limit
            .as_ref()
            .and_then(|value| value.as_u64())
            .unwrap_or(default)
            .min(max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::Query;

    fn from_json(json: &str) -> ListParameters {
        serde_json::from_str(json).expect("json body must be accepted")
    }

    fn from_query(query: &str) -> ListParameters {
        let uri: axum::http::Uri = format!("/json/tags?{}", query).parse().unwrap();
        let Query(params) =
            Query::<ListParameters>::try_from_uri(&uri).expect("query string must be accepted");
        params
    }

    #[test]
    fn json_body_with_text_values_like_radiodroid() {
        // RadioDroid 0.86 sends exactly this body for every list
        let params = from_json(r#"{"hidebroken":"true"}"#);
        assert!(params.hidebroken());
        assert!(!params.reverse());
        assert_eq!(params.order(), "name");
        assert_eq!(params.offset(), 0);
        assert_eq!(params.limit_between(1000, 100000), 1000);

        let params = from_json(
            r#"{"order":"stationcount","reverse":"true","hidebroken":"false","offset":"3","limit":"5"}"#,
        );
        assert_eq!(params.order(), "stationcount");
        assert!(params.reverse());
        assert!(!params.hidebroken());
        assert_eq!(params.offset(), 3);
        assert_eq!(params.limit_between(1000, 100000), 5);
    }

    #[test]
    fn json_body_with_booleans_and_numbers() {
        let params = from_json(r#"{"reverse":true,"hidebroken":true,"offset":3,"limit":5}"#);
        assert!(params.reverse());
        assert!(params.hidebroken());
        assert_eq!(params.offset(), 3);
        assert_eq!(params.limit_between(1000, 100000), 5);
    }

    #[test]
    fn json_values_that_can_not_be_read_count_as_not_sent() {
        let params = from_json(
            r#"{"reverse":"yes","hidebroken":1,"offset":-1,"limit":"many","order":null,"unknown":{"a":1}}"#,
        );
        assert!(!params.reverse());
        assert!(!params.hidebroken());
        assert_eq!(params.offset(), 0);
        assert_eq!(params.limit_between(1000, 100000), 1000);
        assert_eq!(params.order(), "name");
    }

    #[test]
    fn query_string() {
        let params = from_query("order=stationcount&reverse=true&hidebroken=true&offset=3&limit=5");
        assert_eq!(params.order(), "stationcount");
        assert!(params.reverse());
        assert!(params.hidebroken());
        assert_eq!(params.offset(), 3);
        assert_eq!(params.limit_between(1000, 100000), 5);
    }

    #[test]
    fn query_values_that_can_not_be_read_count_as_not_sent() {
        let params = from_query("reverse=&hidebroken=1&offset=-1&limit=abc");
        assert!(!params.reverse());
        assert!(!params.hidebroken());
        assert_eq!(params.offset(), 0);
        assert_eq!(params.limit_between(1000, 100000), 1000);
        // `True` is no boolean for rouille either
        assert!(!from_query("hidebroken=True").hidebroken());
    }

    #[test]
    fn limit_is_not_higher_than_the_maximum() {
        assert_eq!(from_query("limit=500000").limit_between(1000, 100000), 100000);
        assert_eq!(from_json(r#"{"limit":"500000"}"#).limit_between(1000, 100000), 100000);
    }

    #[test]
    fn values_of_the_body_count_before_the_query_string() {
        let body = JsonOrForm::Json(from_json(r#"{"limit":"1","hidebroken":"true"}"#));
        let params = from_query("limit=3&offset=2&hidebroken=false").merged(Some(body));
        assert_eq!(params.limit_between(1000, 100000), 1);
        assert_eq!(params.offset(), 2);
        assert!(params.hidebroken());

        let params = from_query("limit=3").merged(None);
        assert_eq!(params.limit_between(1000, 100000), 3);
    }
}
