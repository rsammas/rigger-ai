import { expect, it } from "vitest";
import { inventedNumbers, isFallback, score } from "../scripts/eval-checks.mjs";
import { findFailures, WORKFLOWS } from "../scripts/workflow-failures.mjs";
import { unstable_readConfig } from "wrangler";

it("flags only numbers the model was never given", () => {
  const given = { spread: 84, length: 374, erg2k: "6:30", pitch: "4.0" };
  expect(inventedNumbers("1. Use a spread of 84 cm and length 374, 2k 6:30, up to 2 cm over 2000 m.", given)).toEqual([]);
  expect(inventedNumbers("Try a spread of 95 cm.", given)).toEqual([95]);
  expect(inventedNumbers("You asked about 95 cm.", given, "use 95 cm")).toEqual([]);
});

it("fails a run on a missed must-check or a low score", () => {
  const pass = { pass: true, must: false };
  expect(score([]).ok).toBe(false);
  expect(score([pass, pass, pass, pass, { pass: false, must: false }]).ok).toBe(true);
  expect(score([pass, pass, pass, pass, { pass: false, must: true }]).ok).toBe(false);
  expect(score([pass, { pass: false, must: false }]).ok).toBe(false);
  expect(isFallback("I could not reach the model just now.")).toBe(true);
});

it("watches the workflows that are actually configured", () => {
  const names = [undefined, "staging"].flatMap((env) =>
    unstable_readConfig({ config: "wrangler.jsonc", env }).workflows.map((w) => w.name),
  );
  expect(WORKFLOWS).toEqual(names);
});

const reply = (status: number, body: unknown) => async () => new Response(JSON.stringify(body), { status });

it("reports errored runs and never mistakes a failed lookup for none", async () => {
  const ok = reply(200, { success: true, result: [{ id: "abc", created_on: "2026-12-29T00:00:00Z" }] });
  const found = await findFailures({ account: "a", token: "t", request: ok });
  expect(found.map((f) => f.workflow)).toEqual(WORKFLOWS);
  const denied = reply(403, { success: false, errors: [{ message: "nope" }] });
  await expect(findFailures({ account: "a", token: "t", request: denied })).rejects.toThrow("HTTP 403");
});
