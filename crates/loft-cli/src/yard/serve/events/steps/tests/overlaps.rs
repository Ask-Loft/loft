use super::*;

#[test]
fn an_overlap_counts_only_in_the_same_request_in_either_reporting_order() {
    for class in ["compare", "write"] {
        for (first, together) in [(true, true), (false, true), (true, false), (false, false)] {
            let tools: &[&str] = if together {
                &["Bash", "Bash"]
            } else {
                &["Bash"]
            };
            let mut s = Session::new();
            s.at(0, "turn.start", &json!({}));
            if first {
                s.asks(1, tools);
            }
            s.runs((2, 3), "Bash", &json!({"shellWork":class}));
            if !together {
                s.asks(3, &["Bash"]);
            }
            s.runs((3, 4), "Bash", &json!({"shellWork":"check"})).at(
                2,
                "shell.edit",
                &json!({"call":"Bash-2","beside":[["Bash-3",1_767_261_603_u64]]}),
            );
            if !first {
                s.asks(5, tools);
            }
            let expected = if together {
                steps(&[("change", 1)])
            } else {
                steps(&[("study", 1), ("check", 1)])
            };
            assert_eq!(s.kinds(), expected, "{class} {first} {together}");
        }
    }
}
