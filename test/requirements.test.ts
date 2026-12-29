// The Cloudflare assignment this app answers needs these parts. A feature must not remove any of them.
// How they behave is covered by test/e2e.mjs.
import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (file: string) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const wrangler = JSON.parse(read("wrangler.jsonc").replace(/^\s*\/\/.*$/gm, ""));

describe("assignment requirements", () => {
  it("an LLM: a model on Workers AI", () => {
    expect(wrangler.ai?.binding).toBe("AI");
    expect(read("src/server/llm.ts")).toMatch(/MODEL = "@cf\//);
  });

  it("workflow and coordination: a Workflow and a Durable Object", () => {
    expect(wrangler.workflows?.length).toBeGreaterThan(0);
    expect(wrangler.durable_objects?.bindings.length).toBeGreaterThan(0);
  });

  it("user input by chat", () => {
    expect(read("src/client/App.tsx")).toContain('call("chat"');
    expect(read("src/server/agent.ts")).toMatch(/async chat\(/);
  });

  it("memory or state", () => {
    expect(wrangler.migrations?.some((m: { new_sqlite_classes?: string[] }) => m.new_sqlite_classes?.length)).toBe(true);
    expect(read("src/server/agent.ts")).toContain("setState(");
  });

  it("prompt history", () => {
    expect(existsSync(new URL("../PROMPTS.md", import.meta.url))).toBe(true);
  });
});
