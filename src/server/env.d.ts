import type { RiggingAgent } from "./agent";

declare global {
  interface Env {
    AI: Ai;
    RiggingAgent: DurableObjectNamespace<RiggingAgent>;
    RIGGING_WORKFLOW: Workflow;
  }
  namespace Cloudflare {
    interface Env extends globalThis.Env {}
  }
}
