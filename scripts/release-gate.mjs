// Decides whether production may deploy without the owner's approval.
// Automatic only if every commit since the last successful production deploy came from a merged pull
// request labelled "auto-release", and none of the files that set these rules changed.
// Anything it cannot establish means approval is needed. Writes needs_approval to GITHUB_OUTPUT.
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export const LABEL = "auto-release";
const PROTECTED = /^(?:\.github\/|\.claude\/|CLAUDE\.md$|development\/PROCESS\.md$|scripts\/submissions\.mjs$|scripts\/release-gate\.mjs$)/;

/** Returns why approval is needed, or null if the release may go out by itself. */
export async function reasonForApproval({ repo, sha, get }) {
  let base;
  for (const d of await get(`/repos/${repo}/deployments?environment=production&per_page=30`)) {
    const statuses = await get(`/repos/${repo}/deployments/${d.id}/statuses?per_page=100`);
    if (statuses.some((s) => s.state === "success")) {
      base = d.sha;
      break;
    }
  }
  if (!base) return "no earlier successful production deploy was found";

  const diff = await get(`/repos/${repo}/compare/${base}...${sha}?per_page=250`);
  if (diff.status !== "ahead") return `this commit is not ahead of the one in production (${diff.status})`;
  // The API truncates long comparisons; a part that was not seen cannot be vouched for.
  if (diff.total_commits !== diff.commits.length || !diff.files || diff.files.length >= 300) {
    return "too many changes to check";
  }
  const guarded = diff.files.flatMap((f) => [f.filename, f.previous_filename]).find((f) => f && PROTECTED.test(f));
  if (guarded) return `the release rules changed (${guarded})`;

  for (const commit of diff.commits) {
    const pulls = (await get(`/repos/${repo}/commits/${commit.sha}/pulls`)).filter(
      (p) => p.merged_at && p.base.ref === "main",
    );
    const short = commit.sha.slice(0, 7);
    if (!pulls.length) return `commit ${short} did not come from a merged pull request`;
    const unmarked = pulls.find((p) => !p.labels.some((l) => l.name === LABEL));
    if (unmarked) return `pull request #${unmarked.number} is not labelled ${LABEL}`;
  }
  return null;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const { GITHUB_REPOSITORY: repo, GITHUB_SHA: sha, GITHUB_TOKEN: token, GITHUB_OUTPUT } = process.env;
  const get = async (path) => {
    const response = await fetch(`https://api.github.com${path}`, {
      headers: { Authorization: `Bearer ${token}`, Accept: "application/vnd.github+json" },
    });
    if (!response.ok) throw new Error(`GitHub ${path}: HTTP ${response.status}`);
    return response.json();
  };
  const reason = await reasonForApproval({ repo, sha, get });
  console.log(reason ? `Production needs approval: ${reason}` : "Production will deploy without approval");
  if (GITHUB_OUTPUT) appendFileSync(GITHUB_OUTPUT, `needs_approval=${reason !== null}\n`);
}
