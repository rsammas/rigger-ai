import { AgentWorkflow } from "agents/workflows";
import type { AgentWorkflowEvent, AgentWorkflowStep } from "agents/workflows";
import type { Profile } from "../shared/types";
import { recommend } from "../shared/rules";
import { explain } from "./llm";
import type { RiggingAgent } from "./agent";

export type RiggingParams = { runId: string; profile: Profile; fromChat: boolean };

/** Durable pipeline: calculate numbers, have Llama explain them, save to the crew's memory. */
export class RiggingWorkflow extends AgentWorkflow<RiggingAgent, RiggingParams> {
  async run(event: AgentWorkflowEvent<RiggingParams>, step: AgentWorkflowStep) {
    const { runId, profile, fromChat } = event.payload;

    const rec = await step.do("calculate", async () => recommend(profile));
    await this.reportProgress({ step: "Asking Llama 3.3 to explain the numbers" });

    let explanation: string;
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

    await step.do("save", async () => {
      await this.agent.saveResult(runId, profile, rec, explanation, fromChat);
    });
    await step.reportComplete();
  }
}
