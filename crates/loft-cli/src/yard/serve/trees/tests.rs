use serde_json::json;

#[test]
fn same_second_waiting_submissions_follow_local_arrival_within_each_log() {
    let wait = |tree, key, original, arrived| {
        json!({
            "tree": tree, "branch":"feat/shelf", "submission":key,
            "sent":{"at":"2026-10-22T09:30:00Z","revision":original}, "sentReached":arrived,
        })
    };
    let mut waits = vec![
        wait("/a", "later", 1, 9),
        wait("/b", "other", 1, 1),
        wait("/a", "earlier", 80, 7),
    ];
    super::order_waiting(&mut waits);
    assert_eq!(
        waits
            .iter()
            .map(|w| w["submission"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["earlier", "later", "other"]
    );
}
