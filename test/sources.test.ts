import { describe, expect, it } from "vitest";
import { recommend } from "../src/shared/rules";
import { SOURCES } from "../src/shared/sources";
import { BOATS, profileSchema, type Profile } from "../src/shared/types";

const base: Profile = profileSchema.parse({
  crewName: "Test", boat: "8+", sex: "men", age: "open", weightClass: "heavy", level: "club",
  riggerType: "unknown", blade: "smoothie", erg2k: "6:30", technique: "solid", load: "ok",
  stroke: "ok", fade: false, conditions: "neutral",
});

describe("citations", () => {
  it("every published adjustment names a source and no app assumption borrows one", () => {
    for (const boat of BOATS) {
      for (const stroke of ["short", "long"] as const) {
        for (const load of ["heavy", "ok", "light"] as const) {
          const rec = recommend({
            ...base, boat, stroke, load, sex: "women", age: "junior", weightClass: "light", technique: "novice",
            fade: true, conditions: "headwind", erg2k: "5:55",
            current: { spread: boat.endsWith("x") ? 160 : 85, inboard: boat.endsWith("x") ? 88 : 115, length: boat.endsWith("x") ? 286 : 374 },
          });
          for (const a of rec.adjustments) {
            if (a.basis === "app assumption") expect(a.sources, a.reason).toEqual([]);
            else expect(a.sources?.length, a.reason).toBeGreaterThan(0);
            for (const id of a.sources ?? []) expect(SOURCES[id]).toBeDefined();
          }
        }
      }
    }
  });

  it("the README lists every source the app shows", async () => {
    const { readFileSync } = await import("node:fs");
    const readme = readFileSync(new URL("../README.md", import.meta.url), "utf8");
    for (const s of Object.values(SOURCES)) expect(readme).toContain(s.url);
  });
});
