//! When `loft yard flush` refreshes a kept sign-in whose access token has not expired: once half of
//! the lifetime kept with the token has passed; and what such a run and the next one do where the
//! authorization server's answer does not arrive.

use serde_json::{Value, json};
use software_plant::remote::wire::{pairs, value};
use software_plant::remote::{Remote, RemoteScenario};
use software_plant::yard_server::Behavior;

use super::{batches, bearers, companion, kept, kept_token, token_requests, waiting};
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::{granted_over, keep, real_now};
use crate::common::yard::Yard;
use crate::yard::connected::mode::{come_back_after, entries, flush};

/// The lifetime of each access token that a remote of these tests issues, in seconds.
const ISSUED: u64 = 7200;

/// A remote under `scenario`, whose Yard Server takes every version and whose access tokens live
/// [`ISSUED`] seconds.
fn under(scenario: RemoteScenario) -> Remote {
    let scenario = scenario.expiring_in(ISSUED);
    Remote::start(scenario.accompanied_by(companion(Behavior::Accepting)))
}

/// Keeps a sign-in to `remote` over its Yard Server whose access tokens expire `left` seconds from
/// now, that of the Yard Server kept with `expires_in` as its lifetime, or without one.
fn keep_lived(yard: &Yard, remote: &Remote, left: u64, expires_in: Option<u64>) {
    let mut sign_in = granted_over(remote, &["yard"], left);
    if let Some(expires_in) = expires_in {
        sign_in["resources"][0]["expiresIn"] = json!(expires_in);
    }
    keep(&yard.scratch, &json!({ remote.address(): sign_in }));
}

/// The refresh token and the resource of each refresh that `remote` received, in order.
fn refreshes(remote: &Remote) -> Vec<[String; 2]> {
    let requests = remote.requests().into_iter();
    let refreshes = requests.filter(|request| request.path == "/auth/token");
    refreshes
        .map(|request| {
            let form = pairs(&String::from_utf8_lossy(&request.body));
            ["refresh_token", "resource"].map(|name| value(&form, name).unwrap().to_owned())
        })
        .collect()
}

/// Runs a flush that gets no answer to a refresh: it ends `failed`, and every entry stays.
fn unanswered(yard: &Yard) {
    let put = entries(yard);
    let (code, failed) = flush(yard, &[]);
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(entries(yard), put, "every entry stays");
}

/// Runs a flush once the pause that a failed run left for the Yard Server of `remote` is over.
fn next_run(yard: &Yard, remote: &Remote) -> (Option<i32>, Value) {
    come_back_after(yard, &remote.companion("yard"), real_now() - 1);
    flush(yard, &[])
}

#[test]
fn a_token_past_half_of_its_lifetime_is_refreshed_before_the_first_batch() {
    let (yard, remote) = (Yard::new(), under(RemoteScenario::accepting(KEY)));
    keep_lived(&yard, &remote, 1800, Some(3600));
    let earlier = kept(&yard, &remote);
    waiting(&yard, &remote, 17);
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["sent"]), (Some(0), &json!(17)), "{sent}");
    let paths: Vec<String> = remote.requests().into_iter().map(|one| one.path).collect();
    assert_eq!(paths, ["/auth/token", "/yard/batches", "/yard/batches"]);
    let later = kept(&yard, &remote);
    let (before, after) = (&earlier["resources"][0], &later["resources"][0]);
    let successor = kept_token(&yard, &remote);
    assert_ne!(before["accessToken"], successor.as_str());
    assert_eq!(bearers(&remote), [successor.clone(), successor]);
    assert_eq!(after["expiresIn"], ISSUED);
    assert_ne!(after["expiresAt"], before["expiresAt"]);
    assert_ne!(later["refreshToken"], earlier["refreshToken"]);
    assert_eq!(later["accessToken"], earlier["accessToken"]);
    assert_eq!(later.get("expiresIn"), None, "the remote's own has none");
}

#[test]
fn a_token_before_half_of_its_lifetime_is_sent_with_no_request_for_a_token() {
    let (yard, remote) = (Yard::new(), under(RemoteScenario::accepting(KEY)));
    keep_lived(&yard, &remote, 2400, Some(3600));
    sent_as_kept(&yard, &remote);
}

#[test]
fn a_token_kept_without_its_lifetime_is_sent_with_no_request_for_a_token_until_it_expires_soon() {
    let (yard, remote) = (Yard::new(), under(RemoteScenario::accepting(KEY)));
    keep_lived(&yard, &remote, 600, None);
    sent_as_kept(&yard, &remote);
    keep_lived(&yard, &remote, 299, None);
    waiting(&yard, &remote, 1);
    flush(&yard, &[]);
    assert_eq!(token_requests(&remote), 1, "in its last 5 minutes");
}

/// Runs a flush of one entry that sends the token kept for the Yard Server of `remote`, asks for
/// no other and leaves the sign-in as it was.
fn sent_as_kept(yard: &Yard, remote: &Remote) {
    let before = kept(yard, remote);
    waiting(yard, remote, 1);
    let (code, sent) = flush(yard, &[]);
    assert_eq!((code, &sent["sent"]), (Some(0), &json!(1)), "{sent}");
    assert_eq!(token_requests(remote), 0);
    assert_eq!(kept(yard, remote), before);
    assert_eq!(bearers(remote), [kept_token(yard, remote)]);
}

#[test]
fn an_early_refresh_whose_answer_is_lost_is_repeated_by_the_next_run_which_sends_every_entry() {
    let scenario = RemoteScenario::accepting(KEY).losing_a_refresh_answer();
    let (yard, remote) = (Yard::new(), under(scenario));
    keep_lived(&yard, &remote, 1200, Some(3600));
    let earlier = kept(&yard, &remote);
    waiting(&yard, &remote, 2);
    unanswered(&yard);
    assert_eq!((token_requests(&remote), batches(&remote)), (1, 0));
    let (code, sent) = next_run(&yard, &remote);
    assert_eq!((code, &sent["sent"]), (Some(0), &json!(2)), "{sent}");
    let presented = earlier["refreshToken"].as_str().unwrap().to_owned();
    let refresh = [presented, remote.companion("yard")];
    assert_eq!(refreshes(&remote), [refresh.clone(), refresh]);
    assert_eq!(remote.refreshes(), 1, "the repeat is answered as the first");
    let successor = kept_token(&yard, &remote);
    assert_ne!(earlier["resources"][0]["accessToken"], successor.as_str());
    assert_eq!(bearers(&remote), [successor]);
    assert_eq!(entries(&yard).len(), 0);
}

#[test]
fn where_the_repeat_of_an_early_refresh_gets_no_answer_either_the_earlier_token_is_sent() {
    let (yard, remote) = (Yard::new(), under(RemoteScenario::accepting(KEY)));
    // The token endpoint alone is out of reach: the Yard Server still answers.
    let unreachable = Remote::start(RemoteScenario::refusing(KEY));
    keep_lived(&yard, &remote, 1200, Some(3600));
    let mut sign_in = kept(&yard, &remote);
    sign_in["tokenEndpoint"] = json!(format!("{}/auth/token", unreachable.origin()));
    keep(&yard.scratch, &json!({ remote.address(): sign_in }));
    waiting(&yard, &remote, 1);
    unanswered(&yard);
    assert_eq!(batches(&remote), 0);
    let recorded = kept(&yard, &remote);
    assert_eq!(recorded["refreshing"], remote.companion("yard"));
    let (code, sent) = next_run(&yard, &remote);
    assert_eq!((code, &sent["sent"]), (Some(0), &json!(1)), "{sent}");
    assert_eq!(bearers(&remote), [kept_token(&yard, &remote)]);
    assert_eq!(kept(&yard, &remote), recorded, "the record stays");
}
