mod common;

use common::make;
use serde_json::json;
use shared::sources::SourceId;
use shared::types::{Basis, Boat};

#[test]
fn every_published_adjustment_names_a_source_and_no_app_assumption_borrows_one() {
    for &boat in Boat::ALL {
        for stroke in ["short", "long"] {
            for load in ["heavy", "ok", "light"] {
                let (spread, inboard, length) = if boat.is_scull() { (160, 88, 286) } else { (85, 115, 374) };
                let rec = make(json!({ "boat": boat.word(), "stroke": stroke, "load": load, "sex": "women",
                    "age": "junior", "weightClass": "light", "technique": "novice", "fade": true,
                    "conditions": "headwind", "erg2k": "5:55",
                    "current": { "spread": spread, "inboard": inboard, "length": length } }));
                for a in rec.adjustments {
                    let sources = a.sources.unwrap_or_default();
                    if a.basis == Basis::AppAssumption {
                        assert!(sources.is_empty(), "{}", a.reason);
                    } else {
                        assert!(!sources.is_empty(), "{}", a.reason);
                    }
                }
            }
        }
    }
}

#[test]
fn the_readme_lists_every_source_the_app_shows() {
    let readme = include_str!("../../../README.md");
    for id in SourceId::ALL {
        assert!(readme.contains(id.source().url), "{}", id.source().url);
    }
}
