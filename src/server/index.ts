import { routeAgentRequest } from "agents";
import { auth, sameOrigin, sessionOf, WORKSPACE_ID } from "./auth";

export { RiggingAgent } from "./agent";
export { RiggingWorkflow } from "./workflow";

// A crew's object is reached only by the signed-in account that owns it. Account and budget objects have names
// that are not workspace ids, so no browser reaches them.
const checkAccess = (env: Env) => async (request: Request, lobby: { name: string }) => {
  if (!WORKSPACE_ID.test(lobby.name)) return new Response("Not found", { status: 404 });
  if (!sameOrigin(request)) return new Response("Forbidden", { status: 403 });
  const session = await sessionOf(request, env);
  if (session?.workspace !== lobby.name) return new Response("Sign in first", { status: 401 });
  return undefined;
};

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const path = new URL(request.url).pathname;
    // The SDK can also route to child objects under a workspace. The app has none, so those routes are closed.
    if (path.includes("/sub/") || request.headers.has("x-cf-agents-subagent-url")) return new Response("Not found", { status: 404 });
    if (path.startsWith("/agents/auth/")) return auth(request, env, path.slice("/agents/auth/".length));
    const routed = await routeAgentRequest(request, env, {
      onBeforeConnect: checkAccess(env),
      onBeforeRequest: checkAccess(env),
    });
    return routed ?? new Response("Not found", { status: 404 });
  },
} satisfies ExportedHandler<Env>;
