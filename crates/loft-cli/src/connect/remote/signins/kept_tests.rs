//! A sign-in as `loft/remotes.json` keeps it, read and written without the file or a remote: what
//! it covers, when a token it keeps is given without a refresh, and what a refresh replaces in it.

use loftspec::change::publish::PublishedAt as Time;
use serde_json::{Map, Value, json};

use super::kept::{Kept, keep_issued};
use crate::connect::remote::oauth::Issued;
use crate::connect::remote::{Lapse, RemoteError};

const ADDRESS: &str = "https://remote.example/documents/one";
const OWN: &str = "https://remote.example/documents";
const NOTES: &str = "https://remote.example/notes";
const INBOX: &str = "https://remote.example/mail/inbox?view=all";
/// Long before any token below expires.
const NOW: u64 = 1_800_000_000;
const LATER: &str = "2100-01-01T00:00:00Z";

/// A sign-in in the shape of an earlier `loft`: the six members alone.
fn earlier() -> Value {
    json!({
        "tokenEndpoint": "https://remote.example/auth/token",
        "resource": OWN,
        "clientId": "client-1",
        "accessToken": "access-1",
        "expiresAt": LATER,
        "refreshToken": "refresh-1",
    })
}

/// `earlier` with `member` set to `value`.
fn with(member: &str, value: Value) -> Value {
    let mut entry = earlier();
    entry[member] = value;
    entry
}

/// What `entry`, kept for the address, reads as.
fn found(entry: Value) -> Result<Kept, RemoteError> {
    Kept::find(&Map::from_iter([(ADDRESS.to_owned(), entry)]), ADDRESS)
}

fn not_covered(resource: &str) -> Result<String, RemoteError> {
    Err(RemoteError::NotCovered {
        address: ADDRESS.to_owned(),
        resource: resource.to_owned(),
    })
}

#[test]
fn a_sign_in_in_the_shape_of_an_earlier_loft_covers_its_resource_alone() {
    let held = found(earlier()).unwrap();
    assert_eq!(held.wanted(ADDRESS, None), Ok(OWN.to_owned()));
    assert_eq!(held.wanted(ADDRESS, Some(OWN)), Ok(OWN.to_owned()));
    assert_eq!(held.wanted(ADDRESS, Some(NOTES)), not_covered(NOTES));
    assert_eq!(held.live(OWN, NOW).as_deref(), Some("access-1"));
    assert_eq!(held.refreshing, None);
    assert!(
        !held.records,
        "a sign-in without `resources` records no refresh"
    );
}

#[test]
fn a_sign_in_whose_companion_resources_do_not_read_still_serves_its_own_resource() {
    let issuer = "https://remote.example/auth";
    let cases = [
        (json!(3), None, json!("x")),
        (json!(null), None, json!([{ "resource": NOTES }])),
        // The derived reader would also read a list of a companion's values, in their order.
        (
            json!(null),
            None,
            json!([[NOTES, "notes", "access-9", LATER]]),
        ),
        (
            json!(issuer),
            Some(issuer),
            json!([{ "resource": NOTES, "kind": 3 }]),
        ),
    ];
    for (kept, read, resources) in cases {
        let mut entry = with("issuer", kept);
        entry["resources"] = resources.clone();
        let held = found(entry).unwrap();
        assert_eq!(held.sign_in.issuer.as_deref(), read, "{resources}");
        assert!(held.sign_in.resources.is_empty(), "{resources}");
        assert_eq!(
            held.wanted(ADDRESS, None),
            Ok(OWN.to_owned()),
            "{resources}"
        );
        assert_eq!(held.wanted(ADDRESS, Some(NOTES)), not_covered(NOTES));
        assert_eq!(held.live(OWN, NOW).as_deref(), Some("access-1"));
    }
}

#[test]
fn a_companion_resource_listed_on_another_origin_than_the_address_is_not_covered() {
    let others = [
        "https://elsewhere.example/notes",
        "https://remote.example:8443/notes",
    ];
    let listed = [NOTES, others[0], others[1]].map(|resource| {
        json!({ "resource": resource, "kind": resource, "accessToken": resource,
            "expiresAt": LATER })
    });
    let held = found(with("resources", json!(listed))).unwrap();
    assert_eq!(held.wanted(ADDRESS, Some(NOTES)), Ok(NOTES.to_owned()));
    assert_eq!(held.live(NOTES, NOW).as_deref(), Some(NOTES));
    for other in others {
        assert_eq!(held.wanted(ADDRESS, Some(other)), not_covered(other));
    }
}

#[test]
fn a_refresh_replaces_only_the_members_it_writes() {
    let issued = Issued {
        access_token: "access-9".to_owned(),
        expires_at: "2100-01-02T00:00:00Z".to_owned(),
        expires_in: 7200,
        refresh_token: "refresh-9".to_owned(),
    };
    // The remote's own token, in a sign-in without `resources` that a later `loft` added to.
    let entry = with("later", json!("kept by a later loft"));
    let mut refreshed = entry.clone();
    keep_issued(&mut refreshed, OWN, OWN, &issued);
    let mut expected = entry;
    expected["accessToken"] = json!("access-9");
    expected["expiresAt"] = json!("2100-01-02T00:00:00Z");
    expected["refreshToken"] = json!("refresh-9");
    assert_eq!(refreshed, expected, "no member is added or dropped");
    // A companion resource's token, which a record named.
    let mut entry = with("issuer", json!("https://remote.example/auth"));
    entry["resources"] = json!([
        { "resource": NOTES, "kind": "notes" },
        { "resource": INBOX, "kind": "inbox", "accessToken": "access-3", "expiresAt": LATER },
    ]);
    entry["refreshing"] = json!(NOTES);
    let mut refreshed = entry.clone();
    keep_issued(&mut refreshed, OWN, NOTES, &issued);
    let mut expected = entry;
    expected.as_object_mut().unwrap().remove("refreshing");
    expected["refreshToken"] = json!("refresh-9");
    expected["resources"][0]["accessToken"] = json!("access-9");
    expected["resources"][0]["expiresAt"] = json!("2100-01-02T00:00:00Z");
    expected["resources"][0]["expiresIn"] = json!(7200);
    assert_eq!(
        refreshed, expected,
        "the remote's own token and the inbox's are kept"
    );
}

#[test]
fn a_sign_in_that_holds_resources_records_each_refresh_even_where_they_do_not_read() {
    assert!(!found(earlier()).unwrap().records);
    let listed = json!([{ "resource": NOTES, "kind": "notes" }]);
    for resources in [json!([]), json!("x"), json!(null), listed] {
        let held = found(with("resources", resources.clone())).unwrap();
        assert!(held.records, "{resources}");
    }
}

#[test]
fn a_record_that_is_not_a_string_reads_as_a_lapsed_sign_in() {
    let lapsed = Err(RemoteError::Lapsed {
        address: ADDRESS.to_owned(),
        error: Lapse::Unreadable("a recorded refresh does not read".to_owned()),
    });
    for record in [
        json!({ "resource": NOTES }),
        json!(3),
        json!(null),
        json!([NOTES]),
    ] {
        let read = found(with("refreshing", record.clone())).map(|held| held.refreshing);
        assert_eq!(read, lapsed, "{record}");
    }
    let held = found(with("refreshing", json!(NOTES))).unwrap();
    assert_eq!(held.refreshing.as_deref(), Some(NOTES));
    // A recorded refresh is repeated before a token is given, however long it has left.
    assert_eq!(held.fresh(OWN, NOW).as_deref(), Some("access-1"));
    assert_eq!(held.live(OWN, NOW), None);
    assert_eq!(found(earlier()).unwrap().refreshing, None);
}

/// The access token given at [`NOW`], without a refresh, for a companion resource whose token
/// expires `left` seconds later and is kept with `expires_in` as its lifetime, or without one.
fn given(left: u64, expires_in: Option<Value>) -> Option<String> {
    let expires_at = Time::from_unix_seconds(NOW + left).unwrap().to_string();
    let mut notes = json!({ "resource": NOTES, "kind": "notes", "accessToken": "access-2",
        "expiresAt": expires_at });
    if let Some(expires_in) = expires_in {
        notes["expiresIn"] = expires_in;
    }
    let inbox = json!({ "resource": INBOX, "kind": "inbox", "accessToken": "access-3",
        "expiresAt": LATER });
    let held = found(with("resources", json!([notes, inbox]))).unwrap();
    assert_eq!(held.wanted(ADDRESS, Some(NOTES)), Ok(NOTES.to_owned()));
    assert_eq!(held.live(INBOX, NOW).as_deref(), Some("access-3"));
    held.live(NOTES, NOW)
}

#[test]
fn a_companion_resource_s_token_is_given_until_it_has_lived_half_of_its_lifetime() {
    // Half of 3601 seconds is 1800.5: with 1801 left, 1800 have passed, and with 1800, 1801.
    for lifetime in [3600, 3601] {
        let before = given(1801, Some(json!(lifetime)));
        assert_eq!(before.as_deref(), Some("access-2"), "{lifetime}");
        assert_eq!(given(1800, Some(json!(lifetime))), None, "{lifetime}");
    }
}

#[test]
fn a_token_whose_last_five_minutes_begin_before_its_half_is_given_until_they_begin() {
    let before = given(301, Some(json!(400)));
    assert_eq!(before.as_deref(), Some("access-2"));
    assert_eq!(given(300, Some(json!(400))), None);
}

#[test]
fn a_token_kept_without_its_lifetime_is_given_until_its_last_five_minutes() {
    assert_eq!(given(301, None).as_deref(), Some("access-2"));
    assert_eq!(given(300, None), None);
}

#[test]
fn a_lifetime_that_does_not_read_is_none_and_leaves_every_companion_resource_covered() {
    for unread in [json!("3600"), json!(-3600), json!(3600.5), json!(null)] {
        let token = given(301, Some(unread.clone()));
        assert_eq!(token.as_deref(), Some("access-2"), "{unread}");
        assert_eq!(given(300, Some(unread.clone())), None, "{unread}");
    }
}
