//! Dynamic registration of public clients (RFC 7591): a client names its redirect URIs, each
//! `https` or `http` on the loopback interface, and the grants it uses, and authenticates at the
//! token endpoint with no secret. A loopback redirect matches a registered one on any port
//! (RFC 8252).

use serde_json::{Value, json};

use crate::http::problem::refusal;
use crate::http::{Request, Response};
use crate::remote::problem::oauth;
use crate::remote::{PUBLISHED_FROM, State};

use super::auth::loopback;

pub(crate) fn register(state: &mut State, request: &Request) -> Response {
    if let Some(error) = &state.scenario.refused_registration {
        return oauth(error);
    }
    if let Some(retry_after) = &state.scenario.limited_registrations {
        let mut limited = refusal("rate_limited");
        let header = ("Retry-After".to_owned(), retry_after.clone());
        limited.headers.push(header);
        return limited;
    }
    let Ok(metadata) = serde_json::from_slice::<Value>(&request.body) else {
        return oauth("invalid_client_metadata");
    };
    let uris: Vec<String> = metadata["redirect_uris"]
        .as_array()
        .map(|uris| {
            uris.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if uris.is_empty()
        || uris
            .iter()
            .any(|uri| !uri.starts_with("https://") && !loopback(uri))
    {
        return oauth("invalid_redirect_uri");
    }
    let mut grants: Vec<&str> = metadata["grant_types"]
        .as_array()
        .map(|grants| grants.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    grants.sort_unstable();
    if metadata["token_endpoint_auth_method"] != "none"
        || grants != ["authorization_code", "refresh_token"]
    {
        return oauth("invalid_client_metadata");
    }
    let client_id = state.auth.register(uris.clone());
    let mut answer = metadata;
    answer["client_id"] = json!(client_id);
    answer["client_id_issued_at"] = json!(PUBLISHED_FROM);
    Response::json(201, &answer)
}
