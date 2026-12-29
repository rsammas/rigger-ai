import type { RiggingAgent } from "./server/agent";
import type { Llm } from "./server/llm";

declare global {
  interface Env {
    AI: Llm;
    RiggingAgent: DurableObjectNamespace<RiggingAgent>;
    RIGGING_WORKFLOW: Workflow;
  }
  namespace Cloudflare {
    interface Env extends globalThis.Env {}
  }
}
