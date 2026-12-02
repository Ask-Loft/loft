//! The token endpoint: a code exchanged once, with its verifier, its redirect and one resource its
//! authorization request named, for an access token for that resource alone and a refresh token
//! for the sign-in; and a refresh for one resource the sign-in holds, which rotates the refresh
//! token and issues an access token for that resource alone, answers a rotated one again for the
//! resource its rotation named within the grace window until its successor rotates, and revokes
//! the whole sign-in otherwise. A token request names exactly one resource: one that names none,
//! more than one, or one the scenario does not serve is refused before the code or the refresh
//! token is read, and a resource that a live refresh token's sign-in does not hold is refused with
//! nothing rotated.

use super::Form;
use super::auth::{Exchange, Issued, Refreshed};
use crate::http::{Request, Response};
use crate::remote::State;
use crate::remote::problem::oauth;

/// Whether `request` asks the token endpoint for a refresh.
pub(crate) fn refreshing(request: &Request) -> bool {
    request.path == "/auth/token"
        && Form::read(&String::from_utf8_lossy(&request.body)).field("grant_type")
            == "refresh_token"
}

pub(crate) fn token(state: &mut State, request: &Request) -> Response {
    let form = Form::read(&String::from_utf8_lossy(&request.body));
    match form.field("grant_type").as_str() {
        "authorization_code" => exchange(state, &form),
        "refresh_token" => refresh(state, &form),
        _ => oauth("unsupported_grant_type"),
    }
}

/// The one resource that the token request `form` names, with the scopes it accepts: nothing,
/// where the request names no resource, more than one, or one the scenario does not serve.
fn named(state: &State, form: &Form) -> Option<(String, Vec<String>)> {
    let [resource]: [String; 1] = form.fields("resource").try_into().ok()?;
    let accepted = state.accepted(&resource)?;
    Some((resource, accepted))
}

/// A code exchange, judged in order: a single resource, one the scenario serves, before anything
/// else; then a scenario that refuses every exchange; then the code itself, as the authorization
/// server judges it.
fn exchange(state: &mut State, form: &Form) -> Response {
    let Some((resource, accepted)) = named(state, form) else {
        return oauth("invalid_target");
    };
    if let Some(error) = &state.scenario.refused_exchange {
        return oauth(error);
    }
    let field = |name| form.field(name);
    let (code, client_id, redirect_uri, verifier) = (
        field("code"),
        field("client_id"),
        field("redirect_uri"),
        field("code_verifier"),
    );
    let presented = Exchange {
        code: &code,
        client_id: &client_id,
        redirect_uri: &redirect_uri,
        verifier: &verifier,
    };
    let token = Issued {
        resource: &resource,
        accepted: &accepted,
        expires_in: state.scenario.expires_in,
    };
    match state.auth.exchange(&presented, &token) {
        Ok(answer) => Response::json(200, &answer),
        Err(error) => oauth(error),
    }
}

/// A refresh, judged in order: a single resource, one the scenario serves, before the refresh
/// token is read; then a lapsing scenario; then the refresh token itself, as the authorization
/// server judges it. A refresh that rotates loses its answer where the scenario says so.
fn refresh(state: &mut State, form: &Form) -> Response {
    let Some((resource, accepted)) = named(state, form) else {
        return oauth("invalid_target");
    };
    if state.scenario.lapsed {
        return oauth("invalid_grant");
    }
    let token = Issued {
        resource: &resource,
        accepted: &accepted,
        expires_in: state.scenario.expires_in,
    };
    let (presented, client_id) = (form.field("refresh_token"), form.field("client_id"));
    match state
        .auth
        .refresh(&presented, &client_id, &token, state.scenario.grace)
    {
        Ok(Refreshed::Rotated(answer)) => {
            state.answer_lost = std::mem::take(&mut state.scenario.losing_refresh);
            Response::json(200, &answer)
        }
        Ok(Refreshed::Repeated(answer)) => Response::json(200, &answer),
        Err(error) => oauth(error),
    }
}
