import { Agent, callable, getAgentByName, type Connection } from "agents";
import { answer, initialState, parseProfile, readReport, type AgentState, type ChatMessage, type HistoryItem, type Profile, type Recommendation } from "./core";
import { SESSION_SECONDS } from "./auth";
import { hashPassword, randomHex, sameHash, sha256 } from "./password";

const MAX_MESSAGES = 40;
const MIN_GAP_MS = 1500;
const MAX_PER_HOUR = 60;
const MAX_WRONG_PASSWORDS = 10;
const LOCK_MS = 15 * 60 * 1000;
// Requests that may use Workers AI in one UTC day, across every workspace. DAILY_AI_LIMIT overrides it.
const DAILY_AI_LIMIT = 150;
// The one object that keeps that count. It is not a workspace id, so no browser can connect to it.
const BUDGET = "account-budget";
// Keeps the words the smoke test and the answer scoring look for, so neither mistakes it for the model.
export const OVER_LIMIT_EXPLANATION =
  "The AI explanation is unavailable: the app has reached today's limit for AI requests. The numbers come from the rigging rules and are unaffected. The limit resets at midnight UTC.";
const OVER_LIMIT_REPLY =
  "I could not reach the model: the app has reached today's limit for AI requests, which resets at midnight UTC. The form still gives rigging numbers.";
// Stands in for Workers AI once the limit is reached. Plain load and 2k reports are still read without it.
const NO_MODEL = {
  run: async () => {
    throw new Error("Daily AI limit reached");
  },
} as unknown as Ai;

type HistoryRow = { id: string; at: string; profile: string; rec: string };
type AccountRow = { salt: string; hash: string; workspace: string; wrong: number; locked_until: number };

/**
 * One Durable Object per crew workspace: state, chat memory and recommendation history. The same class also keeps
 * each account ("account:<name>") and the shared daily count. None of the methods for those are callable.
 */
export class RiggingAgent extends Agent<Env, AgentState> {
  initialState: AgentState = initialState();

  private calls: number[] = [];

  onStart() {
    this.sql`CREATE TABLE IF NOT EXISTS runs (id TEXT PRIMARY KEY, at TEXT NOT NULL, profile TEXT NOT NULL, rec TEXT NOT NULL, explanation TEXT NOT NULL)`;
    this.sql`CREATE TABLE IF NOT EXISTS budget (day TEXT PRIMARY KEY, used INTEGER NOT NULL)`;
    this.sql`CREATE TABLE IF NOT EXISTS owner (one INTEGER PRIMARY KEY CHECK (one = 1), username TEXT NOT NULL)`;
    this.sql`CREATE TABLE IF NOT EXISTS account (one INTEGER PRIMARY KEY CHECK (one = 1), salt TEXT NOT NULL,
      hash TEXT NOT NULL, workspace TEXT NOT NULL, wrong INTEGER NOT NULL DEFAULT 0, locked_until INTEGER NOT NULL DEFAULT 0)`;
    this.sql`CREATE TABLE IF NOT EXISTS sessions (hash TEXT PRIMARY KEY, expires INTEGER NOT NULL)`;
  }

  /** On a workspace: records whose it is. False if it is already someone else's. */
  claimFor(username: string): boolean {
    this.sql`INSERT OR IGNORE INTO owner (one, username) VALUES (1, ${username})`;
    return this.sql<{ username: string }>`SELECT username FROM owner`[0]?.username === username;
  }

  /** On a workspace: closes its sockets after a sign-out. */
  disconnectAll(): void {
    for (const connection of this.getConnections()) connection.close(4001, "Signed out");
  }

  hasAccount(): boolean {
    return this.sql`SELECT 1 FROM account`.length > 0;
  }

  /** Returns a new session's token, or null if the account exists. */
  async createAccount(password: string, workspace: string): Promise<string | null> {
    const salt = randomHex(16);
    const hash = await hashPassword(password, salt);
    const made = this.sql`INSERT INTO account (one, salt, hash, workspace) VALUES (1, ${salt}, ${hash}, ${workspace})
      ON CONFLICT(one) DO NOTHING RETURNING one`;
    return made.length ? this.startSession() : null;
  }

  async signIn(password: string): Promise<{ token: string; workspace: string } | "locked" | null> {
    const row = this.sql<AccountRow>`SELECT * FROM account`[0];
    if (!row) return null;
    const now = Date.now();
    if (row.locked_until > now) return "locked";
    // Counted before the slow hash, so attempts made at the same moment all count.
    const [{ wrong }] = this.sql<{ wrong: number }>`UPDATE account SET wrong = wrong + 1 RETURNING wrong` as [{ wrong: number }];
    if (wrong > MAX_WRONG_PASSWORDS) {
      this.sql`UPDATE account SET wrong = 0, locked_until = ${now + LOCK_MS}`;
      return "locked";
    }
    if (!sameHash(await hashPassword(password, row.salt), row.hash)) return null;
    this.sql`UPDATE account SET wrong = 0`;
    return { token: await this.startSession(), workspace: row.workspace };
  }

  private async startSession(): Promise<string> {
    const token = randomHex(32);
    this.sql`DELETE FROM sessions WHERE expires <= ${Date.now()}`;
    this.sql`INSERT INTO sessions (hash, expires) VALUES (${await sha256(token)}, ${Date.now() + SESSION_SECONDS * 1000})`;
    return token;
  }

  /** The account's workspace, if the token is one of its live sessions. */
  async checkSession(token: string): Promise<string | null> {
    const hash = await sha256(token);
    if (!this.sql`SELECT 1 FROM sessions WHERE hash = ${hash} AND expires > ${Date.now()}`.length) return null;
    return this.sql<AccountRow>`SELECT workspace FROM account`[0]?.workspace ?? null;
  }

  async endSession(token: string): Promise<void> {
    this.sql`DELETE FROM sessions WHERE hash = ${await sha256(token)}`;
  }

  // Browsers may read state but never write it; every change goes through a validated method.
  validateStateChange(_next: AgentState, source: Connection | "server") {
    if (source !== "server") throw new Error("State is read-only for clients");
  }

  /** Caps model spend per workspace. */
  private throttle() {
    const now = Date.now();
    this.calls = this.calls.filter((t) => now - t < 3_600_000);
    if (now - (this.calls.at(-1) ?? 0) < MIN_GAP_MS) throw new Error("Slow down a moment and try again.");
    if (this.calls.length >= MAX_PER_HOUR) throw new Error("Hourly limit reached for this crew.");
    this.calls.push(now);
  }

  /** Counts one request against the whole app's day. False once the day's limit is used up. */
  private async useModel(): Promise<boolean> {
    const budget = await getAgentByName(this.env.RiggingAgent, BUDGET);
    const set = Number(this.env.DAILY_AI_LIMIT || DAILY_AI_LIMIT);
    return budget.takeFromBudget(Number.isFinite(set) ? set : DAILY_AI_LIMIT);
  }

  /** Runs on the BUDGET object only. Not callable from a browser. */
  takeFromBudget(limit: number): boolean {
    if (limit < 1) return false;
    const day = new Date().toISOString().slice(0, 10);
    this.sql`DELETE FROM budget WHERE day != ${day}`;
    // No row comes back when the update is refused.
    const rows = this.sql`INSERT INTO budget (day, used) VALUES (${day}, 1)
      ON CONFLICT(day) DO UPDATE SET used = used + 1 WHERE used < ${limit} RETURNING used`;
    return rows.length > 0;
  }

  private say(message: ChatMessage) {
    if (this.state.messages.some((m) => m.id === message.id)) return;
    this.setState({ ...this.state, messages: [...this.state.messages, message].slice(-MAX_MESSAGES) });
  }

  @callable()
  async analyze(input: unknown) {
    const profile = parseProfile(input);
    this.throttle();
    await this.startRun(profile, false, await this.useModel());
  }

  private async startRun(profile: Profile, fromChat: boolean, useModel: boolean) {
    const runId = crypto.randomUUID();
    this.setState({ ...this.state, profile, status: "running", step: "Calculating", runId });
    try {
      await this.runWorkflow("RIGGING_WORKFLOW", { runId, profile, fromChat, useModel }, { id: runId });
    } catch (error) {
      this.setState({ ...this.state, status: "error", step: "Could not start the analysis. Try again." });
      throw error;
    }
  }

  /** Called by the workflow. Safe to retry; results from a superseded run are dropped. */
  async saveResult(runId: string, profile: Profile, rec: Recommendation, explanation: string, fromChat: boolean) {
    if (runId !== this.state.runId) return;
    this.sql`INSERT OR IGNORE INTO runs (id, at, profile, rec, explanation)
      VALUES (${runId}, ${new Date().toISOString()}, ${JSON.stringify(profile)}, ${JSON.stringify(rec)}, ${explanation})`;
    const history = this.sql<HistoryRow>`SELECT id, at, profile, rec FROM runs ORDER BY at DESC LIMIT 8`.map((row): HistoryItem => {
      const p = JSON.parse(row.profile) as Profile;
      const { targets } = JSON.parse(row.rec) as Recommendation;
      return { id: row.id, at: row.at, crewName: p.crewName, boat: p.boat, spread: targets.spread, inboard: targets.inboard, length: targets.length };
    });
    this.setState({ ...this.state, profile, recommendation: rec, explanation, history, status: "idle", step: "" });
    if (fromChat) {
      const t = rec.targets;
      this.say({
        id: runId,
        role: "assistant",
        text: `Updated: spread/span ${t.spread}, inboard ${t.inboard}, length ${t.length}, height ${t.height} cm.\n\n${explanation}`,
      });
    }
  }

  async onWorkflowProgress(_name: string, instanceId: string, progress: unknown) {
    if (instanceId !== this.state.runId || this.state.status !== "running") return;
    this.setState({ ...this.state, step: (progress as { step?: string }).step ?? this.state.step });
  }

  async onWorkflowError(_name: string, instanceId: string, error: string) {
    console.error("workflow failed", instanceId, error);
    if (instanceId !== this.state.runId) return;
    this.setState({ ...this.state, status: "error", step: "The analysis failed. Try again." });
  }

  @callable()
  async chat(input: unknown) {
    // The cut can fall inside an emoji, and half of one cannot be read back, so it is replaced.
    const text = typeof input === "string" ? input.trim().slice(0, 1000).toWellFormed() : "";
    if (!text) throw new Error("Type a message first.");
    this.throttle();
    const asked = crypto.randomUUID();
    this.say({ id: asked, role: "user", text });
    // False once the coach has cleared the chat, so an answer still on its way is dropped.
    const stillAsked = () => this.state.messages.some((m) => m.id === asked);
    const useModel = await this.useModel();
    const ai = useModel ? this.env.AI : NO_MODEL;

    if (this.state.profile) {
      const report = await readReport(ai, text, this.state);
      if (!stillAsked()) return;
      if (report.action === "rerun") {
        this.say({ id: crypto.randomUUID(), role: "assistant", text: report.note });
        await this.startRun(report.profile, true, useModel);
        return;
      }
      if (report.action === "reply") {
        this.say({ id: crypto.randomUUID(), role: "assistant", text: report.text });
        return;
      }
    }

    let reply = OVER_LIMIT_REPLY;
    if (useModel) {
      try {
        reply = await answer(ai, this.state);
      } catch (error) {
        console.error("chat failed", error);
        reply = "I could not reach the model just now. Try again in a moment.";
      }
    }
    if (!stillAsked()) return;
    this.say({ id: crypto.randomUUID(), role: "assistant", text: reply });
  }

  /** Clears the chat and keeps the crew. */
  @callable()
  async newChat() {
    this.setState({ ...this.state, messages: [] });
  }

  @callable()
  async reset() {
    this.sql`DELETE FROM runs`;
    this.setState(this.initialState);
  }
}
