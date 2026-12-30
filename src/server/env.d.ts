import type { RiggingAgent } from "./agent";

declare global {
  interface Env {
    AI: Ai;
    RiggingAgent: DurableObjectNamespace<RiggingAgent>;
    RIGGING_WORKFLOW: Workflow;
    /** Optional override of the app-wide daily limit in agent.ts. */
    DAILY_AI_LIMIT?: string;
  }
  namespace Cloudflare {
    interface Env extends globalThis.Env {}
  }
}
