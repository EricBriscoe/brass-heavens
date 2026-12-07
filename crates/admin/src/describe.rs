//! One line, in words, for a logged record. Player-supplied text is shown as text, never as markup.

use crate::funnel::PACING;
use crate::js;
use brass_game::format::js_to_fixed;
use serde_json::{Map, Value};

// Display names (src/engine/content/{halls,spheres}.ts).
const HALLS: [&str; 4] = [
    "Hall of Brass",
    "Hall of Glass",
    "Hall of Jet",
    "Hall of Gold",
];
const SPHERES: [&str; 10] = [
    "Copper",
    "Tin",
    "Iron",
    "Lead",
    "Quicksilver",
    "Silver",
    "Electrum",
    "Crystal",
    "Lodestone",
    "Meteoric Iron",
];

/// `LIST[Number(v)]?.name`.
fn at<'a>(list: &[&'a str], v: Option<&Value>) -> Option<&'a str> {
    let n = js::number(v);
    (n >= 0.0 && n.fract() == 0.0 && n < list.len() as f64).then(|| list[n as usize])
}

fn hall_name(h: Option<&Value>) -> Option<&'static str> {
    at(&HALLS, h)
}

fn sphere(h: Option<&Value>, i: Option<&Value>) -> String {
    let hall = hall_name(h).map_or_else(|| format!("Hall {}", js::str(h)), str::to_string);
    let sp = at(&SPHERES, i).map_or_else(|| format!("sphere {}", js::str(i)), str::to_string);
    format!("{hall} {sp}")
}

fn item(x: Option<&Value>) -> String {
    let empty = Map::new();
    let it = x.and_then(Value::as_object).unwrap_or(&empty);
    match it.get("kind").and_then(Value::as_str) {
        Some("sphere") => format!("{} sphere", sphere(it.get("hall"), it.get("sphere"))),
        Some("mass") => format!("{} mass", sphere(it.get("hall"), it.get("sphere"))),
        _ => {
            let part = |v: Option<&Value>| match v {
                None | Some(Value::Null) => String::new(),
                other => js::str(other),
            };
            format!("{} {}", part(it.get("kind")), part(it.get("id")))
                .trim()
                .to_string()
        }
    }
}

fn act(d: &Map<String, Value>) -> String {
    let g = |k: &str| d.get(k);
    let auto = if g("src").and_then(Value::as_str) == Some("auto") {
        " (automation)"
    } else {
        ""
    };
    match g("c").and_then(Value::as_str) {
        Some("crank") => {
            let n = match g("n") {
                None | Some(Value::Null) => "1".into(),
                v => js::str(v),
            };
            let moved = g("moved").map_or(String::new(), |m| {
                format!(", moved {} beats", js::str(Some(m)))
            });
            let ms = if js::truthy(g("ms")) {
                format!(" over {} s", js_to_fixed(js::number(g("ms")) / 1000.0, 1))
            } else {
                String::new()
            };
            format!("Cranked ×{n}{moved}{ms}")
        }
        Some("buy") => format!("Bought {}{auto}", item(g("item"))),
        Some("buyMax") => format!("Bought max {}{auto}", item(g("item"))),
        Some("buyAllMass") => format!("Bought all mass{auto}"),
        Some("setGear") => format!(
            "{}: gear slot {} → {}",
            sphere(g("h"), g("i")),
            brass_engine::decimal::js_number_to_string(js::number(g("slot")) + 1.0),
            js::str(g("p"))
        ),
        Some("setDraftPeriod") => {
            format!("{}: period → {}", sphere(g("h"), g("i")), js::str(g("p")))
        }
        Some("toggleMount") => format!("{}: mounted/unmounted", sphere(g("h"), g("i"))),
        Some("applyPeriods") => {
            let periods = match g("periods") {
                Some(Value::Array(xs)) => xs
                    .iter()
                    .map(|x| js::str(Some(x)))
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => String::new(),
            };
            format!(
                "Harmonist tuning for {}: {periods}{auto}",
                hall_name(g("h")).unwrap_or("a Hall")
            )
        }
        Some("engage") => format!("Engaged the tuning{auto}"),
        Some("queueEngage") => format!(
            "{} engage at next Grand Conjunction{auto}",
            if js::truthy(g("on")) {
                "Queued"
            } else {
                "Cancelled"
            }
        ),
        Some("resetDraft") => "Discarded the draft".into(),
        Some("dawn") => format!("Took Dawn{auto}"),
        Some("startVigil") => format!("Began the Vigil {}", js::str(g("id"))),
        Some("buyNode") => format!("Lit the star {}", js::str(g("id"))),
        Some("precess") => "Precessed".into(),
        Some("buyHall") => format!("Opened {}", hall_name(g("h")).unwrap_or("a Hall")),
        Some("buyAxiom") => format!("Took the Axiom {}", js::str(g("id"))),
        Some("auto") => format!(
            "Automation: {} = {}",
            js::str(g("key")),
            js::stringify(g("value"))
        ),
        _ => js::stringify(Some(&Value::Object(d.clone()))),
    }
}

/// Describe a record of `kind` whose data is the JSON text `data`.
pub fn describe(kind: &str, data: Option<&str>) -> String {
    let parsed = match data {
        None | Some("") => Value::Object(Map::new()),
        Some(s) => match serde_json::from_str::<Value>(s) {
            Ok(v) => v,
            Err(_) => return s.to_string(),
        },
    };
    let Value::Object(d) = parsed else {
        return data.unwrap_or("").to_string();
    };
    let g = |k: &str| d.get(k);
    let when = |k: &str, f: &dyn Fn() -> String| if js::truthy(g(k)) { f() } else { String::new() };
    match kind {
        "act" => act(&d),
        "milestone" => {
            let id = g("id");
            let label = id
                .and_then(Value::as_str)
                .and_then(|id| PACING.iter().find(|m| m.id == id))
                .map_or_else(|| js::str(id), |m| m.label.to_string());
            format!(
                "Milestone: {label}{}",
                if js::truthy(g("late")) {
                    " (before recording)"
                } else {
                    ""
                }
            )
        }
        "ev" => format!(
            "Event: {}{}{}{}{}",
            js::str(g("t")),
            when("key", &|| format!(" {}", js::str(g("key")))),
            when("id", &|| format!(" {}", js::str(g("id")))),
            when("level", &|| format!(" → level {}", js::str(g("level")))),
            match g("caught") {
                None => "",
                c if js::truthy(c) => " (caught)",
                _ => " (missed)",
            }
        ),
        "ui" => format!(
            "UI: {}{}{}{}",
            js::str(g("what")),
            when("tab", &|| format!(" {}", js::str(g("tab")))),
            when("key", &|| format!(
                " {} = {}",
                js::str(g("key")),
                js::stringify(g("value"))
            )),
            when("away", &|| format!(
                " away {} min",
                brass_engine::decimal::js_number_to_string(brass_engine::decimal::js_round(
                    js::number(g("away")) / 60.0
                ))
            )),
        ),
        "flag" => format!(
            "Flag: {}{}",
            js::str(g("what")),
            when("meanMs", &|| format!(
                " (every {} ms, variation {}%)",
                js::str(g("meanMs")),
                js_to_fixed(js::number(g("cv")) * 100.0, 1)
            )),
        ),
        "err" => format!("Error in {}: {}", js::str(g("where")), js::str(g("msg"))),
        "session" => format!("Session started (build {})", js::str(g("build"))),
        "snap" => format!("Snapshot: {}", js::str(g("reason"))),
        _ => js::slice_utf16(&js::stringify(Some(&Value::Object(d.clone()))), 200),
    }
}
