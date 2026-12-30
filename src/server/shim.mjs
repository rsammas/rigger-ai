// Entry point. Everything is Rust except this class: a Workflow has to extend WorkflowEntrypoint,
// which workers-rs cannot do yet. It only orders the steps; the work of each is in Rust.
import { WorkflowEntrypoint } from "cloudflare:workers";
// The generated index.js starts the wasm; the plain functions are exported from the bindings beside it.
import { calculate, explain } from "./build/index_bg.js";

export { default, RiggingAgent } from "./build/index.js";

/** Durable pipeline: calculate numbers, have Llama explain them, save to the crew's memory. */
export class RiggingWorkflow extends WorkflowEntrypoint {
  async run(event, step) {
    const { workspace, runId, profile, fromChat } = event.payload;
    const agent = this.env.RiggingAgent.get(this.env.RiggingAgent.idFromName(workspace));
    const tell = async (route, body) => {
      const response = await agent.fetch(`https://agent/internal/${route}`, { method: "POST", body: JSON.stringify(body) });
      if (!response.ok) throw new Error(`The crew did not accept ${route}: HTTP ${response.status}`);
    };

    try {
      const input = JSON.stringify(profile);
      const rec = await step.do("calculate", async () => JSON.parse(calculate(input)));
      await tell("progress", { runId, step: "Asking Llama 3.3 to explain the numbers" });

      let explanation;
      try {
        explanation = await step.do(
          "explain",
          { retries: { limit: 2, delay: "2 seconds", backoff: "exponential" }, timeout: "60 seconds" },
          async () => explain(this.env.AI, input, JSON.stringify(rec)),
        );
      } catch (error) {
        console.error("explain step failed", error);
        explanation = "The AI explanation is unavailable right now. The numbers above come from the rigging rules and are unaffected.";
      }

      await step.do("save", () => tell("save", { runId, profile, rec, explanation, fromChat }));
    } catch (error) {
      await tell("error", { runId, error: String(error) });
      throw error;
    }
  }
}
