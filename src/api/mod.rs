//! What does not depend on the web server: the data structures of the API
//! (`data`), the cache backends (`cache`), the parameters of a request and
//! the endpoints that the web server (`src/api_axum/`) answers through
//! `do_api_calls` (`calls`).

pub mod all_params;
pub mod api_response;
pub mod cache;
mod calls;
pub mod data;
pub mod parameters;
pub mod voter;

pub use api_response::ApiResponse;
pub use calls::do_api_calls;
