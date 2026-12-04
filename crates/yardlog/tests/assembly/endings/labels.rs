//! An Assembly's labels: its labels file as `yardlabels/1` and back, the labels a publish gives
//! the Assemblies it labels, and two copies of one labels file joined.

use yardlog::assembly::labels::{AssemblyLabel, Bound, Labels, Unlabeled, allocate, join};
use yardlog::codec::labels::{read_labels, write_labels};
use yardlog::{Key, Time, YardLogKey};

fn key(last: u32) -> Key {
    Key::parse(&format!("01a00000-0000-7000-8000-{last:012x}")).unwrap()
}

fn label(number: u64) -> AssemblyLabel {
    AssemblyLabel::new(number).unwrap()
}

fn bound(node: u32, label: Option<&str>) -> Bound {
    Bound {
        node: key(node),
        label: label.map(str::to_owned),
    }
}

fn at(seconds: u64) -> Time {
    Time::from_unix_seconds(seconds).unwrap()
}

#[test]
fn a_labels_file_names_its_format_the_assembly_s_key_and_label_and_each_node_in_key_order() {
    let labels = Labels::new(
        YardLogKey::new(key(0xa)),
        label(12),
        vec![bound(2, None), bound(1, Some("RQ-7"))],
    );
    let text = write_labels(&labels);
    assert_eq!(
        text,
        "format: yardlabels/1
assembly: 01a00000-0000-7000-8000-00000000000a
label: A-12
nodes:
  - node: 01a00000-0000-7000-8000-000000000001
    label: RQ-7
  - node: 01a00000-0000-7000-8000-000000000002
"
    );
    assert_eq!(read_labels(text.as_bytes()).unwrap(), labels);
}

#[test]
fn a_labels_file_of_another_format_or_label_does_not_read() {
    let file = |format: &str, label: &str| {
        format!(
            "format: {format}\nassembly: 01a00000-0000-7000-8000-00000000000a\nlabel: {label}\n"
        )
    };
    assert!(read_labels(file("yardlabels/1", "A-1").as_bytes()).is_ok());
    let newer = read_labels(file("yardlabels/2", "A-1").as_bytes()).unwrap_err();
    assert!(newer.error.message.contains("yardlabels/2"), "{newer}");
    for wrong in ["A-0", "A-01", "B-1", "A-"] {
        assert!(
            read_labels(file("yardlabels/1", wrong).as_bytes()).is_err(),
            "{wrong}"
        );
    }
}

#[test]
fn labels_follow_the_highest_held_in_the_order_the_assemblies_reached_the_branch() {
    let unlabeled = |last, reached| Unlabeled {
        key: YardLogKey::new(key(last)),
        reached,
    };
    let given = allocate(
        [label(2), label(7), label(3)],
        vec![
            unlabeled(1, None),
            unlabeled(2, Some(at(300))),
            unlabeled(3, Some(at(100))),
            unlabeled(4, Some(at(300))),
        ],
    );
    let given: Vec<(Key, u64)> = given
        .iter()
        .map(|(assembly, label)| (assembly.key(), label.number()))
        .collect();
    assert_eq!(
        given,
        [(key(3), 8), (key(2), 9), (key(4), 10), (key(1), 11)]
    );
    let first = allocate([], vec![unlabeled(5, None)]);
    assert_eq!(first[0].1.to_string(), "A-1");
}

#[test]
fn two_copies_of_a_labels_file_join_where_they_agree_and_name_what_they_disagree_on() {
    let assembly = YardLogKey::new(key(0xa));
    let ours = Labels::new(
        assembly,
        label(3),
        vec![bound(1, Some("RQ-1")), bound(3, None)],
    );
    let theirs = Labels::new(
        assembly,
        label(3),
        vec![bound(2, Some("RQ-2")), bound(3, None)],
    );
    let joined = join(&ours, &theirs).unwrap();
    let nodes: Vec<Key> = joined.nodes.iter().map(|bound| bound.node).collect();
    assert_eq!(nodes, [key(1), key(2), key(3)]);
    let relabeled = Labels::new(assembly, label(4), Vec::new());
    assert!(join(&ours, &relabeled).unwrap_err().contains("A-3 and A-4"));
    let node_apart = Labels::new(assembly, label(3), vec![bound(1, Some("RQ-9"))]);
    let message = join(&ours, &node_apart).unwrap_err();
    assert!(message.contains("RQ-1 and RQ-9"), "{message}");
}
