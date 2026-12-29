import { unstable_readConfig } from "wrangler";
import { expect, it } from "vitest";

const production = unstable_readConfig({ config: "wrangler.jsonc" });
const staging = unstable_readConfig({ config: "wrangler.jsonc", env: "staging" });
const bindings = (c: typeof production) => ({
  ai: c.ai?.binding,
  durableObjects: c.durable_objects.bindings.map((b) => `${b.name}:${b.class_name}`),
  workflows: c.workflows.map((w) => `${w.binding}:${w.class_name}`),
});

it("gives staging the same bindings as production", () => {
  expect(bindings(staging)).toEqual(bindings(production));
});

it("never lets staging share a Worker or Workflow name with production", () => {
  expect(staging.name).not.toBe(production.name);
  const live = production.workflows.map((w) => w.name);
  for (const w of staging.workflows) expect(live).not.toContain(w.name);
  // A script_name would point staging at another Worker's Durable Object data.
  for (const b of staging.durable_objects.bindings) expect(b.script_name).toBeUndefined();
});
