use anyhow::Result;

fn str_to_arr(string: &str) -> Vec<String> {
    string
        .split(",")
        .map(|part| part.trim().to_string())
        .filter(|part| part != "")
        .collect()
}

use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;

#[skip_serializing_none]
#[derive(Serialize, Deserialize)]
pub struct AllParameters {
    #[serde(rename = "u")]
    pub url: String,
    #[serde(rename = "ul")]
    pub param_uuids: Vec<String>,
    #[serde(rename = "ts")]
    pub param_tags: Option<String>,
    #[serde(rename = "hp")]
    pub param_homepage: Option<String>,
    #[serde(rename = "fv")]
    pub param_favicon: Option<String>,
    #[serde(rename = "aid")]
    pub param_last_changeuuid: Option<String>,
    #[serde(rename = "eid")]
    pub param_last_checkuuid: Option<String>,
    #[serde(rename = "iid")]
    pub param_last_clickuuid: Option<String>,
    #[serde(rename = "na")]
    pub param_name: Option<String>,
    #[serde(rename = "nx")]
    pub param_name_exact: bool,
    #[serde(rename = "c")]
    pub param_country: Option<String>,
    #[serde(rename = "cx")]
    pub param_country_exact: bool,
    #[serde(rename = "cc")]
    pub param_countrycode: Option<String>,
    #[serde(rename = "st")]
    pub param_state: Option<String>,
    #[serde(rename = "i3")]
    pub param_iso_3166_2: Option<String>,
    #[serde(rename = "sx")]
    pub param_state_exact: bool,
    #[serde(rename = "lg")]
    pub param_language: Option<String>,
    #[serde(rename = "lc")]
    pub param_language_codes: Option<String>,
    #[serde(rename = "lx")]
    pub param_language_exact: bool,
    #[serde(rename = "tg")]
    pub param_tag: Option<String>,
    #[serde(rename = "tx")]
    pub param_tag_exact: bool,
    #[serde(rename = "tl")]
    pub param_tag_list: Vec<String>,
    #[serde(rename = "co")]
    pub param_codec: Option<String>,
    #[serde(rename = "bi")]
    pub param_bitrate_min: u64,
    #[serde(rename = "ba")]
    pub param_bitrate_max: u64,
    #[serde(rename = "or")]
    pub param_order: String,
    #[serde(rename = "re")]
    pub param_reverse: bool,
    #[serde(rename = "hb")]
    pub param_hidebroken: bool,
    #[serde(rename = "hg")]
    pub param_has_geo_info: Option<bool>,
    #[serde(rename = "hx")]
    pub param_has_extended_info: Option<bool>,
    #[serde(rename = "hs")]
    pub param_is_https: Option<bool>,
    #[serde(rename = "of")]
    pub param_offset: u64,
    #[serde(rename = "li")]
    pub param_limit: u64,
    #[serde(rename = "se")]
    pub param_seconds: u64,
    #[serde(rename = "up")]
    pub param_url: Option<String>,
    #[serde(rename = "ga")]
    pub param_geo_lat: Option<f64>,
    #[serde(rename = "go")]
    pub param_geo_long: Option<f64>,
    #[serde(rename = "gd")]
    pub param_geo_distance: Option<f64>,
}

impl AllParameters {
    /// Evaluate the parameters of a request
    ///
    /// * `url` - path and query string of the request
    pub fn from_request_parameters(
        url: String,
        ppp: &crate::api::parameters::RequestParameters,
        config: &crate::config::Config,
    ) -> Result<Self> {
        Ok(AllParameters {
            url,
            param_uuids: str_to_arr(&ppp.get_string("uuids").unwrap_or(String::new())).iter().map(|item|item.to_lowercase()).collect(),
            param_tags: ppp.get_string("tags"),
            param_homepage: ppp.get_string("homepage"),
            param_favicon: ppp.get_string("favicon"),
    
            param_last_changeuuid: ppp.get_string("lastchangeuuid").map(|item|item.to_lowercase()),
            param_last_checkuuid: ppp.get_string("lastcheckuuid").map(|item|item.to_lowercase()),
            param_last_clickuuid: ppp.get_string("lastclickuuid").map(|item|item.to_lowercase()),
    
            param_name: ppp.get_string("name"),
            param_name_exact: ppp.get_bool("nameExact", false),
            param_country: ppp.get_string("country"),
            param_country_exact: ppp.get_bool("countryExact", false),
            param_countrycode: ppp.get_string("countrycode"),
            param_state: ppp.get_string("state"),
            param_state_exact: ppp.get_bool("stateExact", false),
            param_iso_3166_2: ppp.get_string("iso_3166_2"),
            param_language: ppp.get_string("language"),
            param_language_codes: ppp.get_string("languagecodes"),
            param_language_exact: ppp.get_bool("languageExact", false),
            param_tag: ppp.get_string("tag"),
            param_tag_exact: ppp.get_bool("tagExact", false),
            param_tag_list: str_to_arr(&ppp.get_string("tagList").unwrap_or(String::new())),
            param_codec: ppp.get_string("codec"),
    
            param_bitrate_min: ppp.get_number("bitrateMin", 0),
            param_bitrate_max: ppp.get_number("bitrateMax", 1000000),
            param_order: ppp.get_string("order").unwrap_or(String::from("name")),
            param_reverse: ppp.get_bool("reverse", false),
            param_hidebroken: ppp.get_bool("hidebroken", false),
            param_has_geo_info: ppp.get_bool_opt("has_geo_info")?,
            param_has_extended_info: ppp.get_bool_opt("has_extended_info")?,
            param_is_https: ppp.get_bool_opt("is_https")?,
        
            param_offset: ppp.get_number("offset", 0),
            param_limit: (ppp.get_number("limit", config.api_default_limit) as u64).min(config.api_max_limit),
    
            param_seconds: ppp.get_number("seconds", 0),
            param_url: ppp.get_string("url"),
            param_geo_lat: ppp.get_double("geo_lat", None),
            param_geo_long: ppp.get_double("geo_long", None),
            param_geo_distance: ppp.get_double("geo_distance", None),
        })
    }

    pub fn to_string(&self) -> Result<String> {
        Ok(serde_json::to_string(&self)?)
    }
}
