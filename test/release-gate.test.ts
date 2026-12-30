import { describe, expect, it } from "vitest";
import { reasonForApproval } from "../scripts/release-gate.mjs";

type Pull = { number: number; merged_at: string | null; base: { ref: string }; labels: { name: string }[] };
const pull = (number: number, ...labels: string[]): Pull => ({
  number, merged_at: "2026-12-30", base: { ref: "main" }, labels: labels.map((name) => ({ name })),
});
const marked = pull(1, "auto-release");

function github(over: {
  deployed?: string[]; status?: string; files?: object[]; total?: number; pulls?: Record<string, Pull[]>;
} = {}) {
  const pulls = over.pulls ?? { aaaaaaa: [marked], bbbbbbb: [marked] };
  return async (path: string) => {
    if (path.includes("/deployments?")) return [{ id: 2, sha: "newer" }, { id: 1, sha: "live" }];
    if (path.includes("/statuses")) {
      const id = path.match(/deployments\/(\d+)/)![1];
      return (over.deployed ?? ["1"]).includes(id!) ? [{ state: "inactive" }, { state: "success" }] : [{ state: "waiting" }];
    }
    if (path.includes("/compare/live...head")) {
      return {
        status: over.status ?? "ahead",
        total_commits: over.total ?? Object.keys(pulls).length,
        commits: Object.keys(pulls).map((sha) => ({ sha })),
        files: over.files ?? [{ filename: "src/client/App.tsx" }],
      };
    }
    const found = path.match(/commits\/(\w+)\/pulls/);
    if (found) return pulls[found[1]!];
    throw new Error(`unexpected ${path}`);
  };
}
const why = (over?: Parameters<typeof github>[0]) => reasonForApproval({ repo: "o/r", sha: "head", get: github(over) });

describe("release without approval", () => {
  it("is allowed when everything since production was requested work", async () => {
    expect(await why()).toBeNull();
  });
  it("is refused when an earlier unapproved merge would ride along", async () => {
    expect(await why({ pulls: { aaaaaaa: [pull(5, "dependencies")], bbbbbbb: [marked] } })).toContain("#5");
  });
  it("is refused for a direct commit, an unmerged pull request or another base", async () => {
    expect(await why({ pulls: { aaaaaaa: [] } })).toContain("did not come from");
    expect(await why({ pulls: { aaaaaaa: [{ ...marked, merged_at: null }] } })).toContain("did not come from");
    expect(await why({ pulls: { aaaaaaa: [{ ...marked, base: { ref: "dev" } }] } })).toContain("did not come from");
  });
  it.each([
    ".github/workflows/deploy.yml", "CLAUDE.md", "development/PROCESS.md", "scripts/release-gate.mjs", "scripts/submissions.mjs",
  ])("is refused when %s changes", async (filename) => {
    expect(await why({ files: [{ filename }] })).toContain("release rules changed");
    expect(await why({ files: [{ filename: "x", previous_filename: filename }] })).toContain("release rules changed");
  });
  it("is refused when it cannot see everything", async () => {
    expect(await why({ deployed: [] })).toContain("no earlier successful");
    expect(await why({ status: "diverged" })).toContain("not ahead");
    expect(await why({ total: 400 })).toContain("too many");
  });
  it("fails, rather than allows, when GitHub cannot be read", async () => {
    const get = async () => { throw new Error("HTTP 403"); };
    await expect(reasonForApproval({ repo: "o/r", sha: "head", get })).rejects.toThrow("403");
  });
});
