// Checks a deployed app: the page loads, the workflow finishes and the real model answers.
// Usage: node test/smoke.mjs <url, or the file wrangler wrote to WRANGLER_OUTPUT_FILE_PATH>
// Each run makes one Workers AI call and erases the test crew afterwards.
import { existsSync, readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { AgentClient } from "agents/client";

function target(arg) {
  assert.ok(arg, "Give a URL or a wrangler output file");
  if (!existsSync(arg)) return new URL(arg);
  const found = readFileSync(arg, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line))
    .filter((entry) => entry.type === "deploy")
    .flatMap((entry) => entry.targets ?? [])
    .find((t) => t.includes(".workers.dev"));
  assert.ok(found, "The deploy reported no workers.dev address");
  return new URL(found.startsWith("http") ? found : `https://${found}`);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(check, what, ms) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await check()) return;
    await sleep(500);
  }
  throw new Error(`Timed out waiting for ${what}`);
}

const url = target(process.argv[2]);
let client;
let state;
try {
  // A first deploy can take a little while to start answering.
  await until(
    () => fetch(url, { signal: AbortSignal.timeout(10_000) }).then(async (r) => r.ok && /Rigging Advisor/.test(await r.text()), () => false),
    `the page at ${url.origin}`,
    90_000,
  );
  console.log(`ok - page is served at ${url.origin}`);

  client = new AgentClient({
    agent: "RiggingAgent",
    name: crypto.randomUUID(),
    host: url.host,
    protocol: url.protocol === "https:" ? "wss" : "ws",
    onStateUpdate: (s) => (state = s),
  });
  await until(() => state, "the agent connection", 30_000);
  await client.call(
    "analyze",
    [{
      crewName: "Smoke test", boat: "8+", sex: "men", age: "open", weightClass: "heavy", level: "club",
      riggerType: "wing-bow", blade: "smoothie", erg2k: "6:30", technique: "solid", load: "ok",
      stroke: "ok", fade: false, conditions: "neutral", current: {},
    }],
    { timeout: 30_000 },
  );
  await until(() => state.status === "error" || (state.status === "idle" && state.recommendation), "the workflow", 180_000);
  assert.equal(state.status, "idle", state.step);
  assert.ok(state.recommendation.targets.length > 0);
  console.log("ok - workflow calculated and saved the numbers");
  assert.doesNotMatch(state.explanation, /AI explanation is unavailable/, "Workers AI did not answer");
  console.log("ok - the model explained them");
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  if (client) {
    if (state) await client.call("reset", [], { timeout: 10_000 }).catch((e) => console.error("could not erase the test crew", e));
    client.close();
  }
}
