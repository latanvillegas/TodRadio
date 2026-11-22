//! What the web servers share: the data structures of the API (`data`),
//! the cache backends (`cache`), the parameters of a request and the
//! endpoints that do not depend on a web server (`calls`). The old web
//! server itself is in `rouille_server`.

pub mod all_params;
pub mod api_response;
pub mod cache;
mod calls;
pub mod data;
pub mod parameters;
mod rouille_server;

pub use api_response::ApiResponse;
pub use calls::do_api_calls;
pub use rouille_server::start;
