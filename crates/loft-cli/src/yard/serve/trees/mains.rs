//! Each sub-assembly's main as the list names it (the Feature "See a split feature"): by the
//! main's name, and its label once it has one, where the list holds the main's Yard Log; else by
//! the short form of the main's key.

use std::collections::HashMap;

use serde_json::{Value, json};
use yardlog::YardLogKey;

/// A sub-assembly's main by its key, named by the short form of it until the list finds the main.
pub fn unnamed(key: YardLogKey) -> Value {
    let short = key.short();
    json!({ "key": key.to_string(), "short": short, "name": short })
}

/// Names the main of each sub-assembly `trees`, the trees of the list, hold, as the main's own
/// entry names it where any of them holds it.
pub fn name<'a>(trees: impl Iterator<Item = &'a mut Value>) {
    let mut trees: Vec<&mut Value> = trees.collect();
    let named: HashMap<String, Value> = (trees.iter())
        .flat_map(|tree| tree["assemblies"].as_array().into_iter().flatten())
        .filter_map(|entry| {
            Some((
                entry["key"].as_str()?.to_owned(),
                naming(&entry["assembly"]),
            ))
        })
        .collect();
    for tree in &mut trees {
        let entries = tree.get_mut("assemblies").and_then(Value::as_array_mut);
        for entry in entries.into_iter().flatten() {
            let main = (entry.get_mut("assembly"))
                .and_then(|assembly| assembly.get_mut("main"))
                .and_then(Value::as_object_mut);
            let Some(main) = main else {
                continue;
            };
            let found = main.get("key").and_then(Value::as_str);
            if let Some(Value::Object(found)) = found.and_then(|key| named.get(key)) {
                main.extend(found.clone());
            }
        }
    }
}

/// The name of an Assembly of the list, with its label where it has one.
fn naming(assembly: &Value) -> Value {
    let mut named = json!({ "name": assembly["name"] });
    if let Some(label) = assembly.get("label") {
        named["label"] = label.clone();
    }
    named
}
