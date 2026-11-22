use std::str::ParseBoolError;
use std::collections::HashMap;
//use self::serde_json::value::{Map};

pub struct RequestParameters{
    values: HashMap<String, String>
}

impl RequestParameters {
    /// Parameters that were collected by another web server.
    /// Values of the body must be inserted before values of the query string.
    pub fn from_values(values: HashMap<String, String>) -> Self {
        RequestParameters { values }
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        let v = self.values.get(name);
        if let Some(v) = v {
            return Some(String::from(v));
        }
        None
    }

    pub fn get_bool(&self, name: &str, default: bool) -> bool {
        let v = self.values.get(name);
        if let Some(v) = v {
            let parsed = v.parse::<bool>();
            if let Ok(parsed) = parsed {
                return parsed;
            }
        }
        default
    }

    pub fn get_bool_opt(&self, name: &str) -> Result<Option<bool>, ParseBoolError> {
        let v = self.values.get(name);
        v.map(|v| v.parse::<bool>()).transpose()
    }

    pub fn get_number(&self, name: &str, default: u64) -> u64 {
        let v = self.values.get(name);
        if let Some(v) = v {
            let parsed = v.parse::<u64>();
            if let Ok(parsed) = parsed {
                return parsed;
            }else{
                error!("could not parse type u64 '{}'", v);
            }
        }
        default
    }

    pub fn get_double(&self, name: &str, default: Option<f64>) -> Option<f64> {
        let v = self.values.get(name);
        if let Some(v) = v {
            let parsed = v.parse::<f64>();
            if let Ok(parsed) = parsed {
                return Some(parsed);
            }else{
                error!("could not parse type f64 '{}'", v);
            }
        }
        default
    }
}