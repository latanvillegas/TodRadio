//! Rules for automatic changes of station data.
//!
//! Every automatic change of a station goes through the functions in this
//! module, so that the check worker and the cleanup worker come to the same
//! result for the same station:
//!
//! 1. value sources supply raw values, in this order of precedence:
//!    stream headers of the owner, static list (db.radio-browser.info),
//!    current database value
//! 2. normalizers clean up whatever value won (replace tables, sorting, ..)
//!
//! Each step that really changed something is reported as a `ChangeSource`,
//! which ends up in the `Source` column of the station history.

use crate::config::get_cache_iso_3166_2;
use crate::config::get_cache_iso_3166_2_parent;
use crate::config::get_cache_language_replace;
use crate::config::get_cache_language_to_code;
use crate::config::get_cache_state_replace;
use crate::config::get_cache_tags_replace;
use crate::db::models::DbStationItem;
use crate::db::models::DbStationItemEditor;
use crate::db::models::StationCheckItemNew;
use once_cell::sync::OnceCell;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Mutex;
use url::Url;
use uuid::Uuid;

/// Max length of the `Source` column in the station history
const SOURCE_MAX_LEN: usize = 200;
/// Source used for changes of unknown origin
pub const SOURCE_AUTO: &str = "auto";
/// Source used for pulled changes if the other server did not send one
pub const SOURCE_PULL: &str = "pull";
/// Source used for newly created stations
pub const SOURCE_NEW: &str = "new";

/// The trigger of a change. The order of the variants is the order
/// in which they are written to the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeSource {
    /// Owner of the stream did set http headers, read by the check
    StreamHeader,
    /// Entry in the static list from db.radio-browser.info
    StaticDb,
    /// Favicon removed because it could not be loaded
    FaviconCheck,
    /// Favicon extracted from the homepage
    FaviconExtract,
    /// Language replaced by the language replace table
    LanguageReplace,
    /// Tags replaced by the tag replace table, lowercased, sorted
    TagReplace,
    /// Language and language codes aligned with each other
    LanguageCode,
    /// Url or homepage brought to its normalized form
    UrlNormalize,
    /// Country code or subdivision code (ISO 3166) trimmed and uppercased
    CountryNormalize,
    /// State replaced by the state replace table
    StateReplace,
    /// State and subdivision code (ISO 3166-2) aligned with each other by
    /// the ISO 3166-2 list: the code was set because country and state
    /// match an entry, or the state got the name of its code
    StateCode,
    /// State removed, because it can not be assigned to a subdivision of
    /// the country in the ISO 3166-2 list
    StateUnknown,
}

impl ChangeSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            ChangeSource::StreamHeader => "stream-header",
            ChangeSource::StaticDb => "static-db",
            ChangeSource::FaviconCheck => "favicon-check",
            ChangeSource::FaviconExtract => "favicon-extract",
            ChangeSource::LanguageReplace => "language-replace",
            ChangeSource::TagReplace => "tag-replace",
            ChangeSource::LanguageCode => "language-code",
            ChangeSource::UrlNormalize => "url-normalize",
            ChangeSource::CountryNormalize => "country-normalize",
            ChangeSource::StateReplace => "state-replace",
            ChangeSource::StateCode => "state-code",
            ChangeSource::StateUnknown => "state-unknown",
        }
    }
}

/// Convert a list of sources to the string that is saved in the history.
/// Sources are sorted and deduplicated, so that different servers
/// write the same string for the same change.
pub fn sources_to_string(sources: &[ChangeSource]) -> String {
    let mut list: Vec<ChangeSource> = sources.to_vec();
    list.sort();
    list.dedup();
    if list.is_empty() {
        return SOURCE_AUTO.to_string();
    }
    list.iter()
        .map(|item| item.as_str())
        .collect::<Vec<&str>>()
        .join(",")
}

/// Check a source string that was sent by another server.
/// It is only used for display, but it must not be able to do any harm.
pub fn sanitize_remote_source(source: &str) -> Option<String> {
    let valid = !source.is_empty()
        && source.len() <= SOURCE_MAX_LEN
        && source
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == ',');
    if valid { Some(source.to_string()) } else { None }
}

/// Copies of the replace tables that are used for normalizing
#[derive(Clone, Debug, Default)]
pub struct ReplaceTables {
    language_replace: HashMap<String, String>,
    tag_replace: HashMap<String, String>,
    language_to_code: HashMap<String, String>,
    code_to_language: HashMap<String, String>,
    /// keys are lowercase and trimmed
    state_replace: HashMap<String, String>,
    /// ISO 3166-2 list: code (uppercase) to name of the subdivision
    iso_3166_2: HashMap<String, String>,
    /// ISO 3166-2 list: code to the code of the subdivision it belongs to
    iso_3166_2_parent: HashMap<String, String>,
    /// (country code, lowercase name) to code, for names that can be decided
    state_to_code: HashMap<(String, String), String>,
    /// (country code, lowercase name) of every entry of the list
    state_names: HashSet<(String, String)>,
    /// country codes that have entries in the list
    state_countries: HashSet<String>,
    /// The state replace table could not be loaded yet (file missing, url
    /// not reachable at start). Without it names in other languages
    /// ("Bavaria") are not known, so no state is removed as unknown.
    state_replace_missing: bool,
}

fn clone_cache(
    cache: Option<&'static Mutex<HashMap<String, String>>>,
    name: &str,
) -> HashMap<String, String> {
    match cache {
        Some(mutex) => match mutex.lock() {
            Ok(map) => map.clone(),
            Err(err) => {
                warn!("Unable to get {} from shared memory: {}", name, err);
                HashMap::new()
            }
        },
        None => HashMap::new(),
    }
}

impl ReplaceTables {
    pub fn new(
        language_replace: HashMap<String, String>,
        tag_replace: HashMap<String, String>,
        language_to_code: HashMap<String, String>,
    ) -> Self {
        // If multiple languages share a code, always use the same one
        // (the alphabetically first), independent of hashmap ordering.
        let mut code_to_language: HashMap<String, String> = HashMap::new();
        for (language, code) in language_to_code.iter() {
            match code_to_language.get(code) {
                Some(existing) if existing <= language => {}
                _ => {
                    code_to_language.insert(code.clone(), language.clone());
                }
            }
        }
        ReplaceTables {
            language_replace,
            tag_replace,
            language_to_code,
            code_to_language,
            state_replace: HashMap::new(),
            iso_3166_2: HashMap::new(),
            iso_3166_2_parent: HashMap::new(),
            state_to_code: HashMap::new(),
            state_names: HashSet::new(),
            state_countries: HashSet::new(),
            state_replace_missing: false,
        }
    }

    /// Add the ISO 3166-2 list (code to name). It is used to find the code
    /// for a country and the name of a state.
    pub fn with_iso_3166_2(mut self, list: HashMap<String, String>) -> Self {
        self.iso_3166_2 = list
            .into_iter()
            .map(|(code, name)| (normalize_code(&code), name.trim().to_string()))
            .collect();
        self.index_iso_3166_2();
        self
    }

    /// Add which subdivision of the ISO 3166-2 list belongs to which
    /// (code to code of the parent). Used to decide between two entries with
    /// the same name: the one the other belongs to is taken.
    pub fn with_iso_3166_2_parent(mut self, parents: HashMap<String, String>) -> Self {
        self.iso_3166_2_parent = parents
            .into_iter()
            .map(|(code, parent)| (normalize_code(&code), normalize_code(&parent)))
            .collect();
        self.index_iso_3166_2();
        self
    }

    /// Is `ancestor` above `code` in the ISO 3166-2 list?
    fn is_below(&self, code: &str, ancestor: &str) -> bool {
        let mut current = code;
        // the depth of the list is small, the limit only guards against loops
        for _ in 0..8 {
            match self.iso_3166_2_parent.get(current) {
                Some(parent) if parent == ancestor => return true,
                Some(parent) => current = parent,
                None => return false,
            }
        }
        false
    }

    fn index_iso_3166_2(&mut self) {
        let mut by_name: HashMap<(String, String), Vec<String>> = HashMap::new();
        self.state_countries = HashSet::new();
        for (code, name) in self.iso_3166_2.iter() {
            if let Some((country, _)) = code.split_once('-') {
                self.state_countries.insert(country.to_string());
                if !name.is_empty() {
                    by_name
                        .entry((country.to_string(), name.to_lowercase()))
                        .or_default()
                        .push(code.clone());
                }
            }
        }
        self.state_names = by_name.keys().cloned().collect();
        let mut state_to_code = HashMap::new();
        for (key, mut codes) in by_name {
            codes.sort();
            let chosen = if codes.len() == 1 {
                Some(codes[0].clone())
            } else {
                // The same name twice in one country: if all of them belong
                // to one of them (a region and its only province), that one
                // is meant. Otherwise it can not be decided.
                let tops: Vec<&String> = codes
                    .iter()
                    .filter(|top| {
                        codes
                            .iter()
                            .all(|code| code == *top || self.is_below(code, top))
                    })
                    .collect();
                if tops.len() == 1 { Some(tops[0].clone()) } else { None }
            };
            if let Some(code) = chosen {
                state_to_code.insert(key, code);
            }
        }
        self.state_to_code = state_to_code;
    }

    /// Add the table that replaces states. Keys are compared without case
    /// and without surrounding whitespace.
    pub fn with_state_replace(mut self, state_replace: HashMap<String, String>) -> Self {
        self.state_replace = state_replace
            .into_iter()
            .map(|(from, to)| (from.trim().to_lowercase(), to.trim().to_string()))
            .collect();
        self
    }

    /// Tell that the state replace table was never loaded. Then no state
    /// is removed as unknown (`align_state`).
    pub fn with_state_replace_missing(mut self, missing: bool) -> Self {
        self.state_replace_missing = missing;
        self
    }

    /// Load the tables that are currently active in this process
    pub fn from_config() -> Self {
        ReplaceTables::new(
            clone_cache(get_cache_language_replace(), "language replace table"),
            clone_cache(get_cache_tags_replace(), "tag replace table"),
            clone_cache(get_cache_language_to_code(), "language to code table"),
        )
        .with_state_replace(clone_cache(get_cache_state_replace(), "state replace table"))
        .with_state_replace_missing(get_cache_state_replace().is_none())
        .with_iso_3166_2(clone_cache(get_cache_iso_3166_2(), "iso-3166-2 list"))
        .with_iso_3166_2_parent(clone_cache(
            get_cache_iso_3166_2_parent(),
            "iso-3166-2 list (parents)",
        ))
    }

    /// Short hash over the content of all tables. Servers with the same
    /// hash do the same replacements.
    pub fn hash(&self) -> String {
        let mut hasher = Sha256::new();
        for (name, table) in [
            ("language-replace", &self.language_replace),
            ("tag-replace", &self.tag_replace),
            ("language-to-code", &self.language_to_code),
            ("state-replace", &self.state_replace),
            ("iso-3166-2", &self.iso_3166_2),
            ("iso-3166-2-parent", &self.iso_3166_2_parent),
        ] {
            let mut entries: Vec<(&String, &String)> = table.iter().collect();
            entries.sort();
            hasher.update(name.as_bytes());
            hasher.update([0u8]);
            for (from, to) in entries {
                hasher.update(from.as_bytes());
                hasher.update([0x1f]);
                hasher.update(to.as_bytes());
                hasher.update([0x1e]);
            }
        }
        hex::encode(hasher.finalize())[..16].to_string()
    }
}

fn split_multi(value: &str) -> Vec<&str> {
    value
        .split(',')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .collect()
}

fn join_sorted(mut list: Vec<String>) -> String {
    list.sort();
    list.dedup();
    list.join(",")
}

fn replace_items(value: &str, table: &HashMap<String, String>) -> Vec<String> {
    split_multi(value)
        .into_iter()
        .map(|item| match table.get(item) {
            Some(replaced) => replaced.trim(),
            None => item,
        })
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect()
}

/// Replace languages by the replace table, remove empty ones, sort
pub fn replace_languages(language: &str, tables: &ReplaceTables) -> String {
    join_sorted(replace_items(language, &tables.language_replace))
}

/// Lowercase tags, replace them by the replace table, remove empty ones, sort
pub fn normalize_tags(tags: &str, tables: &ReplaceTables) -> String {
    join_sorted(replace_items(&tags.to_lowercase(), &tables.tag_replace))
}

/// Add the languages that are known for the given language codes
pub fn add_languages_from_codes(language: &str, codes: &str, tables: &ReplaceTables) -> String {
    let mut list: Vec<String> = split_multi(language)
        .into_iter()
        .map(|item| item.to_string())
        .collect();
    for code in split_multi(codes) {
        if let Some(language) = tables.code_to_language.get(&code.to_lowercase()) {
            list.push(language.clone());
        }
    }
    join_sorted(list)
}

/// Language codes are always lowercase, sorted and without duplicates
pub fn lowercase_languagecodes(codes: &str) -> String {
    join_sorted(lowercase_code_list(codes))
}

fn lowercase_code_list(codes: &str) -> Vec<String> {
    split_multi(codes)
        .into_iter()
        .map(|item| item.to_lowercase())
        .collect()
}

/// Lowercase the language codes and add the codes of the given languages
pub fn normalize_languagecodes(codes: &str, language: &str, tables: &ReplaceTables) -> String {
    let mut list = lowercase_code_list(codes);
    for item in split_multi(language) {
        if let Some(code) = tables.language_to_code.get(item) {
            list.push(code.to_lowercase());
        }
    }
    join_sorted(list)
}

/// Align languages and language codes with each other.
/// Returns the new languages and the new language codes.
pub fn normalize_language_fields(
    language: &str,
    codes: &str,
    tables: &ReplaceTables,
) -> (String, String) {
    // Languages and codes depend on each other, repeat until nothing changes.
    // It is stable after 2 rounds, the limit is only a safety net.
    let mut language = language.to_string();
    let mut codes = codes.to_string();
    for _ in 0..4 {
        let language_new = add_languages_from_codes(&language, &codes, tables);
        let codes_new = normalize_languagecodes(&codes, &language_new, tables);
        let stable = language_new == language && codes_new == codes;
        language = language_new;
        codes = codes_new;
        if stable {
            break;
        }
    }
    (language, codes)
}

/// Replace a state by the state replace table. A state is free text and one
/// value (not a list), it is compared without case and without surrounding
/// whitespace. An empty replacement removes the state. A state that is not
/// in the table stays exactly as it is.
pub fn replace_state(state: &str, tables: &ReplaceTables) -> String {
    match tables.state_replace.get(&state.trim().to_lowercase()) {
        Some(replaced) => replaced.clone(),
        None => state.to_string(),
    }
}

/// Code and name of an entry of the ISO 3166-2 list
type Subdivision = (String, String);

fn subdivision_by_code(code: &str, tables: &ReplaceTables) -> Option<Subdivision> {
    tables
        .iso_3166_2
        .get(code)
        .map(|name| (code.to_string(), name.clone()))
}

/// Entry of the country with this name, compared without case
fn subdivision_by_name(country: &str, name: &str, tables: &ReplaceTables) -> Option<Subdivision> {
    let code = tables
        .state_to_code
        .get(&(country.to_string(), name.trim().to_lowercase()))?;
    subdivision_by_code(code, tables)
}

/// Entry of the country with this code. The code is the part after the
/// country (`CA` for `US-CA`) or the complete code.
fn subdivision_by_short_code(country: &str, text: &str, tables: &ReplaceTables) -> Option<Subdivision> {
    let text = text.trim().to_uppercase();
    if text.is_empty() || text.contains(' ') {
        return None;
    }
    let prefix = format!("{}-", country);
    let code = if text.starts_with(&prefix) { text } else { format!("{}{}", prefix, text) };
    subdivision_by_code(&code, tables)
}

/// Does the text look like a code: only uppercase letters and digits
fn is_code_like(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= 6
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
}

/// Subdivision (ISO 3166-2) that a country code and the text of a state
/// name: code and name as they are in the ISO 3166-2 list. The country of
/// the station decides in which part of the list is searched. Tried in
/// this order:
///
/// 1. the text is the name of an entry (without case): `wien` for AT
/// 2. the text is the code of an entry: `CA` or `US-CA` for US
/// 3. the text has parts, separated by `, ; / ( ) [ ] |` or ` - `, or ends
///    with a code after a space (`Boston MA`): the names and codes among
///    the parts are collected (`Chicago, IL`, `Noord-Holland, Amsterdam`,
///    `Pennsylvania (Philadelphia)`). A part may also be a spelling that
///    the state replace table knows. A code inside a text only counts in
///    uppercase.
///
/// None if nothing fits, or if the parts name more than one entry.
pub fn find_subdivision(
    countrycode: &str,
    state: &str,
    tables: &ReplaceTables,
) -> Option<Subdivision> {
    let country = normalize_code(countrycode);
    let text = state.trim();
    if text.is_empty() || country.is_empty() {
        return None;
    }
    if let Some(found) = subdivision_by_name(&country, text, tables) {
        return Some(found);
    }
    // a name of the list that can not be decided is not a code or a text with parts
    if tables.state_names.contains(&(country.clone(), text.to_lowercase())) {
        return None;
    }
    if let Some(found) = subdivision_by_short_code(&country, text, tables) {
        return Some(found);
    }

    let mut parts: Vec<&str> = text
        .split(|c| matches!(c, ',' | ';' | '/' | '(' | ')' | '[' | ']' | '|'))
        .flat_map(|part| part.split(" - "))
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    let mut found: Vec<Subdivision> = vec![];
    // "Boston MA": a code after the last space. Only a code, the last word
    // of a name can be another name ("Val de Loire" is not "Loire").
    let last_word = text.rsplit(' ').next().unwrap_or("");
    if last_word != text && is_code_like(last_word) {
        if let Some(hit) = subdivision_by_short_code(&country, last_word, tables) {
            found.push(hit);
        }
    }
    if parts.len() < 2 {
        parts.clear();
    }
    for part in parts {
        let hit = subdivision_by_name(&country, part, tables)
            // a part may be another spelling that the replace table knows
            // ("Torreón, Coahuila" for "Coahuila de Zaragoza")
            .or_else(|| {
                let replaced = replace_state(part, tables);
                if replaced != part && !replaced.is_empty() {
                    subdivision_by_name(&country, &replaced, tables)
                } else {
                    None
                }
            })
            .or_else(|| {
                if is_code_like(part) {
                    subdivision_by_short_code(&country, part, tables)
                } else {
                    None
                }
            });
        if let Some(hit) = hit {
            if !found.contains(&hit) {
                found.push(hit);
            }
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

/// State and subdivision code of a station as the ISO 3166-2 list wants them
#[derive(Clone, Debug, PartialEq)]
pub struct AlignedState {
    pub state: String,
    pub iso_3166_2: Option<String>,
    /// what was done, in the order of `ChangeSource`
    pub sources: Vec<ChangeSource>,
}

/// Bring state and subdivision code of a station in line with the ISO
/// 3166-2 list. The name of a state is always a name of that list:
///
/// - a code of the list decides the name
/// - otherwise the text runs through the state replace table (not if it is
///   a name of the list for this country already) and is then searched in
///   the list (`find_subdivision`), the station gets code and name
/// - a text that can not be assigned is removed. Only for countries that
///   have entries in the list, so a missing or short list removes nothing.
///   And only if the state replace table was loaded at least once: a
///   server that could not load it yet keeps the text.
///   A name of the list that exists twice stays without a code.
///
/// * `iso_3166_2` - code of the station, already normalized
pub fn align_state(
    countrycode: &str,
    iso_3166_2: Option<&str>,
    state: &str,
    tables: &ReplaceTables,
) -> AlignedState {
    let mut sources = vec![];
    if let Some((code, name)) = iso_3166_2.and_then(|code| subdivision_by_code(code, tables)) {
        if name != state {
            sources.push(ChangeSource::StateCode);
        }
        return AlignedState { state: name, iso_3166_2: Some(code), sources };
    }
    let country = normalize_code(countrycode);
    // An entry of the replace table applies to every country. A text that
    // is a name of the list for the country of the station is right
    // already and is not replaced ("Arta" is a region of Djibouti and a
    // town in Greece).
    let is_name_already = tables
        .state_names
        .contains(&(country.clone(), state.trim().to_lowercase()));
    let replaced = if is_name_already {
        state.to_string()
    } else {
        replace_state(state, tables)
    };
    if replaced != state {
        sources.push(ChangeSource::StateReplace);
    }
    if let Some((code, name)) = find_subdivision(countrycode, &replaced, tables) {
        sources.push(ChangeSource::StateCode);
        return AlignedState { state: name, iso_3166_2: Some(code), sources };
    }
    let is_name = tables
        .state_names
        .contains(&(country.clone(), replaced.trim().to_lowercase()));
    if !replaced.is_empty() && !is_name && tables.state_countries.contains(&country) {
        if tables.state_replace_missing {
            // The table that knows "Bavaria" is "Bayern" is not there. The
            // state is kept until the table is loaded.
            if warn_once("state-replace-missing") {
                warn!(
                    "The state replace table is not loaded. States that are not in the ISO 3166-2 list are kept until it is loaded"
                );
            }
            return AlignedState {
                state: replaced,
                iso_3166_2: iso_3166_2.map(|code| code.to_string()),
                sources,
            };
        }
        sources.push(ChangeSource::StateUnknown);
        return AlignedState {
            state: String::new(),
            iso_3166_2: iso_3166_2.map(|code| code.to_string()),
            sources,
        };
    }
    AlignedState {
        state: replaced,
        iso_3166_2: iso_3166_2.map(|code| code.to_string()),
        sources,
    }
}

/// Bring a country code (ISO 3166-1) or subdivision code (ISO 3166-2)
/// to its normalized form: no surrounding whitespace, uppercase
pub fn normalize_code(code: &str) -> String {
    code.trim().to_uppercase()
}

/// Normalized form of an optional code for a new row in the database.
/// An empty code is stored as missing, because the API does not
/// distinguish them and other servers must end with the same value.
pub fn normalize_code_opt(code: Option<&str>) -> Option<String> {
    code.map(normalize_code).filter(|code| !code.is_empty())
}

/// Values of a station that is about to be added
#[derive(Clone, Debug, PartialEq)]
pub struct NewStationFields {
    pub tags: String,
    pub language: String,
    pub languagecodes: String,
    pub iso_3166_2: Option<String>,
}

/// Normalize the values of a new station the same way as `normalize_station`
/// does it later, so a new station does not change with its first check.
pub fn normalize_new_station_fields(
    fields: NewStationFields,
    tables: &ReplaceTables,
) -> NewStationFields {
    let language = replace_languages(&fields.language, tables);
    let (language, languagecodes) =
        normalize_language_fields(&language, &fields.languagecodes, tables);
    NewStationFields {
        tags: normalize_tags(&fields.tags, tables),
        language,
        languagecodes,
        iso_3166_2: normalize_code_opt(fields.iso_3166_2.as_deref()),
    }
}

/// Bring an url to its normalized form, empty if it is not a valid url
pub fn normalize_url(url: &str) -> String {
    Url::parse(url).map(|u| u.to_string()).unwrap_or_default()
}

/// Run all normalizers on a station.
/// Returns the list of normalizers, that did change something.
/// Running it a second time on the result does not change anything.
pub fn normalize_station(station: &mut DbStationItem, tables: &ReplaceTables) -> Vec<ChangeSource> {
    let mut sources = vec![];

    let language = replace_languages(&station.language, tables);
    if language != station.language {
        station.set_language(language);
        sources.push(ChangeSource::LanguageReplace);
    }

    let tags = normalize_tags(&station.tags, tables);
    if tags != station.tags {
        station.set_tags(tags);
        sources.push(ChangeSource::TagReplace);
    }

    let (language, codes) =
        normalize_language_fields(&station.language, &station.languagecodes, tables);
    if language != station.language || codes != station.languagecodes {
        station.set_language(language);
        station.set_languagecodes(codes);
        sources.push(ChangeSource::LanguageCode);
    }

    let homepage = normalize_url(&station.homepage);
    let url = normalize_url(&station.url);
    if homepage != station.homepage || url != station.url {
        station.set_homepage(homepage);
        station.set_url(url);
        sources.push(ChangeSource::UrlNormalize);
    }

    let countrycode = normalize_code(&station.countrycode);
    let iso_3166_2 = station.iso_3166_2.as_deref().map(normalize_code);
    if countrycode != station.countrycode || iso_3166_2 != station.iso_3166_2 {
        station.set_countrycode(countrycode);
        station.set_iso_3166_2(iso_3166_2);
        sources.push(ChangeSource::CountryNormalize);
    }

    // state and subdivision code as the ISO 3166-2 list wants them
    let aligned = align_state(
        &station.countrycode,
        station.iso_3166_2.as_deref(),
        &station.state,
        tables,
    );
    if !aligned.sources.is_empty() {
        station.set_state(aligned.state);
        station.set_iso_3166_2(aligned.iso_3166_2);
        sources.extend(aligned.sources);
    }

    sources
}

/// Result of applying the value sources to a station
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValueSourceOutcome {
    /// Value sources that did change something
    pub sources: Vec<ChangeSource>,
    /// Favicon was supplied by stream headers or the static list.
    /// Automatic steps must not remove it.
    pub favicon_pinned: bool,
    /// There is an entry in the static list, but it was ignored
    /// because the owner of the stream supplies the values.
    pub static_skipped: bool,
}

fn apply_stream_header(station: &mut DbStationItem, check: &StationCheckItemNew) {
    if let Some(name) = check.name.clone() {
        station.set_name(name);
    }
    if let Some(homepage) = check.homepage.clone() {
        station.set_homepage(homepage);
    }
    if let Some(loadbalancer) = check.loadbalancer.clone() {
        station.set_url(loadbalancer);
    }
    if let Some(countrycode) = check.countrycode.clone() {
        station.set_countrycode(countrycode);
    }
    if check.countrysubdivisioncode.is_some() {
        station.set_iso_3166_2(
            check
                .countrysubdivisioncode
                .clone()
                .map(|s| s.to_uppercase().to_string()),
        );
    }
    if let Some(tags) = check.tags.clone() {
        station.set_tags(tags);
    }
    if let Some(favicon) = check.favicon.clone() {
        station.set_favicon(favicon);
    }
    if check.geo_lat.is_some() {
        station.geo_lat = check.geo_lat;
    }
    if check.geo_long.is_some() {
        station.geo_long = check.geo_long;
    }
    if let Some(languagecodes) = check.languagecodes.clone() {
        station.set_languagecodes(lowercase_languagecodes(&languagecodes));
    }
}

fn apply_static_entry(station: &mut DbStationItem, entry: &DbStationItemEditor) {
    station.set_name(&entry.name);
    station.set_url(&entry.url);
    station.set_homepage(&entry.homepage);
    station.set_favicon(&entry.favicon);
    station.set_tags(&entry.tags);
    station.set_countrycode(&entry.countrycode);
    station.set_iso_3166_2(entry.iso_3166_2.clone());
    station.set_languagecodes(lowercase_languagecodes(
        entry.languagecodes.as_deref().unwrap_or_default(),
    ));
    station.geo_lat = entry.geo_lat;
    station.geo_long = entry.geo_long;
}

/// Apply the value sources to a station in their order of precedence.
///
/// * `header` - result of the own check, if it found the override headers of the owner
/// * `header_owned` - the owner supplies the values by stream headers.
///   True if `header` is set, but may also be true without it,
///   if the headers are known from an earlier check.
/// * `static_entry` - entry of this station in the static list
pub fn apply_value_sources(
    station: &mut DbStationItem,
    header: Option<&StationCheckItemNew>,
    header_owned: bool,
    static_entry: Option<&DbStationItemEditor>,
) -> ValueSourceOutcome {
    let mut outcome = ValueSourceOutcome::default();
    let before = station.clone();

    if let Some(check) = header {
        apply_stream_header(station, check);
        if *station != before {
            outcome.sources.push(ChangeSource::StreamHeader);
        }
        outcome.favicon_pinned = check.favicon.is_some();
    }

    if let Some(entry) = static_entry {
        if header_owned || header.is_some() {
            outcome.static_skipped = true;
        } else {
            apply_static_entry(station, entry);
            if *station != before {
                outcome.sources.push(ChangeSource::StaticDb);
            }
            outcome.favicon_pinned = !entry.favicon.is_empty();
        }
    }

    outcome
}

/// Would the static entry change the station, if it was not skipped?
pub fn static_entry_differs(
    station: &DbStationItem,
    entry: &DbStationItemEditor,
    tables: &ReplaceTables,
) -> bool {
    let mut current = station.clone();
    normalize_station(&mut current, tables);
    let mut with_static = station.clone();
    apply_static_entry(&mut with_static, entry);
    normalize_station(&mut with_static, tables);
    current != with_static
}

fn hash_field(hasher: &mut Sha256, name: &str, value: &str) {
    hasher.update(name.as_bytes());
    hasher.update([0x1f]);
    hasher.update(value.as_bytes());
    hasher.update([0x1e]);
}

/// Calculate the change uuid for an automatic change of a station.
///
/// It is derived from the previous change uuid and the new content.
/// Servers that start with the same state of a station and come to the same
/// new content calculate the same change uuid, so the change is recognized
/// as already existing when it is pulled from the other server.
pub fn derive_change_uuid(previous_changeuuid: &str, station: &DbStationItem) -> String {
    let mut hasher = Sha256::new();
    hash_field(&mut hasher, "radiobrowser-change", "1");
    hash_field(&mut hasher, "previous", previous_changeuuid);
    hash_field(&mut hasher, "stationuuid", &station.stationuuid);
    hash_field(&mut hasher, "name", &station.name);
    hash_field(&mut hasher, "url", &station.url);
    hash_field(&mut hasher, "homepage", &station.homepage);
    hash_field(&mut hasher, "favicon", &station.favicon);
    hash_field(&mut hasher, "tags", &station.tags);
    hash_field(&mut hasher, "countrycode", &station.countrycode);
    hash_field(
        &mut hasher,
        "iso_3166_2",
        station.iso_3166_2.as_deref().unwrap_or(""),
    );
    hash_field(&mut hasher, "state", &station.state);
    hash_field(&mut hasher, "language", &station.language);
    hash_field(&mut hasher, "languagecodes", &station.languagecodes);
    hash_field(
        &mut hasher,
        "geo_lat",
        &station.geo_lat.map(|v| v.to_string()).unwrap_or_default(),
    );
    hash_field(
        &mut hasher,
        "geo_long",
        &station.geo_long.map(|v| v.to_string()).unwrap_or_default(),
    );
    let digest = hasher.finalize();

    // UUID version 8 (custom, RFC 9562) built from the first 16 bytes of the hash
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes).as_hyphenated().to_string()
}

static INSTANCE_WARNED: OnceCell<Mutex<HashSet<String>>> = OnceCell::new();

/// Returns true the first time it is called with a key.
/// Used to not repeat the same warning in every run of a worker.
pub fn warn_once(key: &str) -> bool {
    let m = INSTANCE_WARNED.get_or_init(|| Mutex::new(HashSet::new()));
    match m.lock() {
        Ok(mut set) => set.insert(key.to_string()),
        Err(_) => true,
    }
}

/// Forget which warnings were already written, called on reload of the config files
pub fn reset_warnings() {
    if let Some(m) = INSTANCE_WARNED.get() {
        if let Ok(mut set) = m.lock() {
            set.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station() -> DbStationItem {
        DbStationItem {
            id: 1,
            changeuuid: "11111111-1111-1111-1111-111111111111".to_string(),
            stationuuid: "22222222-2222-2222-2222-222222222222".to_string(),
            serveruuid: None,
            name: "Test Radio".to_string(),
            url: "http://example.com/stream".to_string(),
            url_resolved: "http://example.com/stream".to_string(),
            homepage: "http://example.com/".to_string(),
            favicon: "".to_string(),
            tags: "".to_string(),
            country: "".to_string(),
            countrycode: "AT".to_string(),
            iso_3166_2: None,
            state: "".to_string(),
            language: "".to_string(),
            languagecodes: "".to_string(),
            votes: 0,
            lastchangetime: "".to_string(),
            lastchangetime_iso8601: None,
            codec: "".to_string(),
            bitrate: 0,
            hls: false,
            lastcheckok: true,
            lastchecktime: "".to_string(),
            lastchecktime_iso8601: None,
            lastcheckoktime: "".to_string(),
            lastcheckoktime_iso8601: None,
            lastlocalchecktime: "".to_string(),
            lastlocalchecktime_iso8601: None,
            clicktimestamp: "".to_string(),
            clicktimestamp_iso8601: None,
            clickcount: 0,
            clicktrend: 0,
            ssl_error: false,
            geo_lat: None,
            geo_long: None,
            has_extended_info: None,
            local_votes: 0,
            geo_distance: None,
        }
    }

    fn static_entry(station: &DbStationItem) -> DbStationItemEditor {
        DbStationItemEditor {
            stationuuid: station.stationuuid.clone(),
            name: station.name.clone(),
            url: station.url.clone(),
            homepage: station.homepage.clone(),
            favicon: station.favicon.clone(),
            tags: station.tags.clone(),
            countrycode: station.countrycode.clone(),
            iso_3166_2: station.iso_3166_2.clone(),
            languagecodes: Some(station.languagecodes.clone()),
            geo_lat: station.geo_lat,
            geo_long: station.geo_long,
        }
    }

    fn header(station: &DbStationItem) -> StationCheckItemNew {
        let mut check =
            StationCheckItemNew::broken(station.stationuuid.clone(), "c".into(), "test".into(), 0);
        check.check_ok = true;
        check.metainfo_overrides_database = true;
        check
    }

    fn map(items: &[(&str, &str)]) -> HashMap<String, String> {
        items
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn tables() -> ReplaceTables {
        ReplaceTables::new(
            map(&[("deutsch", "german"), ("unknown", "")]),
            map(&[("80's", "80s"), ("music", "")]),
            map(&[("german", "de"), ("english", "en")]),
        )
    }

    #[test]
    fn sources_are_sorted_and_joined() {
        let list = [
            ChangeSource::TagReplace,
            ChangeSource::StreamHeader,
            ChangeSource::TagReplace,
        ];
        assert_eq!(sources_to_string(&list), "stream-header,tag-replace");
        assert_eq!(sources_to_string(&[]), "auto");
    }

    #[test]
    fn all_sources_together_fit_into_column() {
        let all = [
            ChangeSource::StreamHeader,
            ChangeSource::StaticDb,
            ChangeSource::FaviconCheck,
            ChangeSource::FaviconExtract,
            ChangeSource::LanguageReplace,
            ChangeSource::TagReplace,
            ChangeSource::LanguageCode,
            ChangeSource::UrlNormalize,
            ChangeSource::CountryNormalize,
            ChangeSource::StateReplace,
            ChangeSource::StateCode,
            ChangeSource::StateUnknown,
        ];
        let joined = sources_to_string(&all);
        assert!(joined.len() <= SOURCE_MAX_LEN, "{}", joined.len());
        assert_eq!(sanitize_remote_source(&joined), Some(joined));
    }

    fn state_tables() -> ReplaceTables {
        tables().with_state_replace(map(&[
            ("bayern", "Bavaria"),
            (" NY ", "New York"),
            ("n/a", ""),
            ("Île-de-France", "Ile-de-France"),
        ]))
    }

    #[test]
    fn state_is_replaced_without_case_and_spaces() {
        let t = state_tables();
        assert_eq!(replace_state("bayern", &t), "Bavaria");
        assert_eq!(replace_state("Bayern", &t), "Bavaria");
        assert_eq!(replace_state("  BAYERN ", &t), "Bavaria");
        assert_eq!(replace_state("ny", &t), "New York");
        assert_eq!(replace_state("île-de-france", &t), "Ile-de-France");
        // an empty replacement removes the state
        assert_eq!(replace_state("N/A", &t), "");
        // the result is not replaced again and stays
        assert_eq!(replace_state("Bavaria", &t), "Bavaria");
        // a state is one value, not a list
        assert_eq!(replace_state("bayern,ny", &t), "bayern,ny");
        // not in the table: exactly as it was
        assert_eq!(replace_state(" Tirol ", &t), " Tirol ");
        assert_eq!(replace_state("", &t), "");
        // without a table nothing happens
        assert_eq!(replace_state("bayern", &tables()), "bayern");
    }

    #[test]
    fn normalize_station_replaces_state_once() {
        let t = state_tables();
        let mut s = station();
        s.state = "Bayern".to_string();
        let sources = normalize_station(&mut s, &t);
        assert!(sources.contains(&ChangeSource::StateReplace), "{:?}", sources);
        assert_eq!(s.state, "Bavaria");
        let again = normalize_station(&mut s, &t);
        assert!(!again.contains(&ChangeSource::StateReplace), "{:?}", again);

        let mut other = station();
        other.state = "Tirol".to_string();
        let sources = normalize_station(&mut other, &t);
        assert!(!sources.contains(&ChangeSource::StateReplace));
        assert_eq!(other.state, "Tirol");
    }

    fn iso_tables() -> ReplaceTables {
        state_tables().with_iso_3166_2(map(&[
            ("AT-9", "Wien"),
            ("AT-7", "Tirol"),
            ("de-by", "Bavaria"),
            ("NL-LI", "Limburg"),
            ("BE-VLI", "Limburg"),
            // the same name twice in one country
            ("XX-1", "Same"),
            ("XX-2", "same"),
        ]))
    }

    #[test]
    fn subdivision_is_found_by_country_and_state() {
        let t = iso_tables();
        let found = |c: &str, s: &str| find_subdivision(c, s, &t).map(|(code, _)| code);
        assert_eq!(
            find_subdivision("AT", " wien ", &t),
            Some(("AT-9".to_string(), "Wien".to_string()))
        );
        assert_eq!(found("at", "WIEN"), Some("AT-9".to_string()));
        assert_eq!(found("DE", "Bavaria"), Some("DE-BY".to_string()));
        // the country decides between equal names
        assert_eq!(found("NL", "Limburg"), Some("NL-LI".to_string()));
        assert_eq!(found("BE", "Limburg"), Some("BE-VLI".to_string()));
        assert_eq!(found("DE", "Wien"), None);
        assert_eq!(found("", "Wien"), None);
        assert_eq!(found("AT", ""), None);
        assert_eq!(found("AT", "Vienna"), None);
        assert_eq!(found("XX", "same"), None);
        // without a list nothing is found
        assert_eq!(find_subdivision("AT", "Wien", &tables()), None);
    }

    #[test]
    fn normalize_station_sets_code_for_country_and_state() {
        let t = iso_tables();
        let mut s = station();
        s.countrycode = "AT".to_string();
        s.state = "wien".to_string();
        s.iso_3166_2 = None;
        let sources = normalize_station(&mut s, &t);
        assert!(sources.contains(&ChangeSource::StateCode), "{:?}", sources);
        assert_eq!(s.iso_3166_2.as_deref(), Some("AT-9"));
        assert_eq!(s.state, "Wien");
        assert!(normalize_station(&mut s, &t).is_empty());

        // first the replace table, then the code
        let mut s = station();
        s.countrycode = "DE".to_string();
        s.state = "Bayern".to_string();
        s.iso_3166_2 = Some("".to_string());
        let sources = normalize_station(&mut s, &t);
        assert_eq!(sources_to_string(&sources), "state-replace,state-code");
        assert_eq!(s.iso_3166_2.as_deref(), Some("DE-BY"));
        assert_eq!(s.state, "Bavaria");
        assert!(normalize_station(&mut s, &t).is_empty());

        // a code that is in the list stays and decides the name of the
        // state, also if the state says something else or is in the replace table
        for state in ["Tirol", "Vienna", "bayern", ""] {
            let mut s = station();
            s.countrycode = "AT".to_string();
            s.state = state.to_string();
            s.iso_3166_2 = Some("AT-9".to_string());
            let sources = normalize_station(&mut s, &t);
            assert_eq!(sources_to_string(&sources), "state-code", "{}", state);
            assert_eq!(s.iso_3166_2.as_deref(), Some("AT-9"));
            assert_eq!(s.state, "Wien");
            assert!(normalize_station(&mut s, &t).is_empty());
        }
        // lowercase code: first the code, then the name
        let mut s = station();
        s.iso_3166_2 = Some("at-7".to_string());
        let sources = normalize_station(&mut s, &t);
        assert_eq!(sources_to_string(&sources), "country-normalize,state-code");
        assert_eq!(s.state, "Tirol");
        assert!(normalize_station(&mut s, &t).is_empty());

        // a code that is not in the list is replaced by the one of the state
        let mut s = station();
        s.countrycode = "AT".to_string();
        s.state = "Tirol".to_string();
        s.iso_3166_2 = Some("AT-99".to_string());
        normalize_station(&mut s, &t);
        assert_eq!(s.iso_3166_2.as_deref(), Some("AT-7"));

        // a state of another country can not be assigned: removed
        let mut s = station();
        s.countrycode = "DE".to_string();
        s.state = "Wien".to_string();
        s.iso_3166_2 = None;
        let sources = normalize_station(&mut s, &t);
        assert_eq!(sources_to_string(&sources), "state-unknown");
        assert_eq!(s.state, "");
        assert_eq!(s.iso_3166_2, None);
        assert!(normalize_station(&mut s, &t).is_empty());
    }

    fn us_tables() -> ReplaceTables {
        tables()
            .with_state_replace(map(&[("big apple", "New York"), ("nowhere", "")]))
            .with_iso_3166_2(map(&[
                ("US-CA", "California"),
                ("US-NY", "New York"),
                ("US-WA", "Washington"),
                ("US-DC", "District of Columbia"),
                ("US-MA", "Massachusetts"),
                ("US-PA", "Pennsylvania"),
                ("FR-42", "Loire"),
                ("FR-86", "Vienne"),
                ("NL-NH", "Noord-Holland"),
                // a region and its only province with the same name
                ("ES-CB", "Cantabria"),
                ("ES-S", "Cantabria"),
                // the same name twice without a relation
                ("EE-793", "Tartu"),
                ("EE-796", "Tartu"),
            ]))
            .with_iso_3166_2_parent(map(&[("ES-S", "ES-CB"), ("EE-793", "EE-79"), ("EE-796", "EE-79")]))
    }

    #[test]
    fn subdivision_is_found_by_code_and_by_parts() {
        let t = us_tables();
        let found = |c: &str, s: &str| find_subdivision(c, s, &t).map(|(code, _)| code);
        let code = |c: &str| Some(c.to_string());
        // the code of the entry, the country of the station decides
        assert_eq!(found("US", "CA"), code("US-CA"));
        assert_eq!(found("us", " ca "), code("US-CA"));
        assert_eq!(found("US", "US-NY"), code("US-NY"));
        assert_eq!(found("FR", "86"), code("FR-86"));
        assert_eq!(found("ES", "CA"), None);
        assert_eq!(found("", "CA"), None);
        // parts of the text
        assert_eq!(found("US", "Boston MA"), code("US-MA"));
        assert_eq!(found("US", "Chicago, NY"), code("US-NY"));
        assert_eq!(found("US", "Miami, California"), code("US-CA"));
        assert_eq!(found("US", "Pennsylvania (Philadelphia)"), code("US-PA"));
        assert_eq!(found("US", "California - San Francisco"), code("US-CA"));
        assert_eq!(found("US", "New York City, New York"), code("US-NY"));
        assert_eq!(found("NL", "Noord-Holland, Amsterdam"), code("NL-NH"));
        assert_eq!(found("FR", "Chauvigny (86)"), code("FR-86"));
        // a part can be a spelling of the replace table
        assert_eq!(found("US", "Somewhere, Big Apple"), code("US-NY"));
        assert_eq!(found("US", "Somewhere, nowhere"), None);
        // a code inside a text only in uppercase
        assert_eq!(found("US", "Antelope, Ca"), None);
        assert_eq!(found("US", "Radio ma"), None);
        // more than one entry: not decided
        assert_eq!(found("US", "Washington, DC"), None);
        assert_eq!(found("US", "California; New York"), None);
        // the last word of a text is no name
        assert_eq!(found("FR", "Val de Loire"), None);
        assert_eq!(found("US", "Boston"), None);
    }

    #[test]
    fn double_name_takes_the_entry_the_other_belongs_to() {
        let t = us_tables();
        assert_eq!(
            find_subdivision("ES", "cantabria", &t),
            Some(("ES-CB".to_string(), "Cantabria".to_string()))
        );
        // without a relation between them it is not decided
        assert_eq!(find_subdivision("EE", "Tartu", &t), None);
        // and without the parents neither
        let plain = tables().with_iso_3166_2(map(&[("ES-CB", "Cantabria"), ("ES-S", "Cantabria")]));
        assert_eq!(find_subdivision("ES", "Cantabria", &plain), None);
    }

    /// A server that starts while the state replace table can not be
    /// loaded must not remove states. The table knows the names in other
    /// languages, without it they look unknown.
    #[test]
    fn state_is_kept_while_the_state_replace_table_is_missing() {
        let t = us_tables().with_state_replace_missing(true);
        let a = align_state("US", None, "Somewhere Else", &t);
        assert_eq!(a.state, "Somewhere Else");
        assert_eq!(a.iso_3166_2, None);
        assert!(a.sources.is_empty());
        // what can be found in the ISO 3166-2 list is still assigned
        let a = align_state("US", None, "NY", &t);
        assert_eq!((a.state.as_str(), a.iso_3166_2.as_deref()), ("New York", Some("US-NY")));
        // with the table loaded the same state is removed
        let t = us_tables().with_state_replace_missing(false);
        let a = align_state("US", None, "Somewhere Else", &t);
        assert_eq!(a.state, "");
        assert_eq!(sources_to_string(&a.sources), "state-unknown");
    }

    #[test]
    fn state_that_can_not_be_assigned_is_removed() {
        let t = us_tables();
        let aligned = |c: &str, code: Option<&str>, s: &str| {
            let a = align_state(c, code, s, &t);
            (a.state, a.iso_3166_2.unwrap_or_default(), sources_to_string(&a.sources))
        };
        let r = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(aligned("US", None, "NY"), r("New York", "US-NY", "state-code"));
        assert_eq!(aligned("US", None, "Boston MA"), r("Massachusetts", "US-MA", "state-code"));
        assert_eq!(
            aligned("US", None, "Big Apple"),
            r("New York", "US-NY", "state-replace,state-code")
        );
        assert_eq!(aligned("US", None, "nowhere"), r("", "", "state-replace"));
        assert_eq!(aligned("US", None, "Somewhere Else"), r("", "", "state-unknown"));
        assert_eq!(aligned("US", None, "Washington, DC"), r("", "", "state-unknown"));
        // right in another country, wrong here
        assert_eq!(aligned("FR", None, "California"), r("", "", "state-unknown"));
        // a code of the list decides, whatever the state says
        assert_eq!(aligned("US", Some("US-CA"), "Somewhere"), r("California", "US-CA", "state-code"));
        assert_eq!(aligned("US", Some("US-CA"), "California"), r("California", "US-CA", "auto"));
        // a code that is not in the list stays, the state is still checked
        assert_eq!(aligned("US", Some("US-XX"), "Somewhere"), r("", "US-XX", "state-unknown"));
        // a name of the list that exists twice stays, without a code
        assert_eq!(aligned("EE", None, "Tartu"), r("Tartu", "", "auto"));
        // a name of the list of this country is not replaced by the table
        let t2 = us_tables().with_state_replace(map(&[("loire", "New York"), ("vienne", "")]));
        let a = align_state("FR", None, "Loire", &t2);
        assert_eq!((a.state.as_str(), a.iso_3166_2.as_deref()), ("Loire", Some("FR-42")));
        let a = align_state("FR", None, "vienne", &t2);
        assert_eq!((a.state.as_str(), a.iso_3166_2.as_deref()), ("Vienne", Some("FR-86")));
        let a = align_state("US", None, "Loire", &t2);
        assert_eq!((a.state.as_str(), a.iso_3166_2.as_deref()), ("New York", Some("US-NY")));
        // nothing is removed for a country that is not in the list,
        // without a country, and with an empty state
        assert_eq!(aligned("XK", None, "Pristina"), r("Pristina", "", "auto"));
        assert_eq!(aligned("", None, "California"), r("California", "", "auto"));
        assert_eq!(aligned("US", None, ""), r("", "", "auto"));
        // and nothing at all without a list
        let a = align_state("US", None, "Somewhere", &tables());
        assert_eq!((a.state.as_str(), a.sources.len()), ("Somewhere", 0));
    }

    #[test]
    fn state_table_changes_the_hash_only_if_it_has_entries() {
        let without = tables();
        assert_eq!(without.hash(), tables().with_state_replace(map(&[])).hash());
        assert_ne!(without.hash(), iso_tables().hash());
        assert_ne!(state_tables().hash(), iso_tables().hash());
        let a = state_tables();
        assert_ne!(without.hash(), a.hash());
        assert_eq!(a.hash(), state_tables().hash());
        let b = tables().with_state_replace(map(&[("bayern", "Bayern")]));
        assert_ne!(a.hash(), b.hash());
    }

    #[test]
    fn state_changes_the_derived_change_uuid() {
        let mut a = station();
        a.state = "Bayern".to_string();
        let mut b = a.clone();
        b.state = "Bavaria".to_string();
        assert_ne!(derive_change_uuid("x", &a), derive_change_uuid("x", &b));
    }

    #[test]
    fn remote_source_is_checked() {
        assert_eq!(sanitize_remote_source("new"), Some("new".to_string()));
        assert_eq!(sanitize_remote_source(""), None);
        assert_eq!(sanitize_remote_source("a\" OR 1=1"), None);
        assert_eq!(sanitize_remote_source("<b>x</b>"), None);
        assert_eq!(sanitize_remote_source(&"a".repeat(201)), None);
    }

    #[test]
    fn tags_are_normalized() {
        let t = tables();
        assert_eq!(normalize_tags(" Rock, 80's ,music,,rock", &t), "80s,rock");
        assert_eq!(normalize_tags("", &t), "");
    }

    #[test]
    fn languages_are_replaced() {
        let t = tables();
        assert_eq!(
            replace_languages("deutsch, english,unknown", &t),
            "english,german"
        );
    }

    #[test]
    fn languages_and_codes_are_aligned() {
        let t = tables();
        assert_eq!(add_languages_from_codes("english", "DE", &t), "english,german");
        assert_eq!(normalize_languagecodes("EN", "german", &t), "de,en");
    }

    #[test]
    fn code_to_language_does_not_depend_on_map_order() {
        for _ in 0..20 {
            let t = ReplaceTables::new(
                HashMap::new(),
                HashMap::new(),
                map(&[("mandarin", "zh"), ("chinese", "zh"), ("zhongwen", "zh")]),
            );
            assert_eq!(add_languages_from_codes("", "zh", &t), "chinese");
        }
    }

    #[test]
    fn normalize_reports_what_changed() {
        let t = tables();
        let mut s = station();
        s.tags = "80's".to_string();
        s.language = "deutsch".to_string();
        s.homepage = "http://example.com".to_string();
        let sources = normalize_station(&mut s, &t);
        assert_eq!(s.tags, "80s");
        assert_eq!(s.language, "german");
        assert_eq!(s.languagecodes, "de");
        assert_eq!(s.homepage, "http://example.com/");
        assert_eq!(
            sources_to_string(&sources),
            "language-replace,tag-replace,language-code,url-normalize"
        );
    }

    #[test]
    fn normalize_is_stable() {
        let t = ReplaceTables::new(
            HashMap::new(),
            HashMap::new(),
            map(&[("mandarin", "zh"), ("chinese", "zh")]),
        );
        let mut s = station();
        s.language = "mandarin".to_string();
        normalize_station(&mut s, &t);
        assert_eq!(s.language, "chinese,mandarin");
        assert_eq!(s.languagecodes, "zh");
        let again = normalize_station(&mut s, &t);
        assert!(again.is_empty(), "{:?}", again);
    }

    #[test]
    fn codes_are_uppercased() {
        let t = tables();
        let mut s = station();
        s.countrycode = "at".to_string();
        s.iso_3166_2 = Some(" at-9 ".to_string());
        let sources = normalize_station(&mut s, &t);
        assert_eq!(sources, vec![ChangeSource::CountryNormalize]);
        assert_eq!(s.countrycode, "AT");
        assert_eq!(s.iso_3166_2, Some("AT-9".to_string()));
        let again = normalize_station(&mut s, &t);
        assert!(again.is_empty(), "{:?}", again);

        // a missing code stays missing, an empty one stays empty
        let mut s = station();
        assert!(normalize_station(&mut s, &t).is_empty());
        assert_eq!(s.iso_3166_2, None);
        s.iso_3166_2 = Some("".to_string());
        assert!(normalize_station(&mut s, &t).is_empty());
        assert_eq!(s.iso_3166_2, Some("".to_string()));
    }

    #[test]
    fn missing_and_empty_code_are_the_same() {
        // a pulled station has an empty code where the origin has none
        let t = tables();
        let mut current = station();
        current.iso_3166_2 = Some("".to_string());
        let mut entry = static_entry(&current);
        entry.iso_3166_2 = None;
        let mut new = current.clone();
        let outcome = apply_value_sources(&mut new, None, false, Some(&entry));
        assert!(outcome.sources.is_empty(), "{:?}", outcome.sources);
        assert!(!static_entry_differs(&current, &entry, &t));

        let mut other = station();
        other.iso_3166_2 = None;
        assert_eq!(
            derive_change_uuid("p", &current),
            derive_change_uuid("p", &other)
        );
    }

    #[test]
    fn static_entry_does_not_flap_with_lowercase_codes() {
        let t = tables();
        let mut current = station();
        current.iso_3166_2 = Some("AT-9".to_string());
        let mut entry = static_entry(&current);
        entry.countrycode = "at".to_string();
        entry.iso_3166_2 = Some("at-9".to_string());

        let mut new = current.clone();
        apply_value_sources(&mut new, None, false, Some(&entry));
        normalize_station(&mut new, &t);
        assert_eq!(new, current);
        assert!(!static_entry_differs(&current, &entry, &t));
    }

    #[test]
    fn static_entry_does_not_flap_with_uppercase_languagecodes() {
        // the static list has the language codes in uppercase
        let t = tables();
        let mut current = station();
        current.languagecodes = "de,en".to_string();
        normalize_station(&mut current, &t);
        let mut entry = static_entry(&current);
        entry.languagecodes = Some("EN, DE".to_string());

        let mut new = current.clone();
        let outcome = apply_value_sources(&mut new, None, false, Some(&entry));
        assert_eq!(new, current);
        assert!(outcome.sources.is_empty(), "{:?}", outcome.sources);
        assert!(!static_entry_differs(&current, &entry, &t));
    }

    #[test]
    fn static_entry_does_not_flap_with_state_and_code() {
        let t = iso_tables();
        // the station got its code from country and state
        let mut current = station();
        current.state = "Tirol".to_string();
        current.iso_3166_2 = Some("AT-7".to_string());
        // an entry without a code removes it, the state brings it back
        let mut entry = static_entry(&current);
        entry.iso_3166_2 = None;
        assert!(!static_entry_differs(&current, &entry, &t));
        // an entry with another code changes code and state
        entry.iso_3166_2 = Some("AT-9".to_string());
        assert!(static_entry_differs(&current, &entry, &t));
        let mut new = current.clone();
        apply_value_sources(&mut new, None, false, Some(&entry));
        normalize_station(&mut new, &t);
        assert_eq!(new.state, "Wien");
        assert_eq!(new.iso_3166_2.as_deref(), Some("AT-9"));
        assert!(!static_entry_differs(&new, &entry, &t));
    }

    /// The list that is delivered with the software can be loaded
    #[test]
    fn iso_list_of_the_repository() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/etc/iso_3166_2.csv");
        let list = crate::config::data_mapping_item::read_map_csv_file(path).unwrap();
        assert!(list.len() > 4000, "{}", list.len());
        assert_eq!(list.get("AT-9").map(|s| s.as_str()), Some("Wien"));
        assert_eq!(list.get("DE-BY").map(|s| s.as_str()), Some("Bayern"));
        let longest = list.values().map(|name| name.chars().count()).max().unwrap();
        assert!(longest <= 250, "state column is VARCHAR(250): {}", longest);
        assert!(list.keys().all(|code| code.len() <= 6), "code column is VARCHAR(6)");

        let t = tables().with_iso_3166_2(list);
        let found = |c: &str, s: &str| find_subdivision(c, s, &t).map(|(code, _)| code);
        assert_eq!(found("AT", "wien"), Some("AT-9".to_string()));
        assert_eq!(found("US", "New York"), Some("US-NY".to_string()));
        assert_eq!(found("NL", "Limburg"), Some("NL-LI".to_string()));
        assert_eq!(found("BE", "Limburg"), Some("BE-VLI".to_string()));
        // names that exist twice in their country have no code
        assert_eq!(found("BD", "Dhaka"), None);
    }

    /// The state replace table that is delivered with the software: every
    /// replacement is a name of the ISO 3166-2 list or empty, and nothing
    /// that is a name of the list already is replaced by another name.
    #[test]
    fn state_replace_table_of_the_repository() {
        use crate::config::data_mapping_item::read_map_csv_file;
        let iso = read_map_csv_file(concat!(env!("CARGO_MANIFEST_DIR"), "/etc/iso_3166_2.csv")).unwrap();
        let table =
            read_map_csv_file(concat!(env!("CARGO_MANIFEST_DIR"), "/etc/state-replace.csv")).unwrap();
        // the table of the repository only has values that are no state in
        // any country (cleaned for 0.8.0). Names in other languages
        // ("Vienna" for "Wien") are not part of it anymore.
        assert!(!table.is_empty());
        let names: std::collections::HashSet<&str> = iso.values().map(|name| name.as_str()).collect();
        let mut keys = std::collections::HashSet::new();
        for (from, to) in table.iter() {
            assert!(to.is_empty() || names.contains(to.as_str()), "'{}' -> '{}'", from, to);
            assert_eq!(from, &from.trim().to_lowercase(), "keys are written lowercase");
            assert!(keys.insert(from.to_lowercase()), "twice: {}", from);
        }
        let t = tables().with_state_replace(table).with_iso_3166_2(iso);
        let fixed = |country: &str, state: &str| {
            let state = replace_state(state, &t);
            find_subdivision(country, &state, &t).map(|(code, _)| code)
        };
        // names of the ISO 3166-2 list are found without the table
        assert_eq!(fixed("AT", "Wien"), Some("AT-9".to_string()));
        assert_eq!(fixed("DE", "Hessen, Frankfurt, HLS  192 kbits"), Some("DE-HE".to_string()));
        // values of the table are removed
        assert_eq!(replace_state("Web Radio", &t), "");
        assert_eq!(replace_state(" unknown ", &t), "");
        assert_eq!(fixed("DE", "Internet"), None);
    }

    #[test]
    fn new_station_is_normalized_like_an_existing_one() {
        let t = tables();
        let fields = normalize_new_station_fields(
            NewStationFields {
                tags: "rock,80's,music,pop".to_string(),
                language: "deutsch,unknown".to_string(),
                languagecodes: "EN".to_string(),
                iso_3166_2: Some("at-9".to_string()),
            },
            &t,
        );
        assert_eq!(fields.tags, "80s,pop,rock");
        assert_eq!(fields.language, "english,german");
        assert_eq!(fields.languagecodes, "de,en");
        assert_eq!(fields.iso_3166_2, Some("AT-9".to_string()));
        assert_eq!(normalize_code_opt(Some(" ")), None);
        assert_eq!(normalize_code_opt(None), None);

        // the check must not find anything to change afterwards
        let mut s = station();
        s.tags = fields.tags.clone();
        s.language = fields.language.clone();
        s.languagecodes = fields.languagecodes.clone();
        s.iso_3166_2 = fields.iso_3166_2.clone();
        let sources = normalize_station(&mut s, &t);
        assert!(sources.is_empty(), "{:?}", sources);
    }

    #[test]
    fn static_entry_is_applied() {
        let mut s = station();
        let mut entry = static_entry(&s);
        entry.name = "Better Name".to_string();
        entry.favicon = "http://example.com/icon.png".to_string();
        let outcome = apply_value_sources(&mut s, None, false, Some(&entry));
        assert_eq!(s.name, "Better Name");
        assert_eq!(outcome.sources, vec![ChangeSource::StaticDb]);
        assert!(outcome.favicon_pinned);
        assert!(!outcome.static_skipped);
    }

    #[test]
    fn equal_static_entry_changes_nothing() {
        let mut s = station();
        let entry = static_entry(&s);
        let outcome = apply_value_sources(&mut s, None, false, Some(&entry));
        assert_eq!(s, station());
        assert!(outcome.sources.is_empty());
    }

    #[test]
    fn stream_header_wins_over_static_entry() {
        let mut s = station();
        let mut entry = static_entry(&s);
        entry.name = "Static Name".to_string();
        let mut check = header(&s);
        check.name = Some("Owner Name".to_string());
        let outcome = apply_value_sources(&mut s, Some(&check), true, Some(&entry));
        assert_eq!(s.name, "Owner Name");
        assert_eq!(outcome.sources, vec![ChangeSource::StreamHeader]);
        assert!(outcome.static_skipped);
    }

    #[test]
    fn static_entry_is_skipped_for_known_owner_without_current_check() {
        let mut s = station();
        let mut entry = static_entry(&s);
        entry.name = "Static Name".to_string();
        let outcome = apply_value_sources(&mut s, None, true, Some(&entry));
        assert_eq!(s.name, "Test Radio");
        assert!(outcome.sources.is_empty());
        assert!(outcome.static_skipped);
    }

    #[test]
    fn static_entry_does_not_flap_with_replace_tables() {
        // the static list has a tag that the replace table rewrites
        let t = tables();
        let mut current = station();
        current.tags = "80s".to_string();
        let mut entry = static_entry(&current);
        entry.tags = "80's".to_string();

        let mut new = current.clone();
        apply_value_sources(&mut new, None, false, Some(&entry));
        normalize_station(&mut new, &t);
        assert_eq!(new, current);
        assert!(!static_entry_differs(&current, &entry, &t));

        entry.tags = "jazz".to_string();
        assert!(static_entry_differs(&current, &entry, &t));
    }

    #[test]
    fn change_uuid_is_reproducible() {
        let mut s = station();
        s.name = "New Name".to_string();
        let a = derive_change_uuid(&s.changeuuid, &s);
        let b = derive_change_uuid(&s.changeuuid, &s.clone());
        assert_eq!(a, b);
        let parsed = Uuid::parse_str(&a).expect("valid uuid");
        assert_eq!(parsed.get_version_num(), 8);
        assert_eq!(a.len(), 36);
    }

    #[test]
    fn change_uuid_depends_on_content_and_previous_change() {
        let s = station();
        let base = derive_change_uuid(&s.changeuuid, &s);

        let mut other_content = s.clone();
        other_content.tags = "rock".to_string();
        assert_ne!(base, derive_change_uuid(&s.changeuuid, &other_content));

        // changing back to an old content must not reuse the old uuid
        assert_ne!(base, derive_change_uuid("33333333-3333-3333-3333-333333333333", &s));

        // fields must not run into each other
        let mut a = s.clone();
        a.name = "ab".to_string();
        a.url = "c".to_string();
        let mut b = s.clone();
        b.name = "a".to_string();
        b.url = "bc".to_string();
        assert_ne!(
            derive_change_uuid(&s.changeuuid, &a),
            derive_change_uuid(&s.changeuuid, &b)
        );
    }

    #[test]
    fn change_uuid_ignores_state_that_is_not_content() {
        let s = station();
        let mut other = s.clone();
        other.votes = 99;
        other.clickcount = 5;
        other.lastcheckok = false;
        assert_eq!(
            derive_change_uuid(&s.changeuuid, &s),
            derive_change_uuid(&s.changeuuid, &other)
        );
    }

    #[test]
    fn table_hash_depends_on_content_only() {
        let a = tables();
        let b = tables();
        assert_eq!(a.hash(), b.hash());
        assert_eq!(a.hash().len(), 16);
        let c = ReplaceTables::new(
            map(&[("deutsch", "german")]),
            map(&[("80's", "80s"), ("music", "")]),
            map(&[("german", "de"), ("english", "en")]),
        );
        assert_ne!(a.hash(), c.hash());
    }

    #[test]
    fn warnings_are_only_reported_once() {
        let key = "test-warning-key";
        reset_warnings();
        assert!(warn_once(key));
        assert!(!warn_once(key));
        reset_warnings();
        assert!(warn_once(key));
    }
}
