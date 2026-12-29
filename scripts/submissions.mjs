// Moves feature documents between the development/ folders and records every decision.
// The rules for deciding and building are in development/PROCESS.md.
// Usage: node scripts/submissions.mjs <list|check|start|deploy|decline|override|remove> ["file name"] [options]
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

export const STATES = ["submissions", "processing", "deployed", "declined"];

// Every one of these must pass before a feature can be marked deployed.
const GATE = [
  ["run", "typecheck"],
  ["test"],
  ["run", "build"],
  ["run", "test:e2e"],
  ["audit"],
];

const fail = (message) => {
  throw new Error(message);
};

const exists = (path) => {
  try {
    lstatSync(path);
    return true;
  } catch (error) {
    if (error.code === "ENOENT") return false;
    throw error;
  }
};

/** Why a name cannot be used as a document, or null if it can. */
export function nameProblem(name) {
  if (typeof name !== "string" || !name) return "give a file name";
  if (/[/\\]/.test(name)) return "use the file name only, without folders";
  if (name.startsWith(".") || name.startsWith("-")) return "the name cannot start with '.' or '-'";
  if (/[\p{Cc}\u2028\u2029]/u.test(name)) return "the name contains control characters";
  if (Buffer.byteLength(name) > 200) return "the name is too long";
  return null;
}

/** A path under development/, refusing symlinks so nothing can be read or written outside it. */
function path(root, ...parts) {
  let current = root;
  for (const part of ["development", ...parts]) {
    current = join(current, part);
    if (exists(current) && lstatSync(current).isSymbolicLink()) fail(`${current} is a symbolic link; remove it`);
  }
  return current;
}

function documentPath(root, state, name) {
  const problem = nameProblem(name);
  if (problem) fail(name ? `${JSON.stringify(name)}: ${problem}` : "Give the file name of the document");
  const file = path(root, state, name);
  if (exists(file) && !lstatSync(file).isFile()) fail(`${state}/${name} is not a regular file`);
  return file;
}

const recordPath = (root, name) => path(root, "records", `${name}.md`);
const hash = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
const oneLine = (text) => String(text ?? "").replace(/[\p{Cc}\u2028\u2029]+/gu, " ").trim().slice(0, 2000);

export function history(root, name) {
  const file = recordPath(root, name);
  if (!existsSync(file)) return [];
  const entries = [];
  for (const line of readFileSync(file, "utf8").split("\n")) {
    const heading = /^## (\d{4}-\d{2}-\d{2}) ([a-z-]+)\s*$/.exec(line);
    if (heading) entries.push({ date: heading[1], action: heading[2] });
    const field = /^- ([a-z0-9]+): (.*?)\s*$/.exec(line);
    if (field && entries.length) entries.at(-1)[field[1]] = field[2];
  }
  return entries;
}

function record(root, name, action, fields) {
  const file = recordPath(root, name);
  mkdirSync(dirname(file), { recursive: true });
  const title = existsSync(file) ? "" : `# ${name}\n`;
  const lines = Object.entries(fields).map(([key, value]) => `- ${key}: ${oneLine(value)}\n`);
  appendFileSync(file, `${title}\n## ${new Date().toISOString().slice(0, 10)} ${action}\n${lines.join("")}`);
}

// Git drops a folder once it is empty, so a missing one just holds nothing.
function names(root, state) {
  const folder = path(root, state);
  return existsSync(folder) ? readdirSync(folder).filter((n) => !n.startsWith(".")).sort() : [];
}

const lastDecision = (entries) => entries.findLast((e) => e.action !== "started");

/** True while the owner has overruled a decline and it has not been acted on yet. */
function overridden(root, name, sha256) {
  const last = lastDecision(history(root, name));
  if (!last) return false;
  // Putting an unchanged declined document back into submissions/ is also an override.
  return last.action === "override-requested" || (last.action === "declined" && last.sha256 === sha256);
}

function submissionNote(root, name) {
  const problem = nameProblem(name);
  if (problem) return `cannot be processed: ${problem}`;
  const file = join(path(root, "submissions"), name);
  if (!lstatSync(file).isFile()) return "cannot be processed: not a regular file";
  if (exists(path(root, "deployed", name))) return "cannot be processed: a deployed feature has this name, so rename it";
  if (exists(path(root, "processing", name))) return "waiting: a document with this name is still in processing";
  const sha256 = hash(file);
  if (overridden(root, name, sha256)) return "OWNER OVERRIDE: add this feature";
  return history(root, name).length ? "resubmitted with changes: decide again" : "new";
}

export function list(root) {
  return STATES.flatMap((state) =>
    names(root, state).map((name) => ({
      state,
      name,
      note: state === "submissions" ? submissionNote(root, name) : (history(root, name).at(-1)?.action ?? "no record"),
    })),
  );
}

/** Problems with the folders, such as a file moved by hand. An empty list means all is well. */
export function check(root) {
  const problems = [];
  const seen = new Map();
  const allowed = { processing: ["started", "removal-requested"], deployed: ["deployed"], declined: ["declined"] };
  path(root, "records");
  for (const state of STATES) {
    for (const name of names(root, state)) {
      if (lstatSync(join(path(root, state), name)).isSymbolicLink()) {
        problems.push(`${state}/${name} is a symbolic link`);
        continue;
      }
      if (state === "submissions") continue;
      try {
        const file = documentPath(root, state, name);
        const last = history(root, name).at(-1);
        if (!last || !allowed[state].includes(last.action)) {
          problems.push(`${state}/${name}: its record does not say it belongs here; move it with scripts/submissions.mjs`);
        } else if (state !== "processing" && last.sha256 !== hash(file)) {
          problems.push(`${state}/${name} was edited after the decision; put changes in a new document in submissions/`);
        }
        if (seen.has(name)) problems.push(`${name} is in both ${seen.get(name)}/ and ${state}/`);
        seen.set(name, state);
      } catch (error) {
        problems.push(error.message);
      }
    }
  }
  return problems;
}

function move(root, name, from, to) {
  const source = documentPath(root, from, name);
  const target = documentPath(root, to, name);
  if (!exists(source)) fail(`${from}/${name} does not exist`);
  if (exists(target)) fail(`${to}/${name} already exists`);
  mkdirSync(dirname(target), { recursive: true });
  renameSync(source, target);
}

export function start(root, name) {
  const source = documentPath(root, "submissions", name);
  if (!exists(source)) fail(`submissions/${name} does not exist`);
  if (exists(documentPath(root, "deployed", name))) fail(`deployed/${name} already exists; rename the new document`);
  if (exists(documentPath(root, "processing", name))) fail(`processing/${name} already exists`);
  const sha256 = hash(source);
  const fields = overridden(root, name, sha256) ? { sha256, override: "add" } : { sha256 };
  // A declined copy from an earlier round is replaced; git history and the record keep it.
  rmSync(documentPath(root, "declined", name), { force: true });
  move(root, name, "submissions", "processing");
  record(root, name, "started", fields);
}

export function runGate(root) {
  for (const args of GATE) {
    console.log(`\n> npm ${args.join(" ")}`);
    if (spawnSync("npm", args, { cwd: root, stdio: "inherit" }).status !== 0) {
      fail(`Not deployed: "npm ${args.join(" ")}" failed. Fix it and try again.`);
    }
  }
}

export function deploy(root, name, { summary, security }, gate = runGate) {
  if (!oneLine(summary)) fail("--summary is required: what was added");
  if (!oneLine(security)) fail("--security is required: what the security review covered and what it found");
  const file = documentPath(root, "processing", name);
  if (!exists(file)) fail(`processing/${name} does not exist`);
  const started = history(root, name).at(-1);
  if (started?.action !== "started") fail(`${name} is not being built (last record: ${started?.action ?? "none"})`);
  if (started.sha256 !== hash(file)) {
    fail(`processing/${name} changed since work started. Move it back to submissions/ and start again.`);
  }
  // The assignment requires prompt history, so every feature has to be in it.
  const prompts = join(root, "PROMPTS.md");
  if (!existsSync(prompts) || !readFileSync(prompts, "utf8").includes(name)) {
    fail(`Add an entry to PROMPTS.md that names "${name}" and the prompts used to build it.`);
  }
  gate(root);
  const sha256 = hash(file);
  move(root, name, "processing", "deployed");
  record(root, name, "deployed", { sha256, summary, security, checks: GATE.map((a) => `npm ${a.join(" ")}`).join(", ") });
}

export function decline(root, name, { reason, owner = false }) {
  if (!oneLine(reason)) fail("--reason is required");
  const file = documentPath(root, "processing", name);
  if (!exists(file)) fail(`processing/${name} does not exist; run start first`);
  if (history(root, name).at(-1)?.override === "add" && !owner) {
    fail("The owner overrode a decline for this one. Only decline it with --owner, when the owner says to.");
  }
  const sha256 = hash(file);
  move(root, name, "processing", "declined");
  record(root, name, "declined", { sha256, reason });
}

/** The owner wants a declined feature added after all. */
export function override(root, name) {
  const file = documentPath(root, "declined", name);
  if (!exists(file)) fail(`declined/${name} does not exist`);
  const sha256 = hash(file);
  move(root, name, "declined", "submissions");
  record(root, name, "override-requested", { sha256 });
}

/** The owner wants a deployed feature taken out. Remove the code, then decline it. */
export function remove(root, name, { reason }) {
  if (!oneLine(reason)) fail("--reason is required");
  move(root, name, "deployed", "processing");
  record(root, name, "removal-requested", { reason });
}

function main(argv) {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const { values, positionals } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      summary: { type: "string" },
      security: { type: "string" },
      reason: { type: "string" },
      owner: { type: "boolean" },
    },
  });
  const [command, name, ...extra] = positionals;
  if (extra.length) fail("Put quotes around a file name that has spaces");
  const commands = {
    list: () => {
      const rows = list(root);
      console.log(rows.length ? rows.map((r) => `${r.state}/${oneLine(r.name)}  [${r.note}]`).join("\n") : "No documents.");
    },
    check: () => {
      const problems = check(root);
      // File names come from whoever added the file, so strip terminal control characters.
      if (problems.length) fail(problems.map(oneLine).join("\n"));
      console.log("The development folders are consistent.");
    },
    start: () => start(root, name),
    deploy: () => deploy(root, name, values),
    decline: () => decline(root, name, values),
    override: () => override(root, name),
    remove: () => remove(root, name, values),
  };
  if (!Object.hasOwn(commands, command)) fail(`Commands: ${Object.keys(commands).join(", ")}`);
  commands[command]();
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
