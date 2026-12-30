// Sign-up, sign-in and the session cookie. Each account is one instance of the agent class, holding the password
// hash, its sessions and which crew workspace is theirs. These routes sit under /agents/ so the Worker sees them
// without a change to wrangler.jsonc.
import { getAgentByName } from "agents";

export const WORKSPACE_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const USERNAME = /^[a-z0-9_-]{3,32}$/;
const SESSION = /(?:^|;\s*)session=([a-z0-9_-]{3,32})\.([0-9a-f]{64})(?:;|$)/;
export const SESSION_SECONDS = 30 * 24 * 60 * 60;

const account = (env: Env, username: string) => getAgentByName(env.RiggingAgent, `account:${username}`);

/** A browser says which page a request came from; only this app's own may use the cookie. */
export function sameOrigin(request: Request): boolean {
  const origin = request.headers.get("Origin");
  return origin === null || origin === new URL(request.url).origin;
}

/** Who the request's cookie belongs to, if the session is still good. */
export async function sessionOf(request: Request, env: Env) {
  const found = SESSION.exec(request.headers.get("Cookie") ?? "");
  if (!found) return null;
  const [, username, token] = found;
  const workspace = await (await account(env, username!)).checkSession(token!);
  return workspace ? { username: username!, token: token!, workspace } : null;
}

function cookie(request: Request, value: string, seconds: number): string {
  const secure = new URL(request.url).protocol === "https:" ? "; Secure" : "";
  return `session=${value}; Path=/; HttpOnly; SameSite=Strict; Max-Age=${seconds}${secure}`;
}

const refuse = (status: number, error: string) => Response.json({ error }, { status });

function signedIn(request: Request, username: string, token: string, workspace: string): Response {
  return Response.json(
    { username, workspace },
    { headers: { "Set-Cookie": cookie(request, `${username}.${token}`, SESSION_SECONDS), "Cache-Control": "no-store" } },
  );
}

/** Answers /agents/auth/*. */
export async function auth(request: Request, env: Env, action: string): Promise<Response> {
  if (!sameOrigin(request)) return refuse(403, "Not allowed from another site.");

  if (action === "me" && request.method === "GET") {
    const session = await sessionOf(request, env);
    return session ? Response.json({ username: session.username, workspace: session.workspace }) : refuse(401, "Not signed in.");
  }
  if (request.method !== "POST") return refuse(404, "Not found");

  if (action === "logout") {
    const session = await sessionOf(request, env);
    if (session) {
      await (await account(env, session.username)).endSession(session.token);
      // Every open socket to the crew is closed. One with a session that is still good connects again.
      await (await getAgentByName(env.RiggingAgent, session.workspace)).disconnectAll();
    }
    return new Response(null, { status: 204, headers: { "Set-Cookie": cookie(request, "", 0) } });
  }
  if (action !== "signup" && action !== "login") return refuse(404, "Not found");

  const body = (await request.json().catch(() => null)) as { username?: unknown; password?: unknown; claim?: unknown } | null;
  const username = typeof body?.username === "string" ? body.username.trim().toLowerCase() : "";
  const password = typeof body?.password === "string" ? body.password : "";
  if (!USERNAME.test(username)) return refuse(400, "Usernames are 3 to 32 letters, numbers, - or _.");
  if (password.length < 8 || password.length > 128) return refuse(400, "Passwords are 8 to 128 characters.");
  const mine = await account(env, username);

  if (action === "login") {
    const result = await mine.signIn(password);
    if (result === "locked") return refuse(429, "Too many wrong passwords. Try again in 15 minutes.");
    if (!result) return refuse(401, "Wrong username or password.");
    return signedIn(request, username, result.token, result.workspace);
  }

  const taken = "That username is taken.";
  if (await mine.hasAccount()) return refuse(409, taken);
  // The crew this browser used before there were accounts moves into the new one, unless someone already has it.
  let workspace = typeof body?.claim === "string" && WORKSPACE_ID.test(body.claim) ? body.claim : crypto.randomUUID();
  if (!(await (await getAgentByName(env.RiggingAgent, workspace)).claimFor(username))) workspace = crypto.randomUUID();
  const token = await mine.createAccount(password, workspace);
  return token ? signedIn(request, username, token, workspace) : refuse(409, taken);
}
