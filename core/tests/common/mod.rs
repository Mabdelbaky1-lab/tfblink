//! A small invented provider list with three versions, so that the tests need no real one.
#![allow(dead_code)]
use tfblink_core::{
    api::Session,
    json::{self, Json, Value},
    lists::Maker,
    version::Version,
};

/// `name flags type`: flags r required, o optional, c computed, d deprecated. `{ }` holds a block: `name{min max mode ...}`.
fn body(l: &[&str]) -> String {
    let (mut attrs, mut blocks) = (vec![], vec![]);
    for x in l {
        if let Some((name, rest)) = x.split_once('{').filter(|x| !x.0.contains(' ')) {
            let rest = rest.strip_suffix('}').unwrap();
            let p: Vec<&str> = rest.splitn(4, ' ').collect();
            let inner: Vec<&str> = p[3].split(" ; ").collect();
            blocks.push(format!("\"{name}\":{{\"min_items\":{},\"max_items\":{},\"nesting_mode\":\"{}\",\"block\":{}}}", p[0], p[1], p[2], body(&inner)));
        } else {
            let p: Vec<&str> = x.splitn(3, ' ').collect();
            let has = |c: char| p[1].contains(c);
            let ty = if p[2].starts_with('<') {
                p[2].replacen('<', "\"nested_type\":{\"nesting_mode\":\"", 1)
            } else {
                format!("\"type\":{}", p[2])
            };
            attrs.push(format!(
                "\"{}\":{{\"required\":{},\"optional\":{},\"computed\":{},\"deprecated\":{},{ty}}}",
                p[0],
                has('r'),
                has('o'),
                has('c'),
                has('d')
            ));
        }
    }
    format!("{{\"attributes\":{{{}}},\"block_types\":{{{}}}}}", attrs.join(","), blocks.join(","))
}
pub const NET: &[&str] = &[
    "name r \"string\"",
    "size o \"number\"",
    "open o \"bool\"",
    "tags o [\"map\",\"string\"]",
    "zones o [\"list\",\"string\"]",
    "id c \"string\"",
    "parts c [\"list\",[\"object\",{\"ip\":\"string\",\"port\":\"number\"}]]",
    "unique c [\"set\",\"string\"]",
];
/// Version 1: `old_name` is there. 2: it is deprecated and `new_name` came. 3: it is gone, `must` is required, `gate` became an argument.
pub fn lists() -> Vec<u8> {
    let mut m = Maker::default();
    for (v, extra) in [
        (1, vec!["old_name o \"string\"", "gate{0 1 list open o \"bool\"}"]),
        (2, vec!["old_name od \"string\"", "new_name o \"string\"", "gate{0 1 list open o \"bool\"}"]),
        (3, vec!["new_name o \"string\"", "must r \"string\"", "gate o [\"list\",\"string\"]"]),
    ] {
        m.version(Version(v, 0, 0), true);
        let mut add = |thing, name: &str, l: &[&str]| {
            let j = json::read(format!("{{\"block\":{}}}", body(l)).as_bytes()).unwrap();
            m.add(thing, name, &j).unwrap();
        };
        use tfblink_core::lists::Thing::*;
        let rule = "rule{1 2 list port r \"number\" ; label o \"string\" ; deep{0 0 set x o \"string\"}}";
        add(Resource, "aws_net", NET);
        add(
            Resource,
            "aws_gate",
            &[
                &[
                    "name o \"string\"",
                    "id c \"string\"",
                    "listed o [\"set\",[\"object\",{\"ip\":\"string\",\"port\":\"number\"}]]",
                    "nested o <list\",\"attributes\":{\"key\":{\"type\":\"string\",\"required\":true},\"note\":{\"type\":\"string\",\"optional\":true}}}",
                    rule,
                    "single{0 0 single x o \"string\"}",
                ][..],
                &extra,
            ]
            .concat(),
        );
        add(
            Data,
            "aws_area",
            if v < 2 {
                &["name c \"string\"", "id c \"string\""][..]
            } else {
                &["name cd \"string\"", "region c \"string\"", "id c \"string\""][..]
            },
        );
        if v < 3 {
            add(Resource, "aws_ancient", &["name o \"string\""]);
        } else {
            add(Resource, "aws_modern", &["name o \"string\""]);
        }
    }
    m.finish("hashicorp/aws", "invented", "2026-12-28")
}
pub const FACTS: &str = r#"{"form":1,"replacements":[
 {"id":"a","in":"resource","type":"aws_gate","path":"old_name","do":"rename","to":"new_name","to_since":"2.0.0","safe":true,"text":"Write `new_name`.","text_ar":"اكتب `new_name`.","source":"https://example.org/a"},
 {"id":"b","in":"data","type":"aws_area","path":"name","where":"read","do":"rename","to":"region","to_since":"2.0.0","safe":true,"text":"Write `region`.","text_ar":"","source":""},
 {"id":"c","in":"resource","type":"aws_ancient","path":"","do":"move","to":"aws_modern","safe":false,"text":"Use `aws_modern`.","source":""}],
 "hints":[
 {"id":"h1","in":"resource","type":"aws_net","path":"size","when":"missing","since":"2.0.0","text":"The default is now 2.","text_ar":"القيمة الافتراضية الآن 2.","source":"https://example.org/h"},
 {"id":"h2","in":"resource","type":"aws_net","path":"open","when":"equals","equals":true,"since":"3.0.0","text":"Open means more now.","source":""},
 {"id":"h3","in":"data","type":"aws_area","path":"id","when":"read","since":"3.0.0","text":"The id looks different.","source":""},
 {"id":"h4","in":"all","type":"","path":"","when":"always","since":"3.0.0","text":"Read the guide.","source":""}]}"#;

pub fn session(files: &[(&str, &str)]) -> Session {
    let mut s = Session::default();
    s.set_lists(&lists()).unwrap();
    s.add_facts(FACTS.as_bytes()).unwrap();
    assert!(s.facts().refused.is_empty(), "{:?}", s.facts().refused);
    for (p, t) in files {
        s.add_file(p, t.as_bytes().to_vec());
    }
    s
}
pub fn ask(s: &mut Session, q: &str) -> Json {
    let a = s.ask(q);
    json::read(a.as_bytes()).unwrap_or_else(|at| panic!("no JSON at {at}: {a}"))
}
/// The places of an answer as short texts: `file:line:column code | sentence`.
pub fn places(j: &Json, level: &str) -> Vec<String> {
    j.get("places").map_or(vec![], |l| {
        l.items()
            .iter()
            .filter(|p| p.text_at("level") == level)
            .map(|p| {
                let more: String = p.get("more").unwrap().items().iter().map(|m| format!(" {}", m.text().unwrap())).collect();
                format!("{}:{}:{} {} | {}{more}", p.text_at("file"), p.number_at("line"), p.number_at("column"), p.text_at("code"), p.text_at("text"))
            })
            .collect()
    })
}
/// Checks one file against version 1 and gives back what breaks.
pub fn breaks(text: &str) -> Vec<String> {
    places(&ask(&mut session(&[("main.tf", text)]), r#"{"do":"check","version":"1.0.0"}"#), "breaks")
}
pub fn count(j: &Json, key: &str) -> usize {
    match j.get("counts").and_then(|c| c.get(key)).map(|c| &c.value) {
        Some(Value::Number(n)) => *n as usize,
        _ => panic!("no count {key}"),
    }
}
