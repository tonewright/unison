//! Translate bundled TOML into typed profile expressions in Cargo's output
//! directory. The library indexes those definitions with the same compiler
//! it uses for caller-supplied profiles. No parser is linked by default.

use std::{env, fs, path::PathBuf};
use toml::{Table, Value};

// Emit string values as escaped literals. Only schema field names become
// Rust identifiers. Unknown keys fail the build instead of being dropped.
fn field(key: &str, value: &Value) -> String {
    let text = || format!("{:?}.into()", value.as_str().expect("expected text"));
    match key {
        "name" | "left" | "right" => text(),
        "role" | "twist_of" | "pattern" | "center" | "center_numbered" => {
            format!("Some({})", text())
        }
        "aliases" | "protected" | "protected_prefixes" | "review_prefixes" | "direct_only" => {
            let items = value
                .as_array()
                .unwrap()
                .iter()
                .map(|s| format!("{:?}.into()", s.as_str().unwrap()))
                .collect::<Vec<_>>();
            format!("vec![{}]", items.join(","))
        }
        "sided" | "numbered" if value.is_str() => format!("Some({})", text()),
        "sided" | "numbered" => value.as_bool().unwrap().to_string(),
        "version" | "offset" => value.as_integer().unwrap().to_string(),
        "segment" => format!("Some({})", value.as_integer().unwrap()),
        "ignore_ascii_case" => format!("Some({})", value.as_bool().unwrap()),
        "chain" | "kind" => match value.as_str().unwrap() {
            "hair" => "Some(crate::chains::Kind::Hair)".into(),
            "skirt" => "Some(crate::chains::Kind::Skirt)".into(),
            "cloth" => "Some(crate::chains::Kind::Cloth)".into(),
            other => panic!("unknown chain kind {other}"),
        },
        "helpers" | "helper_format" => {
            let pairs = value
                .as_table()
                .unwrap()
                .iter()
                .map(|(key, v)| format!("({key:?}.into(),{:?}.into())", v.as_str().unwrap()))
                .collect::<Vec<_>>();
            format!("std::collections::BTreeMap::from([{}])", pairs.join(","))
        }
        "chains" => {
            let rules=value.as_table().unwrap().iter().map(|(key,value)|{
                let rule=value.as_table().unwrap();
                for field in rule.keys(){
                    assert!(matches!(field.as_str(),"name"|"pattern"|"unsided"|"kind"),"unknown chain field {field}");
                }
                let name=rule["name"].as_str().unwrap();
                let pattern=rule["pattern"].as_str().unwrap();
                let unsided=rule.get("unsided").map_or("None".into(),|v|field("pattern",v));
                let kind=rule.get("kind").map_or("None".into(),|v|field("kind",v));
                format!("({key:?}.into(), super::ChainRule{{name:{name:?}.into(),pattern:{pattern:?}.into(),unsided:{unsided},kind:{kind}}})")
            }).collect::<Vec<_>>();
            format!("std::collections::BTreeMap::from([{}])", rules.join(","))
        }
        "side" => format!("Some(Sides{{{}}})", fields(value.as_table().unwrap())),
        "format" => format!("Formats{{{}}}", fields(value.as_table().unwrap())),
        "bones" => {
            let rules = value
                .as_table()
                .unwrap()
                .iter()
                .map(|(key, value)| {
                    let rule = value.as_table().unwrap();
                    assert!(rule.contains_key("name"), "missing stem for {key}");
                    format!(
                        "({key:?}.into(),BoneRule{{{} ..BoneRule::new(String::new())}})",
                        fields(rule)
                    )
                })
                .collect::<Vec<_>>();
            format!("std::collections::BTreeMap::from([{}])", rules.join(","))
        }
        _ => panic!("unsupported field in bundled profile {key:?}"),
    }
}

fn fields(table: &Table) -> String {
    table
        .iter()
        .map(|(key, v)| format!("{key}: {},", field(key, v)))
        .collect()
}

fn read(path: &str) -> Table {
    println!("cargo:rerun-if-changed={path}");
    let text = fs::read_to_string(path).unwrap();
    toml::from_str(&text).unwrap_or_else(|e| panic!("{path} {e}"))
}

// Keep the historical grammar separate. It accepts multiple simultaneous
// side conventions and namespace-specific aliases in a fixed precedence.
fn imports() -> String {
    fn strings(v: &Value) -> Vec<&str> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect()
    }
    let data = read("profiles/compatibility/imports.toml");
    let mut fields = String::new();
    for (key, value) in data {
        let literals = match key.as_str() {
            "special_namespace" | "deform_prefix" | "twist" => {
                format!("{:?}", value.as_str().unwrap())
            }
            "local" | "segments" => format!("&{:?}", strings(&value)),
            "prefixes" | "suffixes" | "import_prefixes" => {
                let pairs = value
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(strings)
                    .collect::<Vec<_>>();
                format!("&{pairs:?}")
            }
            "middle" | "sided" | "import_center" | "import_side" | "mix_center" | "mix_side" => {
                let rows = value
                    .as_table()
                    .unwrap()
                    .iter()
                    .map(|(name, aliases)| format!("({name:?},&{:?})", strings(aliases)))
                    .collect::<Vec<_>>();
                format!("&[{}]", rows.join(","))
            }
            _ => panic!("unknown group {key} in compatibility imports"),
        };
        fields.push_str(&format!("{key}:{literals},"));
    }
    format!("Imports{{{fields}}}")
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("imports.rs"), imports()).unwrap();
    for name in ["default", "generic", "mixamo", "rigify", "mmd", "literal"] {
        let path = format!("profiles/{name}.toml");
        let data = read(&path);
        assert!(
            data.contains_key("name") && data.get("version").and_then(Value::as_integer) == Some(1),
            "missing name or unsupported version in {path}"
        );
        if name == "default" {
            for field in ["side", "format", "ignore_ascii_case"] {
                assert!(data.contains_key(field), "missing {field} in {path}");
            }
        }
        let expr = format!(
            "NamingProfile{{{} ..NamingProfile::builder(String::new())}}",
            fields(&data)
        );
        fs::write(out.join(format!("{name}.rs")), expr).unwrap();
    }
}
