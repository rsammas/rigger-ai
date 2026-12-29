import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { check, decline, deploy, history, list, override, remove, start, STATES } from "../scripts/submissions.mjs";

const NAME = "My feature idea.md";
const notes = { summary: "Added it", security: "Reviewed the diff; no findings" };
const pass = () => {};

let root: string;
const at = (state: string, name = NAME) => join(root, "development", state, name);
const submit = (text = "Please add a thing", name = NAME) => writeFileSync(at("submissions", name), text);
const logPrompt = () => writeFileSync(join(root, "PROMPTS.md"), `Built from "${NAME}"`);
const note = () => list(root).find((r) => r.state === "submissions")?.note;
const where = () => list(root).map((r) => r.state);

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "submissions-"));
  for (const dir of [...STATES, "records"]) mkdirSync(join(root, "development", dir), { recursive: true });
  logPrompt();
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

describe("development folders", () => {
  it("are consistent in this repository", () => {
    expect(check(fileURLToPath(new URL("..", import.meta.url)))).toEqual([]);
  });

  it("move a document from submissions through processing to deployed", () => {
    submit();
    expect(note()).toBe("new");
    start(root, NAME);
    expect(where()).toEqual(["processing"]);
    deploy(root, NAME, notes, pass);
    expect(where()).toEqual(["deployed"]);
    expect(history(root, NAME).map((e) => e.action)).toEqual(["started", "deployed"]);
    expect(check(root)).toEqual([]);
  });

  it("keep a document in processing when a check fails", () => {
    submit();
    start(root, NAME);
    const broken = () => {
      throw new Error("tests failed");
    };
    expect(() => deploy(root, NAME, notes, broken)).toThrow("tests failed");
    expect(where()).toEqual(["processing"]);
    expect(history(root, NAME).at(-1)?.action).toBe("started");
  });

  it("require the feature to be in the prompt history", () => {
    submit();
    start(root, NAME);
    writeFileSync(join(root, "PROMPTS.md"), "nothing about it");
    expect(() => deploy(root, NAME, notes, pass)).toThrow("PROMPTS.md");
    expect(where()).toEqual(["processing"]);
  });

  it("require a summary, a security review and a reason", () => {
    submit();
    start(root, NAME);
    expect(() => deploy(root, NAME, { ...notes, security: " " }, pass)).toThrow("--security");
    expect(() => deploy(root, NAME, { ...notes, summary: "" }, pass)).toThrow("--summary");
    expect(() => decline(root, NAME, { reason: "" })).toThrow("--reason");
  });

  it("do not deploy a document that changed during the work", () => {
    submit();
    start(root, NAME);
    writeFileSync(at("processing"), "Something else");
    expect(() => deploy(root, NAME, notes, pass)).toThrow("changed since work started");
  });

  it.each(["by command", "by moving the file"])("treat an override %s as an instruction to add", (how) => {
    submit();
    start(root, NAME);
    decline(root, NAME, { reason: "Not useful" });
    if (how === "by command") override(root, NAME);
    else renameSync(at("declined"), at("submissions"));
    expect(note()).toBe("OWNER OVERRIDE: add this feature");
    start(root, NAME);
    expect(() => decline(root, NAME, { reason: "Still no" })).toThrow("--owner");
    deploy(root, NAME, notes, pass);
    expect(check(root)).toEqual([]);
  });

  it("decide again when a declined document comes back changed", () => {
    submit();
    start(root, NAME);
    decline(root, NAME, { reason: "Too vague" });
    submit("Please add a thing, with these details");
    expect(note()).toBe("resubmitted with changes: decide again");
    start(root, NAME);
    expect(where()).toEqual(["processing"]);
    expect(check(root)).toEqual([]);
  });

  it("let the owner have a deployed feature removed", () => {
    submit();
    start(root, NAME);
    deploy(root, NAME, notes, pass);
    remove(root, NAME, { reason: "Owner does not want it" });
    expect(() => deploy(root, NAME, notes, pass)).toThrow("not being built");
    decline(root, NAME, { reason: "Removed at the owner's request" });
    expect(where()).toEqual(["declined"]);
    expect(check(root)).toEqual([]);
  });

  it("cope with empty folders that git has dropped", () => {
    submit();
    for (const dir of ["processing", "deployed", "declined", "records"]) rmSync(join(root, "development", dir), { recursive: true });
    expect(check(root)).toEqual([]);
    start(root, NAME);
    decline(root, NAME, { reason: "No" });
    expect(where()).toEqual(["declined"]);
    expect(check(root)).toEqual([]);
  });

  it("do not let a new document overwrite a deployed one", () => {
    submit();
    start(root, NAME);
    deploy(root, NAME, notes, pass);
    submit("A different idea");
    expect(note()).toContain("rename it");
    expect(() => start(root, NAME)).toThrow("rename the new document");
  });

  it("refuse names that leave the folders", () => {
    for (const name of ["../x.md", "a/b.md", "..", ".hidden", "-x", "a\nb", ""]) {
      expect(() => start(root, name), JSON.stringify(name)).toThrow();
    }
  });

  it("refuse symbolic links", () => {
    const secret = join(root, "secret");
    writeFileSync(secret, "secret");
    symlinkSync(secret, at("submissions"));
    expect(note()).toBe("cannot be processed: not a regular file");
    expect(() => start(root, NAME)).toThrow("symbolic link");
    expect(check(root)).toHaveLength(1);
    rmSync(at("submissions"));

    submit();
    symlinkSync(secret, join(root, "development", "records", `${NAME}.md`));
    expect(() => start(root, NAME)).toThrow("symbolic link");
    expect(readFileSync(secret, "utf8")).toBe("secret");
  });

  it("do not let a reason forge a record entry", () => {
    submit();
    start(root, NAME);
    decline(root, NAME, { reason: "no\n## 2026-01-01 deployed\n- sha256: abc" });
    expect(history(root, NAME).map((e) => e.action)).toEqual(["started", "declined"]);
  });

  it("report a file that was moved or edited by hand", () => {
    writeFileSync(at("deployed"), "never processed");
    expect(check(root)[0]).toContain("record does not say");
    rmSync(at("deployed"));
    submit();
    start(root, NAME);
    deploy(root, NAME, notes, pass);
    writeFileSync(at("deployed"), "edited later");
    expect(check(root)[0]).toContain("edited after the decision");
  });
});
