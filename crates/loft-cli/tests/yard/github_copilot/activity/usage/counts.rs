//! Which tokens a request is told of with, by what the runtime counted: the input that no cache held,
//! what was read from the cache and written to it, and the output, whose reasoning it holds already.

use rusqlite::types::Value as Sql;
use serde_json::{Value, json};

use super::store::{Store, text};
use super::{begun, moment, spent, stops, tokens};

/// The tokens told of the requests the runtime counted as `counts`, each its input, what of that was
/// read from the cache and written to it, and its output. One that follows them is told of too.
fn told_of(counts: impl IntoIterator<Item = [Sql; 4]>) -> Vec<Value> {
    let yard = begun();
    let store = Store::new(&yard);
    let names = [
        "input_tokens",
        "cache_read_tokens",
        "cache_write_tokens",
        "output_tokens",
    ];
    for counts in counts {
        let row: Vec<(&str, Sql)> = names.into_iter().zip(counts).collect();
        store.row(&row);
    }
    store.made(0, &moment(2, 0), [1, 0, 0, 1]);
    stops(&yard, 3);
    let mut told = tokens(&yard);
    assert_eq!(told.pop(), Some(spent(1, 0, 0, 1)));
    told
}

fn count(count: i64) -> Sql {
    Sql::Integer(count)
}

#[test]
fn the_cached_parts_of_the_input_are_told_apart_from_the_fresh_and_no_reasoning_is_added() {
    let (counted, told): (Vec<[i64; 4]>, Vec<Value>) = [
        ([43754, 29135, 14616, 196], spent(3, 29135, 14616, 196)),
        ([107, 33, 0, 19], spent(74, 33, 0, 19)),
        ([50, 0, 0, 1], spent(50, 0, 0, 1)),
        // All of it came from the cache or went there, and a count of zero is a count.
        ([50, 30, 20, 0], spent(0, 30, 20, 0)),
        ([0, 0, 0, 0], spent(0, 0, 0, 0)),
    ]
    .into_iter()
    .unzip();
    let counted = counted.into_iter().map(|counts| counts.map(count));
    assert_eq!(told_of(counted), told);
}

#[test]
fn a_count_the_runtime_leaves_out_is_left_out_and_so_is_the_fresh_input_it_would_have_told_of() {
    let none = || Sql::Null;
    let told = told_of([
        [count(107), none(), count(0), count(19)],
        [count(107), count(33), none(), count(19)],
        [count(107), none(), none(), count(19)],
        [count(107), count(33), count(0), none()],
        [none(), count(33), count(0), count(19)],
        // The cache's count is one by itself.
        [none(), count(33), none(), none()],
        [none(), none(), count(20), none()],
        [none(), count(33), count(0), none()],
        // A model that reports no usage leaves a row with no more than a zero in it.
        [none(), none(), count(0), none()],
        [none(), count(0), count(0), none()],
        [none(), none(), none(), none()],
    ]);
    let whole = [
        json!({"cacheWrite": 0, "output": 19}),
        json!({"cacheRead": 33, "output": 19}),
        json!({"output": 19}),
        json!({"input": 74, "cacheRead": 33, "cacheWrite": 0}),
        json!({"cacheRead": 33, "cacheWrite": 0, "output": 19}),
        json!({"cacheRead": 33}),
        json!({"cacheWrite": 20}),
        json!({"cacheRead": 33, "cacheWrite": 0}),
    ];
    assert_eq!(told, whole);
}

#[test]
fn a_request_with_a_count_that_cannot_be_one_adds_nothing() {
    let mut rows = Vec::new();
    for place in 0..4 {
        for bad in [
            count(-1),
            count(i64::MIN),
            count(i64::MAX),
            Sql::Real(1.5),
            Sql::Real(1e300),
            text("SECRET"),
            text(""),
            Sql::Blob(vec![1]),
        ] {
            let mut counts = [107, 33, 0, 19].map(count);
            counts[place] = bad;
            rows.push(counts);
        }
    }
    // More of the input came from the cache or went there than there was.
    let most = (1 << 53) - 1;
    let more = [
        [107, 108, 0, 19],
        [107, 0, 108, 19],
        [107, 60, 48, 19],
        [most, most, most, 19],
    ];
    rows.extend(more.map(|counts| counts.map(count)));
    rows.push([count(107), count(108), Sql::Null, count(19)]);
    rows.push([count(107), Sql::Null, count(108), count(19)]);
    assert_eq!(told_of(rows), Vec::<Value>::new());
}
