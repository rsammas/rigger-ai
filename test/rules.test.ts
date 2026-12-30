import { describe, expect, it } from "vitest";
import { guardChanges } from "../src/server/llm";
import { recommend, watts } from "../src/shared/rules";
import { BLADES, BOATS, isScull, parseErg, parseErgList, profileSchema, type Profile } from "../src/shared/types";

const base: Profile = profileSchema.parse({
  crewName: "Test", boat: "8+", sex: "men", age: "open", weightClass: "heavy", level: "club",
  riggerType: "unknown", blade: "smoothie", erg2k: "6:30", technique: "solid", load: "ok",
  stroke: "ok", fade: false, conditions: "neutral",
});
const make = (over: Partial<Profile>) => recommend({ ...base, ...over });

describe("erg input", () => {
  it("parses times and rejects junk", () => {
    expect(parseErg("6:45.5")).toBe(405.5);
    expect(parseErg("645")).toBeNull();
    expect(parseErg("6:75")).toBeNull();
    expect(parseErg("2:00")).toBeNull();
    expect(parseErgList("6:20, 6:30")).toEqual([380, 390]);
    expect(parseErgList("6:20, x")).toBeNull();
  });
  it("uses the Concept2 pace to watts formula", () => {
    expect(watts(480)).toBeCloseTo(202.5, 1); // 2:00 per 500 m
  });
});

describe("baselines match published tables", () => {
  it("club men's eight matches the FISA club table (spread 84, inboard 114, length 374)", () => {
    expect(make({}).targets).toMatchObject({ spread: 84, inboard: 114, length: 374 });
  });
  it("sculls use span 160 and inboard span/2 + 8", () => {
    expect(make({ boat: "1x" }).targets).toMatchObject({ spread: 160, inboard: 88, length: 285 });
  });
  it("sweep spread follows the boat", () => {
    expect(make({ boat: "2-" }).targets.spread).toBe(86);
    expect(make({ boat: "4-" }).targets.spread).toBe(85);
  });
});

describe("adjustments", () => {
  const baseline = make({}).targets;
  it("heavy load shortens, light load lengthens", () => {
    expect(make({ load: "heavy" }).targets.length).toBe(baseline.length - 1);
    expect(make({ load: "light" }).targets.length).toBe(baseline.length + 1);
  });
  it("a short stroke pulls spread and inboard in by 1 for sweep", () => {
    expect(make({ stroke: "short" }).targets).toMatchObject({ spread: 83, inboard: 113, length: 371 });
  });
  it("a short stroke pulls span in by 2 and inboard by 1 for sculls", () => {
    expect(make({ boat: "1x", stroke: "short" }).targets).toMatchObject({ spread: 158, inboard: 87, length: 282 });
  });
  it("headwind adds 1 cm of inboard without changing spread", () => {
    expect(make({ conditions: "headwind" }).targets).toMatchObject({ spread: 84, inboard: 115 });
  });
  it("a strong erg lengthens, but on-water load feel outranks it", () => {
    expect(make({ erg2k: "5:55" }).targets.length).toBe(baseline.length + 2);
    const rec = make({ erg2k: "5:55", load: "heavy" });
    expect(rec.targets.length).toBe(baseline.length - 1);
    expect(rec.warnings.join(" ")).toContain("erg adjustment was skipped");
  });
  it("warns about hull weight range and uneven seats", () => {
    expect(make({ avgWeightKg: 95, hullMaxKg: 85 }).warnings.join(" ")).toContain("sit low");
    expect(make({ erg2k: "5:50, 7:00" }).warnings.join(" ")).toContain("per seat");
  });
  it("reports changes in order with deltas and the load change", () => {
    const rec = make({ current: { spread: 85, inboard: 114, length: 376 } });
    expect(rec.changes.map((c) => [c.setting, c.delta])).toEqual([["spread", -1], ["inboard", 0], ["length", -2]]);
    expect(rec.loadChangePct).toBeCloseTo(0.4, 1); // (260/84) / (262/85) - 1
  });
  it("never makes the boat heavier when the current rig already feels heavy, or the reverse", () => {
    const sweep = [[83, 113, 372], [85, 115, 376], [86, 116, 370], [84, 114, 374]];
    const scull = [[158, 87, 284], [160, 88, 288], [162, 89, 280]];
    for (const boat of BOATS) for (const [spread, inboard, length] of isScull(boat) ? scull : sweep)
      for (const erg2k of ["5:30", "6:30", "9:00"]) for (const stroke of ["short", "ok", "long"] as const) {
        const current = { spread: spread!, inboard: inboard!, length: length! };
        expect(make({ boat, erg2k, stroke, current, load: "heavy" }).loadChangePct!).toBeLessThan(0);
        expect(make({ boat, erg2k, stroke, current, load: "light" }).loadChangePct!).toBeGreaterThan(0);
      }
  });
  it("moves spread away from the current rig when the stroke is short or long", () => {
    expect(make({ stroke: "short", current: { spread: 82 } }).targets.spread).toBe(81);
    expect(make({ stroke: "long", current: { spread: 86 } }).targets.spread).toBe(87);
  });
  it("asks for the current rig when load is reported without it", () => {
    expect(make({ load: "heavy" }).warnings.join(" ")).toContain("Add the current");
  });
  it("flags implausible current measurements", () => {
    expect(make({ current: { inboard: 90 } }).warnings.join(" ")).toContain("Re-measure");
  });
});

describe("every combination stays in a sane range", () => {
  it("holds for all boats, blades and conditions", () => {
    let count = 0;
    for (const boat of BOATS) for (const blade of BLADES)
      for (const sex of ["men", "women"] as const) for (const age of ["junior", "open", "masters"] as const)
        for (const weightClass of ["heavy", "light"] as const) for (const load of ["heavy", "ok", "light"] as const)
          for (const stroke of ["short", "ok", "long"] as const) for (const erg2k of ["5:30", "7:00", "9:00"]) {
            const t = make({ boat, blade, sex, age, weightClass, load, stroke, erg2k, fade: true, technique: "novice", conditions: "headwind" }).targets;
            const [s, i, l] = isScull(boat)
              ? [[157, 163], [86, 91], [268, 292]]
              : [[83, 88], [112, 120], [356, 379]];
            for (const [value, [lo, hi]] of [[t.spread, s], [t.inboard, i], [t.length, l]] as [number, number[]][]) {
              expect(value).toBeGreaterThanOrEqual(lo!);
              expect(value).toBeLessThanOrEqual(hi!);
            }
            count++;
          }
    expect(count).toBe(7 * 3 * 2 * 3 * 2 * 3 * 3 * 3);
  });
});

describe("chat updates are guarded against model mistakes", () => {
  it("accepts values the coach actually said", () => {
    expect(guardChanges({ load: "heavy", current: { inboard: 115 } }, "inboard is 115 and it felt heavy", base))
      .toEqual({ load: "heavy", current: { inboard: 115 } });
  });
  it("drops invented numbers, bad values, unchanged fields and unknown keys", () => {
    const raw = { load: "ok", blade: "carbon", avgWeightKg: 90, erg2k: "6:10", boat: "1x", current: { length: 372, spread: 999 } };
    expect(guardChanges(raw, "how is it going", base)).toEqual({});
  });
  it("survives non-JSON output", () => {
    expect(guardChanges("sorry, I cannot", "x", base)).toEqual({});
  });
});

describe("follows Nolte where the app used to differ", () => {
  const masters = { age: "masters", technique: "solid" } as const;
  it("shortens for fading only for skilled masters", () => {
    expect(make({ ...masters, fade: true }).targets.length).toBe(make(masters).targets.length - 1);
    for (const over of [{}, { age: "junior" }, { age: "masters", technique: "developing" }] as const) {
      const rec = make({ ...over, fade: true });
      expect(rec.targets.length).toBe(make(over).targets.length);
      expect(rec.warnings.join(" ")).toContain("applies to experienced masters");
    }
  });
  it("starts heavyweight open men at 19, others at 17 or 16", () => {
    expect(make({}).targets.height).toBe(19);
    expect(make({ sex: "women" }).targets.height).toBe(17);
    expect(make({ age: "masters" }).targets.height).toBe(17);
    expect(make({ weightClass: "light" }).targets.height).toBe(16);
  });
  it("starts at 16 in a sweep boat built for a heavier crew, and leaves scull height alone", () => {
    expect(make({ avgWeightKg: 70, hullMinKg: 80 }).targets.height).toBe(16);
    expect(make({ boat: "1x", avgWeightKg: 70, hullMinKg: 80 }).targets.height).toBe(18);
  });
  it("gives a novice crew with light load more outboard and no extra spread", () => {
    const rec = make({ technique: "novice", load: "light" });
    expect(rec.targets).toMatchObject({ spread: 84, inboard: 114, length: 375 });
    expect(make({ technique: "novice" }).targets.spread).toBe(85);
  });
  it("says how scull height is measured and flags the comp blade", () => {
    expect(make({ boat: "1x" }).warnings.join(" ")).toContain("1 cm difference");
    expect(make({ blade: "comp" }).warnings.join(" ")).toContain("less proven");
  });
});
