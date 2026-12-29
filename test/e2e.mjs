// Runs the production build in the local Workers runtime with a fake model.
// Usage: npm run build && npm run test:e2e
import { spawn } from "node:child_process";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
import { AgentClient } from "agents/client";

const built = "dist/cf_ai_rowing_rigger/wrangler.json";
const testConfig = "dist/cf_ai_rowing_rigger/wrangler.e2e.json";
const config = JSON.parse(readFileSync(built, "utf8"));
delete config.ai;
config.services = [{ binding: "AI", service: "fake-ai" }];
writeFileSync(testConfig, JSON.stringify(config));
rmSync(".wrangler/e2e", { recursive: true, force: true });

const port = 8799;
const server = spawn(
  "npx",
  ["wrangler", "dev", "-c", testConfig, "-c", "test/fake-ai/wrangler.jsonc", "--port", String(port), "--persist-to", ".wrangler/e2e"],
  { stdio: ["ignore", "pipe", "pipe"], detached: true },
);
let log = "";
server.stdout.on("data", (d) => (log += d));
server.stderr.on("data", (d) => (log += d));

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(check, what, ms = 30_000) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await check()) return;
    await sleep(150);
  }
  throw new Error(`Timed out waiting for ${what}`);
}

const profile = {
  crewName: "Varsity", boat: "8+", sex: "men", age: "open", weightClass: "heavy", level: "club",
  riggerType: "wing-bow", blade: "smoothie", erg2k: "6:30", technique: "solid", load: "ok",
  stroke: "ok", fade: false, conditions: "neutral", current: { spread: 85, inboard: 115, length: 376 },
};

let passed = 0;
const ok = (name) => (passed++, console.log(`ok - ${name}`));
const clients = [];

function connect(name) {
  let state;
  const client = new AgentClient({ agent: "RiggingAgent", name, host: `127.0.0.1:${port}`, protocol: "ws", onStateUpdate: (s) => (state = s) });
  clients.push(client);
  return { client, get state() { return state; } };
}
const gap = () => sleep(1600); // the agent allows one request per 1.5 s

try {
  await until(async () => fetch(`http://127.0.0.1:${port}/`).then((r) => r.ok, () => false), "server");
  const html = await (await fetch(`http://127.0.0.1:${port}/`)).text();
  assert.match(html, /Rigging Advisor/);
  ok("static page is served");

  const bad = await fetch(`http://127.0.0.1:${port}/agents/rigging-agent/guessable`);
  assert.equal(bad.status, 404);
  ok("guessable workspace names are rejected");

  const id = crypto.randomUUID();
  const a = connect(id);
  await a.client.ready;
  await until(() => a.state, "initial state");

  await assert.rejects(a.client.call("analyze", [{ ...profile, erg2k: "fast" }]), /2k times/);
  ok("bad input is rejected with a readable message");

  await a.client.call("analyze", [profile]);
  await until(() => a.state.status === "idle" && a.state.recommendation, "workflow result");
  assert.deepEqual(
    [a.state.recommendation.targets.spread, a.state.recommendation.targets.inboard, a.state.recommendation.targets.length],
    [84, 114, 374],
  );
  assert.match(a.state.explanation, /^FAKE @cf\/meta\/llama-3\.3/);
  assert.equal(a.state.history.length, 1);
  ok("workflow calculates, explains and saves");

  await gap();
  await assert.rejects(
    (async () => { await a.client.call("chat", ["hello"]); await a.client.call("chat", ["again"]); })(),
    /Slow down/,
  );
  ok("rapid requests are throttled");

  await until(() => a.state.messages.length === 2, "chat reply");
  assert.equal(a.state.messages[1].role, "assistant");
  ok("chat answers and remembers the exchange");

  await gap();
  await a.client.call("chat", ["The load felt heavy today"]);
  await until(() => a.state.history.length === 2 && a.state.status === "idle", "chat-driven rerun");
  assert.equal(a.state.profile.load, "heavy");
  assert.equal(a.state.recommendation.targets.length, 370);
  assert.ok(a.state.recommendation.loadChangePct < 0, "heavy report must lighten the current rig");
  await until(() => a.state.messages.at(-1).text.startsWith("Updated:"), "result posted to chat");
  ok("a chat message updates the crew and reruns the workflow");

  await gap();
  await a.client.call("chat", ["It still feels heavy"]);
  await until(() => /already recorded as heavy/.test(a.state.messages.at(-1).text), "repeat reply");
  assert.equal(a.state.history.length, 2);
  ok("a repeated load report is answered without a rerun");

  a.client.setState({ ...a.state, profile: null });
  await sleep(500);
  const b = connect(id);
  await until(() => b.state, "second connection");
  assert.equal(b.state.profile.load, "heavy");
  assert.equal(b.state.history.length, 2);
  ok("memory persists across connections and clients cannot overwrite it");

  await gap();
  await b.client.call("analyze", [{ ...profile, crewName: "Outage Crew" }]);
  await until(() => b.state.status === "idle" && /unavailable/.test(b.state.explanation ?? ""), "fallback", 60_000);
  assert.equal(b.state.recommendation.targets.length, 374);
  ok("numbers still arrive when the model is down");

  const other = connect(crypto.randomUUID());
  await until(() => other.state, "other workspace");
  assert.equal(other.state.profile, null);
  ok("workspaces are isolated");

  await b.client.call("reset", []);
  await until(() => b.state.profile === null && b.state.history.length === 0, "reset");
  ok("erase clears memory");

  console.log(`\n${passed} end-to-end checks passed`);
} catch (error) {
  console.error(error);
  console.error(log.slice(-5000));
  process.exitCode = 1;
} finally {
  for (const c of clients) c.close();
  process.kill(-server.pid);
}
