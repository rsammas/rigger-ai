//! Deterministic rigging rules. The LLM never produces numbers; it only explains these.
//! All lengths are in centimetres. Sources are listed in sources.rs and the README.
use crate::sources::SourceId::{self, NolteSweep, RowingNz, Sykes, Waikato};
use crate::types::*;

// Overall oar length "zero numbers" (Volker Nolte, Rowing News).
// Columns are international, national, club, masters; each is (women, men).
fn sweep_length(blade: Blade) -> [(f64, f64); 4] {
    match blade {
        Blade::Comp => [(373.0, 375.0), (372.0, 374.0), (370.0, 372.0), (368.0, 370.0)],
        Blade::Smoothie => [(375.0, 377.0), (374.0, 376.0), (372.0, 374.0), (370.0, 372.0)],
        Blade::Fat => [(368.0, 370.0), (366.0, 368.0), (364.0, 366.0), (362.0, 364.0)],
    }
}

fn scull_length(blade: Blade) -> [f64; 4] {
    match blade {
        Blade::Comp => [286.0, 285.0, 281.0, 279.0],
        Blade::Smoothie => [288.0, 287.0, 285.0, 283.0],
        Blade::Fat => [280.0, 278.0, 276.0, 274.0],
    }
}

fn sweep_spread(boat: Boat) -> f64 {
    match boat {
        Boat::Pair | Boat::CoxedFour => 86.0,
        Boat::Four => 85.0,
        _ => 84.0,
    }
}

// App assumption: reference 2k times (seconds) for heavyweight open crews.
fn reference_2k(level: Level, sex: Sex) -> f64 {
    let (women, men) = match level {
        Level::International => (405.0, 350.0),
        Level::National => (425.0, 365.0),
        Level::Club => (450.0, 390.0),
    };
    if sex == Sex::Men { men } else { women }
}

pub fn watts(seconds_2k: f64) -> f64 {
    2.8 / (seconds_2k / 2000.0).powf(3.0)
}

/// Halves round up, also below zero.
fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

fn round1(n: f64) -> f64 {
    round(n * 10.0) / 10.0
}

fn reference_seconds(p: &Profile) -> f64 {
    let base = reference_2k(p.level, p.sex);
    let age = match p.age {
        Age::Junior => 15.0,
        Age::Masters => 30.0,
        Age::Open => 0.0,
    };
    let weight = match (p.weight_class, p.sex) {
        (WeightClass::Light, Sex::Men) => 12.0,
        (WeightClass::Light, Sex::Women) => 15.0,
        (WeightClass::Heavy, _) => 0.0,
    };
    base + age + weight
}

#[derive(Default)]
struct Notes {
    adjustments: Vec<Adjustment>,
    warnings: Vec<String>,
}

impl Notes {
    fn note(&mut self, reason: impl Into<String>, effect: impl Into<String>, basis: Basis, sources: &[SourceId]) {
        self.adjustments.push(Adjustment {
            reason: reason.into(),
            effect: effect.into(),
            basis,
            sources: Some(sources.to_vec()),
        });
    }

    fn warn(&mut self, warning: impl Into<String>) {
        self.warnings.push(warning.into());
    }
}

/// Signed with a "+" for gains, as the adjustment list shows it.
fn signed(n: f64) -> String {
    if n > 0.0 { format!("+{n}") } else { n.to_string() }
}

/// The profile must have passed `parse_profile`; the erg times are read from it.
pub fn recommend(p: &Profile) -> Recommendation {
    use Basis::{AppAssumption, Published, PublishedDirection};

    let scull = p.boat.is_scull();
    let men = p.sex == Sex::Men;
    let column = match (p.age, p.level) {
        (Age::Masters, _) => 3,
        (_, Level::International) => 0,
        (_, Level::National) => 1,
        (_, Level::Club) => 2,
    };
    let mut notes = Notes::default();

    let typical = |setting: Setting| -> (f64, f64) {
        match setting {
            Setting::Spread => {
                if scull {
                    (154.0, 166.0)
                } else {
                    (81.0, 90.0)
                }
            }
            Setting::Inboard => {
                if scull {
                    (83.0, 92.0)
                } else {
                    (110.0, 120.0)
                }
            }
            Setting::Length => {
                if scull {
                    (270.0, 294.0)
                } else {
                    (360.0, 380.0)
                }
            }
            Setting::Height => (14.0, 22.0),
            Setting::Pitch => (2.0, 7.0),
        }
    };

    // 1. Baseline for boat, blade, sex and level.
    let mut spread = if scull { 160.0 } else { sweep_spread(p.boat) };
    let mut length = if scull {
        scull_length(p.blade)[column]
    } else {
        let (women, men_length) = sweep_length(p.blade)[column];
        if men { men_length } else { women }
    };

    if scull {
        if !men {
            length -= 1.0;
            notes.note("Women's sculling crew", "scull length -1", Published, &[RowingNz, Sykes]);
        }
        let boat_offset = match p.boat {
            Boat::Quad => 2.0,
            Boat::Double => 1.0,
            _ => 0.0,
        };
        if boat_offset > 0.0 {
            length += boat_offset;
            notes.note(
                format!("Faster hull ({})", p.boat.word()),
                format!("scull length +{boat_offset}"),
                Published,
                &[RowingNz],
            );
        }
    }
    if p.age == Age::Junior {
        length -= 2.0;
        notes.note("Junior crew", "length -2", PublishedDirection, &[Sykes]);
    }
    if p.weight_class == WeightClass::Light {
        let cut = if scull { 1.0 } else { 2.0 };
        length -= cut;
        let sources: &[SourceId] = if scull { &[Sykes] } else { &[Sykes, NolteSweep] };
        notes.note("Lightweight crew", format!("length -{cut}"), Published, sources);
    }

    // Span and spread move inboard with them: sweep = spread + 30, scull = span / 2 + 8.
    let mut inboard_shift = 0.0;
    let mut spread_shift = 0.0;
    let mut length_shift = 0.0;

    // 2. What the coach sees on the water.
    // A stroke-length change moves inboard by 1 cm: that is 1 cm of spread, or 2 cm of sculling span.
    let stroke_step = if scull { 2.0 } else { 1.0 };
    let spread_name = if scull { "span" } else { "spread" };
    let inboard_per_spread = if scull { 0.5 } else { 1.0 };
    // Nolte: a novice crew that has trouble loading the blades needs more outboard (added below), not more spread.
    if p.technique == Technique::Novice && p.load != Load::Light {
        spread_shift += 1.0;
        notes.note(
            "Novice technique",
            format!("{spread_name} +1, inboard +{inboard_per_spread}"),
            PublishedDirection,
            &[RowingNz, Waikato],
        );
    }
    // Nolte's sweep primer gives the size of the stroke-length steps; scaling them to sculls is ours.
    let stroke_basis = if scull { PublishedDirection } else { Published };
    if p.stroke == Stroke::Short {
        spread_shift -= stroke_step;
        length_shift -= 3.0;
        notes.note(
            "Crew cannot reach full stroke length",
            format!("{spread_name} -{stroke_step}, inboard -1, length -3"),
            stroke_basis,
            &[NolteSweep],
        );
    } else if p.stroke == Stroke::Long {
        spread_shift += stroke_step;
        notes.note(
            "Long stroke is holding the rate down",
            format!("{spread_name} +{stroke_step}, inboard +1"),
            stroke_basis,
            &[NolteSweep],
        );
    }
    if p.load == Load::Heavy {
        length_shift -= 1.0;
        notes.note("Load feels heavy", "length -1 (shorter outboard)", PublishedDirection, &[NolteSweep]);
    } else if p.load == Load::Light {
        length_shift += 1.0;
        notes.note("Load feels light", "length +1 (longer outboard)", PublishedDirection, &[NolteSweep]);
    }
    if p.fade && p.load != Load::Heavy {
        // Nolte gives this for skilled masters crews only.
        if p.age == Age::Masters && matches!(p.technique, Technique::Solid | Technique::Advanced) {
            length_shift -= 1.0;
            notes.note(
                "Experienced masters crew fades before the line",
                "length -1 (shorter outboard)",
                PublishedDirection,
                &[NolteSweep],
            );
        } else {
            notes.warn("Oar length was left alone despite the late fade. Volker Nolte's advice to shorten applies to experienced masters crews.");
        }
    }

    // 3. Strength from erg scores. On-water load feel outranks the erg.
    let seats = parse_erg_list(&p.erg2k).expect("a validated profile has readable 2k times");
    let crew_watts = seats.iter().fold(0.0, |sum, s| sum + watts(*s)) / seats.len() as f64;
    let reference_watts = watts(reference_seconds(p));
    let strength_step = round((crew_watts / reference_watts - 1.0) / 0.06).clamp(-2.0, 2.0);
    if strength_step != 0.0 {
        let direction = if strength_step > 0.0 { "above" } else { "below" };
        if p.load == Load::Ok {
            length_shift += strength_step;
            notes.note(
                format!("Erg power is {direction} the reference for this group"),
                format!("length {}", signed(strength_step)),
                AppAssumption,
                &[],
            );
        } else {
            notes.warn(format!(
                "Erg power is {direction} the reference, but you reported {} load on the water, so the erg adjustment was skipped.",
                p.load.word()
            ));
        }
    }
    if seats.len() > 1 {
        let all: Vec<f64> = seats.iter().map(|s| watts(*s)).collect();
        let most = all.iter().copied().fold(f64::MIN, f64::max);
        let least = all.iter().copied().fold(f64::MAX, f64::min);
        if (most - least) / crew_watts > 0.2 {
            notes.warn("Power differs by more than 20% across seats. Consider setting inboard or oar length per seat.");
        }
    }

    // 4. Conditions.
    if p.conditions == Conditions::Headwind {
        inboard_shift += 1.0;
        notes.note(
            "Headwind expected",
            "inboard +1 with clamps (practise with them first)",
            PublishedDirection,
            &[NolteSweep],
        );
    } else if p.conditions == Conditions::Tailwind {
        notes.warn("Tailwind: keep the oars as they are. Have the crew take a longer catch, or shift their feet one notch sternward. Try either in training before race day.");
    }

    spread += spread_shift;

    // What the coach reports is about the rig on the boat now, so the target must move away from it,
    // not only away from the textbook baseline. Implausible current numbers are ignored here.
    let c = &p.current;
    let within = |setting: Setting| {
        let (lo, hi) = typical(setting);
        c.get(setting).filter(|v| *v >= lo && *v <= hi)
    };
    if p.stroke != Stroke::Ok
        && let Some(current) = within(Setting::Spread)
    {
        let short = p.stroke == Stroke::Short;
        let needed = if short { current - stroke_step } else { current + stroke_step };
        let anchored = if short { spread.min(needed) } else { spread.max(needed) };
        let limited = anchored.clamp(spread - 2.0 * stroke_step, spread + 2.0 * stroke_step);
        if limited != spread {
            spread = limited;
            notes.note(
                format!("Measured from your current {spread_name} of {current}"),
                format!("{spread_name} {spread}"),
                AppAssumption,
                &[],
            );
        }
    }

    let inboard_for = |spr: f64| round1((if scull { spr / 2.0 + 8.0 } else { spr + 30.0 }) + inboard_shift);
    let mut inboard = inboard_for(spread);
    length += f64::clamp(length_shift, -4.0, 3.0);

    let load_ratio = |len: f64, inb: f64, spr: f64| (len - inb) / (if scull { spr / 2.0 } else { spr });
    let current_rig = (within(Setting::Spread), within(Setting::Inboard), within(Setting::Length));
    if p.load != Load::Ok {
        match current_rig {
            (Some(current_spread), Some(current_inboard), Some(current_length)) => {
                let current_ratio = load_ratio(current_length, current_inboard, current_spread);
                // Oar length that gives 1 cm less (or more) outboard than a rig loading the same as today's.
                let length_needed = |spread: f64, inboard: f64| {
                    let same = inboard + current_ratio * (if scull { spread / 2.0 } else { spread });
                    if p.load == Load::Heavy { (same - 1.0).floor() } else { (same + 1.0).ceil() }
                };
                // If no sensible oar length can do that at this spread, stay nearer the spread on the boat.
                let (shortest, longest) = typical(Setting::Length);
                let out_of_range = |spread, inboard| {
                    let needed = length_needed(spread, inboard);
                    needed < shortest || needed > longest
                };
                let proposed = spread;
                while out_of_range(spread, inboard) && (spread - current_spread).abs() > 0.0 {
                    let gap = current_spread - spread;
                    spread += gap.signum() * gap.abs().min(1.0);
                    inboard = inboard_for(spread);
                }
                if spread != proposed {
                    notes.note(
                        format!("Kept near your current {spread_name} so the oar length stays sensible"),
                        format!("{spread_name} {spread}"),
                        AppAssumption,
                        &[],
                    );
                }
                let needed = length_needed(spread, inboard);
                let anchored = if p.load == Load::Heavy { length.min(needed) } else { length.max(needed) };
                let limited = anchored.clamp(shortest, longest);
                if limited != length {
                    length = limited;
                    notes.note(
                        format!("Measured from your current rig, which felt {}", p.load.word()),
                        format!("oar length {length}"),
                        AppAssumption,
                        &[],
                    );
                }
                if limited != anchored {
                    let feel = if p.load == Load::Heavy { "lighter" } else { "heavier" };
                    notes.warn(format!("Your current rig is far from the usual numbers, so this target may not feel {feel}. Re-measure it first."));
                }
            }
            _ => notes.warn(format!(
                "You reported {} load. Add the current spread/span, inboard and oar length so the target can be checked against what is on the boat.",
                p.load.word()
            )),
        }
    }

    // 5. Height above the lowest point of the seat.
    let light = p.weight_class == WeightClass::Light;
    let under_hull = matches!((p.avg_weight_kg, p.hull_min_kg), (Some(avg), Some(min)) if avg < min);
    let height = if scull {
        if light { 17.0 } else { 18.0 }
    } else {
        let mut height = if light {
            16.0
        } else if men && p.age == Age::Open {
            19.0
        } else {
            17.0
        };
        if under_hull && height > 16.0 {
            height = 16.0;
            notes.note("Boat is built for a heavier crew", "starting height 16", Published, &[NolteSweep]);
        }
        height
    };
    if scull {
        notes.warn("Scull height is for the starboard oarlock. Keep a 1 cm difference between the two sides.");
    }
    if !scull && p.blade == Blade::Comp {
        notes.warn("Comp blade: Volker Nolte treats its sweep lengths as less proven than those for other blades, so test them on the water.");
    }

    // 6. Shell and rigger notes. Manufacturer specs are never guessed.
    let hull: Vec<&str> =
        [&p.shell_make, &p.shell_model].into_iter().map(String::as_str).filter(|s| !s.is_empty()).collect();
    let hull = if hull.is_empty() { "this shell".to_string() } else { hull.join(" ") };
    if let (Some(avg), Some(max)) = (p.avg_weight_kg, p.hull_max_kg)
        && avg > max
    {
        notes.warn(format!("Crew averages {avg} kg, above the {max} kg you entered for {hull}. It will sit low: check height on the water and expect to raise the oarlocks."));
    }
    if let (Some(avg), Some(min)) = (p.avg_weight_kg, p.hull_min_kg)
        && avg < min
    {
        let lower = if scull { " and expect to lower the oarlocks" } else { "" };
        notes.warn(format!("Crew averages {avg} kg, below the {min} kg you entered for {hull}. It will sit high: check height on the water{lower}."));
    }
    if p.hull_max_kg.is_none() && p.hull_min_kg.is_none() {
        notes.warn(format!("Add the weight range for {hull} (maker's plate or spec sheet) to check hull fit."));
    }
    if matches!(p.rigger_type, Rigger::WingBow | Rigger::WingStern) {
        notes.warn(
            "Wing rigger: after moving the pin to change spread/span, re-check pitch and height, since both can shift.",
        );
    } else if p.rigger_type == Rigger::SideMounted {
        notes.warn("Side-mounted rigger: stay lengths control spread and pitch together. Re-check pitch after any change and match all seats.");
    }

    // 7. Compare with what is on the boat now.
    let targets = Targets { spread, inboard, length, height, pitch: "4°".into() };
    let changes =
        [(Setting::Height, height), (Setting::Spread, spread), (Setting::Inboard, inboard), (Setting::Length, length)]
            .into_iter()
            .filter_map(|(setting, target)| {
                let current = c.get(setting)?;
                Some(Change { setting, current, target, delta: round1(target - current) })
            })
            .collect();
    let kind = if scull { "sculling" } else { "sweep" };
    for setting in Setting::ALL {
        let (lo, hi) = typical(setting);
        if let Some(value) = c.get(setting).filter(|v| *v < lo || *v > hi) {
            notes.warn(format!(
                "Current {} of {value} is outside the usual {lo} to {hi} for {kind}. Re-measure before changing anything.",
                setting.word()
            ));
        }
    }

    let outboard = round1(length - inboard);
    let load_change_pct = match (c.spread, c.inboard, c.length) {
        (Some(s), Some(i), Some(l)) => {
            Some(round1((load_ratio(length, inboard, spread) / load_ratio(l, i, s) - 1.0) * 100.0))
        }
        _ => None,
    };

    Recommendation {
        targets,
        outboard,
        gearing: round(outboard / inboard * 100.0) / 100.0,
        changes,
        load_change_pct,
        crew_watts: round(crew_watts),
        reference_watts: round(reference_watts),
        adjustments: notes.adjustments,
        warnings: notes.warnings,
    }
}
