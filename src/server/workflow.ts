import { AgentWorkflow } from "agents/workflows";
import type { AgentWorkflowEvent, AgentWorkflowStep } from "agents/workflows";
import { calculate, explain, type Profile } from "./core";
import { OVER_LIMIT_EXPLANATION, type RiggingAgent } from "./agent";

export type RiggingParams = { runId: string; profile: Profile; fromChat: boolean; useModel?: boolean };

/** Durable pipeline: calculate numbers, have Llama explain them, save to the crew's memory. */
export class RiggingWorkflow extends AgentWorkflow<RiggingAgent, RiggingParams> {
  async run(event: AgentWorkflowEvent<RiggingParams>, step: AgentWorkflowStep) {
    const { runId, profile, fromChat, useModel = true } = event.payload;

    const rec = await step.do("calculate", async () => calculate(profile));
    let explanation = OVER_LIMIT_EXPLANATION;
    if (useModel) {
      await this.reportProgress({ step: "Asking Llama 3.3 to explain the numbers" });
      try {
        explanation = await step.do(
          "explain",
          { retries: { limit: 2, delay: "2 seconds", backoff: "exponential" }, timeout: "60 seconds" },
          async () => explain(this.env.AI, profile, rec),
        );
      } catch (error) {
        console.error("explain step failed", error);
        explanation = "The AI explanation is unavailable right now. The numbers above come from the rigging rules and are unaffected.";
      }
    }

    await step.do("save", async () => {
      await this.agent.saveResult(runId, profile, rec, explanation, fromChat);
    });
    await step.reportComplete();
  }
}
