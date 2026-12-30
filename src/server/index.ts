import { routeAgentRequest } from "agents";

export { RiggingAgent } from "./agent";
export { RiggingWorkflow } from "./workflow";

const WORKSPACE_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

// Only unguessable workspace ids are accepted; the id is what keeps one coach's crews private.
const checkName = (_request: Request, lobby: { name: string }) =>
  WORKSPACE_ID.test(lobby.name) ? undefined : new Response("Not found", { status: 404 });

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const routed = await routeAgentRequest(request, env, {
      onBeforeConnect: checkName,
      onBeforeRequest: checkName,
    });
    return routed ?? new Response("Not found", { status: 404 });
  },
} satisfies ExportedHandler<Env>;
