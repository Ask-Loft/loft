use super::*;

#[test]
fn a_copilot_denial_is_distinct_from_a_command_that_ran_and_failed() {
    for client in CLIENTS {
        let yard = open();
        let runs = Tool::Runs("tee file");
        for (call, kind) in [("one", "denied"), ("two", "failure")] {
            all(
                &yard,
                &[
                    client.begins(&yard, "s2", call, runs),
                    client.ran(&yard, "s2", (call, runs), &json!({"result_type":kind})),
                ],
            );
        }
        let events = waiting(&yard);
        let ends: Vec<_> = events.iter().filter(|e| e["kind"] == "tool.end").collect();
        assert_eq!(ends.len(), 2);
        assert!(ends.iter().all(|e| e["failed"] == true));
        assert_eq!(ends[0]["denied"], true);
        assert!(ends[1].get("denied").is_none());
    }
}
