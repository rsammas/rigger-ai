// Lists Cloudflare Workflow runs that errored recently, in production and staging.
// Needs CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID. Writes a report to the file named in REPORT.
import { writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export const WORKFLOWS = ["rigging-workflow", "rigging-workflow-staging"];

export async function findFailures({ account, token, hours = 7, now = Date.now(), request = fetch }) {
  const since = new Date(now - hours * 3_600_000).toISOString();
  const found = [];
  for (const workflow of WORKFLOWS) {
    const url = new URL(`https://api.cloudflare.com/client/v4/accounts/${account}/workflows/${workflow}/instances`);
    url.search = new URLSearchParams({ status: "errored", date_start: since, per_page: "100" });
    const response = await request(url, { headers: { Authorization: `Bearer ${token}` } });
    const body = await response.json().catch(() => null);
    // A failed lookup must not look like "no failures".
    if (!response.ok || !body?.success) {
      throw new Error(`Could not list ${workflow}: HTTP ${response.status} ${JSON.stringify(body?.errors ?? "")}`);
    }
    for (const run of body.result) found.push({ workflow, id: run.id, at: run.created_on });
  }
  return found;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const { CLOUDFLARE_ACCOUNT_ID: account, CLOUDFLARE_API_TOKEN: token, REPORT } = process.env;
  if (!account || !token) throw new Error("Set CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN");
  const found = await findFailures({ account, token });
  console.log(`${found.length} errored workflow run(s) in the last 7 hours`);
  if (found.length) {
    const lines = found.map((f) => `- \`${f.workflow}\` run \`${f.id}\`, started ${f.at}`);
    const report = `Workflow runs that errored:\n\n${lines.join("\n")}\n\nOpen Workers & Pages → Workflows in the Cloudflare dashboard for the error.\n`;
    console.log(report);
    if (REPORT) writeFileSync(REPORT, report);
  }
}
