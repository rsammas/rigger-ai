/**
 * Deterministic rigging rules. The LLM never produces numbers; it only explains these.
 * All lengths are in centimetres. Sources are listed in ./sources.ts and the README.
 */
import type { SourceId } from "./sources";
import { isScull, parseErgList, type Adjustment, type Profile, type Recommendation, type Setting } from "./types";

type Column = "international" | "national" | "club" | "masters";

// Overall oar length "zero numbers" (Volker Nolte, Rowing News). [women, men]
const SWEEP_LENGTH: Record<Profile["blade"], Record<Column, [number, number]>> = {
  comp: { international: [373, 375], national: [372, 374], club: [370, 372], masters: [368, 370] },
  smoothie: { international: [375, 377], national: [374, 376], club: [372, 374], masters: [370, 372] },
  fat: { international: [368, 370], national: [366, 368], club: [364, 366], masters: [362, 364] },
};

const SCULL_LENGTH: Record<Profile["blade"], Record<Column, number>> = {
  comp: { international: 286, national: 285, club: 281, masters: 279 },
  smoothie: { international: 288, national: 287, club: 285, masters: 283 },
  fat: { international: 280, national: 278, club: 276, masters: 274 },
};

const SWEEP_SPREAD = { "2-": 86, "4+": 86, "4-": 85, "8+": 84 } as const;

// App assumption: reference 2k times (seconds) for heavyweight open crews. [women, men]
const REFERENCE_2K: Record<"international" | "national" | "club", [number, number]> = {
  international: [405, 350],
  national: [425, 365],
  club: [450, 390],
};

export const watts = (seconds2k: number) => 2.8 / Math.pow(seconds2k / 2000, 3);

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));
const round1 = (n: number) => Math.round(n * 10) / 10;

function referenceSeconds(p: Profile): number {
  const base = REFERENCE_2K[p.level][p.sex === "men" ? 1 : 0];
  const age = p.age === "junior" ? 15 : p.age === "masters" ? 30 : 0;
  const weight = p.weightClass === "light" ? (p.sex === "men" ? 12 : 15) : 0;
  return base + age + weight;
}

export function recommend(p: Profile): Recommendation {
  const scull = isScull(p.boat);
  const men = p.sex === "men";
  const column: Column = p.age === "masters" ? "masters" : p.level;
  const adjustments: Adjustment[] = [];
  const warnings: string[] = [];
  const note = (reason: string, effect: string, basis: Adjustment["basis"], ...sources: SourceId[]) =>
    adjustments.push({ reason, effect, basis, sources });

  const typical: Record<Setting, [number, number]> = scull
    ? { spread: [154, 166], inboard: [83, 92], length: [270, 294], height: [14, 22], pitch: [2, 7] }
    : { spread: [81, 90], inboard: [110, 120], length: [360, 380], height: [14, 22], pitch: [2, 7] };

  // 1. Baseline for boat, blade, sex and level.
  let spread = scull ? 160 : SWEEP_SPREAD[p.boat as keyof typeof SWEEP_SPREAD];
  let length = scull ? SCULL_LENGTH[p.blade][column] : SWEEP_LENGTH[p.blade][column][men ? 1 : 0];

  if (scull) {
    if (!men) {
      length -= 1;
      note("Women's sculling crew", "scull length -1", "published", "rowingNz", "sykes");
    }
    const boatOffset = p.boat === "4x" ? 2 : p.boat === "2x" ? 1 : 0;
    if (boatOffset) {
      length += boatOffset;
      note(`Faster hull (${p.boat})`, `scull length +${boatOffset}`, "published", "rowingNz");
    }
  }
  if (p.age === "junior") {
    length -= 2;
    note("Junior crew", "length -2", "published direction", "sykes");
  }
  if (p.weightClass === "light") {
    const cut = scull ? 1 : 2;
    length -= cut;
    note("Lightweight crew", `length -${cut}`, "published", ...(scull ? (["sykes"] as const) : (["sykes", "nolteSweep"] as const)));
  }

  // Span and spread move inboard with them: sweep = spread + 30, scull = span / 2 + 8.
  let inboardShift = 0;
  let spreadShift = 0;
  let lengthShift = 0;

  // 2. What the coach sees on the water.
  // A stroke-length change moves inboard by 1 cm: that is 1 cm of spread, or 2 cm of sculling span.
  const strokeStep = scull ? 2 : 1;
  const spreadName = scull ? "span" : "spread";
  const inboardPerSpread = scull ? 0.5 : 1;
  // Nolte: a novice crew that has trouble loading the blades needs more outboard (added below), not more spread.
  if (p.technique === "novice" && p.load !== "light") {
    spreadShift += 1;
    note("Novice technique", `${spreadName} +1, inboard +${inboardPerSpread}`, "published direction", "rowingNz", "waikato");
  }
  // Nolte's sweep primer gives the size of the stroke-length steps; scaling them to sculls is ours.
  const strokeBasis = scull ? "published direction" : "published";
  if (p.stroke === "short") {
    spreadShift -= strokeStep;
    lengthShift -= 3;
    note("Crew cannot reach full stroke length", `${spreadName} -${strokeStep}, inboard -1, length -3`, strokeBasis, "nolteSweep");
  } else if (p.stroke === "long") {
    spreadShift += strokeStep;
    note("Long stroke is holding the rate down", `${spreadName} +${strokeStep}, inboard +1`, strokeBasis, "nolteSweep");
  }
  if (p.load === "heavy") {
    lengthShift -= 1;
    note("Load feels heavy", "length -1 (shorter outboard)", "published direction", "nolteSweep");
  } else if (p.load === "light") {
    lengthShift += 1;
    note("Load feels light", "length +1 (longer outboard)", "published direction", "nolteSweep");
  }
  if (p.fade && p.load !== "heavy") {
    // Nolte gives this for skilled masters crews only.
    if (p.age === "masters" && (p.technique === "solid" || p.technique === "advanced")) {
      lengthShift -= 1;
      note("Experienced masters crew fades before the line", "length -1 (shorter outboard)", "published direction", "nolteSweep");
    } else {
      warnings.push("Oar length was left alone despite the late fade. Volker Nolte's advice to shorten applies to experienced masters crews.");
    }
  }

  // 3. Strength from erg scores. On-water load feel outranks the erg.
  const seats = parseErgList(p.erg2k)!;
  const crewWatts = seats.reduce((sum, s) => sum + watts(s), 0) / seats.length;
  const referenceWatts = watts(referenceSeconds(p));
  const strengthStep = clamp(Math.round((crewWatts / referenceWatts - 1) / 0.06), -2, 2);
  if (strengthStep !== 0) {
    const direction = strengthStep > 0 ? "above" : "below";
    if (p.load === "ok") {
      lengthShift += strengthStep;
      note(`Erg power is ${direction} the reference for this group`, `length ${strengthStep > 0 ? "+" : ""}${strengthStep}`, "app assumption");
    } else {
      warnings.push(`Erg power is ${direction} the reference, but you reported ${p.load} load on the water, so the erg adjustment was skipped.`);
    }
  }
  if (seats.length > 1) {
    const all = seats.map(watts);
    if ((Math.max(...all) - Math.min(...all)) / crewWatts > 0.2) {
      warnings.push("Power differs by more than 20% across seats. Consider setting inboard or oar length per seat.");
    }
  }

  // 4. Conditions.
  if (p.conditions === "headwind") {
    inboardShift += 1;
    note("Headwind expected", "inboard +1 with clamps (practise with them first)", "published direction", "nolteSweep");
  } else if (p.conditions === "tailwind") {
    warnings.push("Tailwind: keep the oars as they are. Have the crew take a longer catch, or shift their feet one notch sternward. Try either in training before race day.");
  }

  spread += spreadShift;

  // What the coach reports is about the rig on the boat now, so the target must move away from it,
  // not only away from the textbook baseline. Implausible current numbers are ignored here.
  const c = p.current;
  const within = (value: number | undefined, key: Setting): value is number =>
    value !== undefined && value >= typical[key][0] && value <= typical[key][1];
  if (p.stroke !== "ok" && within(c.spread, "spread")) {
    const needed = p.stroke === "short" ? c.spread - strokeStep : c.spread + strokeStep;
    const anchored = p.stroke === "short" ? Math.min(spread, needed) : Math.max(spread, needed);
    const limited = clamp(anchored, spread - 2 * strokeStep, spread + 2 * strokeStep);
    if (limited !== spread) {
      spread = limited;
      note(`Measured from your current ${spreadName} of ${c.spread}`, `${spreadName} ${spread}`, "app assumption");
    }
  }

  const inboardFor = (spr: number) => round1((scull ? spr / 2 + 8 : spr + 30) + inboardShift);
  let inboard = inboardFor(spread);
  length += clamp(lengthShift, -4, 3);

  const loadRatio = (len: number, inb: number, spr: number) => (len - inb) / (scull ? spr / 2 : spr);
  const currentRatio =
    within(c.spread, "spread") && within(c.inboard, "inboard") && within(c.length, "length")
      ? loadRatio(c.length, c.inboard, c.spread)
      : null;
  if (p.load !== "ok") {
    if (currentRatio === null) {
      warnings.push(`You reported ${p.load} load. Add the current spread/span, inboard and oar length so the target can be checked against what is on the boat.`);
    } else {
      // Oar length that gives 1 cm less (or more) outboard than a rig loading the same as today's.
      const lengthNeeded = () => {
        const same = inboard + currentRatio * (scull ? spread / 2 : spread);
        return p.load === "heavy" ? Math.floor(same - 1) : Math.ceil(same + 1);
      };
      // If no sensible oar length can do that at this spread, stay nearer the spread on the boat.
      const outOfRange = () => lengthNeeded() < typical.length[0] || lengthNeeded() > typical.length[1];
      const proposed = spread;
      while (outOfRange() && Math.abs(spread - c.spread!) > 0) {
        spread += Math.sign(c.spread! - spread) * Math.min(1, Math.abs(c.spread! - spread));
        inboard = inboardFor(spread);
      }
      if (spread !== proposed) {
        note(`Kept near your current ${spreadName} so the oar length stays sensible`, `${spreadName} ${spread}`, "app assumption");
      }
      const needed = lengthNeeded();
      const anchored = p.load === "heavy" ? Math.min(length, needed) : Math.max(length, needed);
      const limited = clamp(anchored, ...typical.length);
      if (limited !== length) {
        length = limited;
        note(`Measured from your current rig, which felt ${p.load}`, `oar length ${length}`, "app assumption");
      }
      if (limited !== anchored) {
        warnings.push(`Your current rig is far from the usual numbers, so this target may not feel ${p.load === "heavy" ? "lighter" : "heavier"}. Re-measure it first.`);
      }
    }
  }

  // 5. Height above the lowest point of the seat.
  let height: number;
  if (scull) height = p.weightClass === "light" ? 17 : 18;
  else {
    height = p.weightClass === "light" ? 16 : men && p.age === "open" ? 19 : 17;
    const hullTooBig = p.avgWeightKg !== undefined && p.hullMinKg !== undefined && p.avgWeightKg < p.hullMinKg;
    if (hullTooBig && height > 16) {
      height = 16;
      note("Boat is built for a heavier crew", "starting height 16", "published", "nolteSweep");
    }
  }
  if (scull) warnings.push("Scull height is for the starboard oarlock. Keep a 1 cm difference between the two sides.");
  if (!scull && p.blade === "comp") {
    warnings.push("Comp blade: Volker Nolte treats its sweep lengths as less proven than those for other blades, so test them on the water.");
  }

  // 6. Shell and rigger notes. Manufacturer specs are never guessed.
  const hull = [p.shellMake, p.shellModel].filter(Boolean).join(" ") || "this shell";
  if (p.avgWeightKg !== undefined && p.hullMaxKg !== undefined && p.avgWeightKg > p.hullMaxKg) {
    warnings.push(`Crew averages ${p.avgWeightKg} kg, above the ${p.hullMaxKg} kg you entered for ${hull}. It will sit low: check height on the water and expect to raise the oarlocks.`);
  }
  if (p.avgWeightKg !== undefined && p.hullMinKg !== undefined && p.avgWeightKg < p.hullMinKg) {
    warnings.push(`Crew averages ${p.avgWeightKg} kg, below the ${p.hullMinKg} kg you entered for ${hull}. It will sit high: check height on the water${scull ? " and expect to lower the oarlocks" : ""}.`);
  }
  if (p.hullMaxKg === undefined && p.hullMinKg === undefined) {
    warnings.push(`Add the weight range for ${hull} (maker's plate or spec sheet) to check hull fit.`);
  }
  if (p.riggerType === "wing-bow" || p.riggerType === "wing-stern") {
    warnings.push("Wing rigger: after moving the pin to change spread/span, re-check pitch and height, since both can shift.");
  } else if (p.riggerType === "side-mounted") {
    warnings.push("Side-mounted rigger: stay lengths control spread and pitch together. Re-check pitch after any change and match all seats.");
  }

  // 7. Compare with what is on the boat now.
  const targets = { spread, inboard, length, height, pitch: "4°" };
  const changes: Recommendation["changes"] = [];
  const order: Exclude<Setting, "pitch">[] = ["height", "spread", "inboard", "length"];
  for (const setting of order) {
    const current = p.current[setting];
    if (current === undefined) continue;
    changes.push({ setting, current, target: targets[setting], delta: round1(targets[setting] - current) });
  }
  for (const [key, [lo, hi]] of Object.entries(typical) as [Setting, [number, number]][]) {
    const value = p.current[key];
    if (value !== undefined && (value < lo || value > hi)) {
      warnings.push(`Current ${key} of ${value} is outside the usual ${lo} to ${hi} for ${scull ? "sculling" : "sweep"}. Re-measure before changing anything.`);
    }
  }

  const outboard = round1(length - targets.inboard);
  const loadChangePct =
    c.spread !== undefined && c.inboard !== undefined && c.length !== undefined
      ? round1((loadRatio(length, targets.inboard, spread) / loadRatio(c.length, c.inboard, c.spread) - 1) * 100)
      : null;

  return {
    targets,
    outboard,
    gearing: Math.round((outboard / targets.inboard) * 100) / 100,
    changes,
    loadChangePct,
    crewWatts: Math.round(crewWatts),
    referenceWatts: Math.round(referenceWatts),
    adjustments,
    warnings,
  };
}
