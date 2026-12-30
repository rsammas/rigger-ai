mod common;

use common::{crew, make};
use serde_json::{Value, json};
use shared::llm::guard_changes;
use shared::rules::watts;
use shared::types::*;

fn warnings(over: Value) -> String {
    make(over).warnings.join(" ")
}

fn targets(over: Value) -> (f64, f64, f64) {
    let t = make(over).targets;
    (t.spread, t.inboard, t.length)
}

#[test]
fn erg_input_parses_times_and_rejects_junk() {
    assert_eq!(parse_erg("6:45.5"), Some(405.5));
    assert_eq!(parse_erg("645"), None);
    assert_eq!(parse_erg("6:75"), None);
    assert_eq!(parse_erg("2:00"), None);
    assert_eq!(parse_erg_list("6:20, 6:30"), Some(vec![380.0, 390.0]));
    assert_eq!(parse_erg_list("6:20, x"), None);
}

#[test]
fn uses_the_concept2_pace_to_watts_formula() {
    assert!((watts(480.0) - 202.5).abs() < 0.05); // 2:00 per 500 m
}

#[test]
fn club_mens_eight_matches_the_fisa_club_table() {
    assert_eq!(targets(json!({})), (84.0, 114.0, 374.0));
}

#[test]
fn sculls_use_span_160_and_inboard_half_span_plus_8() {
    assert_eq!(targets(json!({ "boat": "1x" })), (160.0, 88.0, 285.0));
}

#[test]
fn sweep_spread_follows_the_boat() {
    assert_eq!(make(json!({ "boat": "2-" })).targets.spread, 86.0);
    assert_eq!(make(json!({ "boat": "4-" })).targets.spread, 85.0);
}

#[test]
fn heavy_load_shortens_and_light_load_lengthens() {
    let base = make(json!({})).targets.length;
    assert_eq!(make(json!({ "load": "heavy" })).targets.length, base - 1.0);
    assert_eq!(make(json!({ "load": "light" })).targets.length, base + 1.0);
}

#[test]
fn a_short_stroke_pulls_spread_and_inboard_in() {
    assert_eq!(targets(json!({ "stroke": "short" })), (83.0, 113.0, 371.0));
    assert_eq!(targets(json!({ "boat": "1x", "stroke": "short" })), (158.0, 87.0, 282.0));
}

#[test]
fn headwind_adds_inboard_without_changing_spread() {
    let t = make(json!({ "conditions": "headwind" })).targets;
    assert_eq!((t.spread, t.inboard), (84.0, 115.0));
}

#[test]
fn a_strong_erg_lengthens_but_load_feel_outranks_it() {
    let base = make(json!({})).targets.length;
    assert_eq!(make(json!({ "erg2k": "5:55" })).targets.length, base + 2.0);
    let rec = make(json!({ "erg2k": "5:55", "load": "heavy" }));
    assert_eq!(rec.targets.length, base - 1.0);
    assert!(rec.warnings.join(" ").contains("erg adjustment was skipped"));
}

#[test]
fn warns_about_hull_weight_range_and_uneven_seats() {
    assert!(warnings(json!({ "avgWeightKg": 95, "hullMaxKg": 85 })).contains("sit low"));
    assert!(warnings(json!({ "erg2k": "5:50, 7:00" })).contains("per seat"));
}

#[test]
fn reports_changes_in_order_with_deltas_and_the_load_change() {
    let rec = make(json!({ "current": { "spread": 85, "inboard": 114, "length": 376 } }));
    let changes: Vec<(Setting, f64)> = rec.changes.iter().map(|c| (c.setting, c.delta)).collect();
    assert_eq!(changes, [(Setting::Spread, -1.0), (Setting::Inboard, 0.0), (Setting::Length, -2.0)]);
    assert!((rec.load_change_pct.unwrap() - 0.4).abs() < 0.05); // (260/84) / (262/85) - 1
}

#[test]
fn never_makes_the_boat_heavier_when_it_already_feels_heavy_or_the_reverse() {
    let sweep = [(83, 113, 372), (85, 115, 376), (86, 116, 370), (84, 114, 374)];
    let scull = [(158, 87, 284), (160, 88, 288), (162, 89, 280)];
    for &boat in Boat::ALL {
        for &(spread, inboard, length) in if boat.is_scull() { &scull[..] } else { &sweep[..] } {
            for erg2k in ["5:30", "6:30", "9:00"] {
                for stroke in ["short", "ok", "long"] {
                    let over = |load: &str| {
                        json!({ "boat": boat.word(), "erg2k": erg2k, "stroke": stroke, "load": load,
                            "current": { "spread": spread, "inboard": inboard, "length": length } })
                    };
                    assert!(make(over("heavy")).load_change_pct.unwrap() < 0.0);
                    assert!(make(over("light")).load_change_pct.unwrap() > 0.0);
                }
            }
        }
    }
}

#[test]
fn moves_spread_away_from_the_current_rig_when_the_stroke_is_short_or_long() {
    assert_eq!(make(json!({ "stroke": "short", "current": { "spread": 82 } })).targets.spread, 81.0);
    assert_eq!(make(json!({ "stroke": "long", "current": { "spread": 86 } })).targets.spread, 87.0);
}

#[test]
fn asks_for_the_current_rig_and_flags_implausible_measurements() {
    assert!(warnings(json!({ "load": "heavy" })).contains("Add the current"));
    assert!(warnings(json!({ "current": { "inboard": 90 } })).contains("Re-measure"));
}

#[test]
fn every_combination_stays_in_a_sane_range() {
    let mut count = 0;
    for &boat in Boat::ALL {
        for &blade in Blade::ALL {
            for sex in ["men", "women"] {
                for age in ["junior", "open", "masters"] {
                    for weight in ["heavy", "light"] {
                        for load in ["heavy", "ok", "light"] {
                            for stroke in ["short", "ok", "long"] {
                                for erg2k in ["5:30", "7:00", "9:00"] {
                                    let t = make(
                                        json!({ "boat": boat.word(), "blade": blade.word(), "sex": sex, "age": age,
                                        "weightClass": weight, "load": load, "stroke": stroke, "erg2k": erg2k,
                                        "fade": true, "technique": "novice", "conditions": "headwind" }),
                                    )
                                    .targets;
                                    let (s, i, l) = if boat.is_scull() {
                                        (157.0..=163.0, 86.0..=91.0, 268.0..=292.0)
                                    } else {
                                        (83.0..=88.0, 112.0..=120.0, 356.0..=379.0)
                                    };
                                    assert!(
                                        s.contains(&t.spread) && i.contains(&t.inboard) && l.contains(&t.length),
                                        "{t:?}"
                                    );
                                    count += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 7 * 3 * 2 * 3 * 2 * 3 * 3 * 3);
}

#[test]
fn chat_updates_accept_values_the_coach_said() {
    let raw = json!({ "load": "heavy", "current": { "inboard": 115 } });
    let got = guard_changes(&raw, "inboard is 115 and it felt heavy", &crew(json!({})));
    assert_eq!(json!(got), raw);
}

#[test]
fn chat_updates_drop_invented_bad_unchanged_and_unknown_values() {
    let raw = json!({ "load": "ok", "blade": "carbon", "avgWeightKg": 90, "erg2k": "6:10", "boat": "1x",
        "current": { "length": 372, "spread": 999 } });
    assert!(guard_changes(&raw, "how is it going", &crew(json!({}))).is_empty());
}

#[test]
fn chat_updates_survive_non_json_output() {
    assert!(guard_changes(&json!("sorry, I cannot"), "x", &crew(json!({}))).is_empty());
}

#[test]
fn shortens_for_fading_only_for_skilled_masters() {
    let masters = json!({ "age": "masters", "technique": "solid" });
    let fading = json!({ "age": "masters", "technique": "solid", "fade": true });
    assert_eq!(make(fading).targets.length, make(masters).targets.length - 1.0);
    for over in [json!({}), json!({ "age": "junior" }), json!({ "age": "masters", "technique": "developing" })] {
        let mut fading = over.clone();
        fading["fade"] = json!(true);
        let rec = make(fading);
        assert_eq!(rec.targets.length, make(over).targets.length);
        assert!(rec.warnings.join(" ").contains("applies to experienced masters"));
    }
}

#[test]
fn starts_heavyweight_open_men_at_19_others_at_17_or_16() {
    assert_eq!(make(json!({})).targets.height, 19.0);
    assert_eq!(make(json!({ "sex": "women" })).targets.height, 17.0);
    assert_eq!(make(json!({ "age": "masters" })).targets.height, 17.0);
    assert_eq!(make(json!({ "weightClass": "light" })).targets.height, 16.0);
}

#[test]
fn starts_low_in_a_sweep_boat_built_for_a_heavier_crew() {
    assert_eq!(make(json!({ "avgWeightKg": 70, "hullMinKg": 80 })).targets.height, 16.0);
    assert_eq!(make(json!({ "boat": "1x", "avgWeightKg": 70, "hullMinKg": 80 })).targets.height, 18.0);
}

#[test]
fn gives_a_novice_crew_with_light_load_more_outboard_and_no_extra_spread() {
    assert_eq!(targets(json!({ "technique": "novice", "load": "light" })), (84.0, 114.0, 375.0));
    assert_eq!(make(json!({ "technique": "novice" })).targets.spread, 85.0);
}

#[test]
fn says_how_scull_height_is_measured_and_flags_the_comp_blade() {
    assert!(warnings(json!({ "boat": "1x" })).contains("1 cm difference"));
    assert!(warnings(json!({ "blade": "comp" })).contains("less proven"));
}
