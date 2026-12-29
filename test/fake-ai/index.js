// Stand-in for Workers AI so the whole pipeline can run locally with no Cloudflare account.
import { WorkerEntrypoint } from "cloudflare:workers";

export default class FakeAi extends WorkerEntrypoint {
  async run(model, input) {
    const last = input.messages.at(-1).content;
    if (input.response_format) {
      if (last.includes("felt heavy")) return { response: { load: "heavy" } };
      return { response: {} };
    }
    if (last.includes("explode")) throw new Error("simulated model outage");
    if (last.startsWith("Crew:") && last.includes("Outage Crew")) throw new Error("simulated model outage");
    return { response: `FAKE ${model}: ${input.messages.length} messages` };
  }
  async fetch() {
    return new Response("fake ai");
  }
}
