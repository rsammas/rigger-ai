import { Agent, callable, type Connection } from "agents";
import { answer, initialState, parseProfile, readReport, type AgentState, type ChatMessage, type HistoryItem, type Profile, type Recommendation } from "./core";

const MAX_MESSAGES = 40;
const MIN_GAP_MS = 1500;
const MAX_PER_HOUR = 60;

type HistoryRow = { id: string; at: string; profile: string; rec: string };

/** One Durable Object per crew workspace: state, chat memory and recommendation history. */
export class RiggingAgent extends Agent<Env, AgentState> {
  initialState: AgentState = initialState();

  private calls: number[] = [];

  onStart() {
    this.sql`CREATE TABLE IF NOT EXISTS runs (id TEXT PRIMARY KEY, at TEXT NOT NULL, profile TEXT NOT NULL, rec TEXT NOT NULL, explanation TEXT NOT NULL)`;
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

  private say(message: ChatMessage) {
    if (this.state.messages.some((m) => m.id === message.id)) return;
    this.setState({ ...this.state, messages: [...this.state.messages, message].slice(-MAX_MESSAGES) });
  }

  @callable()
  async analyze(input: unknown) {
    const profile = parseProfile(input);
    this.throttle();
    await this.startRun(profile, false);
  }

  private async startRun(profile: Profile, fromChat: boolean) {
    const runId = crypto.randomUUID();
    this.setState({ ...this.state, profile, status: "running", step: "Calculating", runId });
    try {
      await this.runWorkflow("RIGGING_WORKFLOW", { runId, profile, fromChat }, { id: runId });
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

    if (this.state.profile) {
      const report = await readReport(this.env.AI, text, this.state);
      if (!stillAsked()) return;
      if (report.action === "rerun") {
        this.say({ id: crypto.randomUUID(), role: "assistant", text: report.note });
        await this.startRun(report.profile, true);
        return;
      }
      if (report.action === "reply") {
        this.say({ id: crypto.randomUUID(), role: "assistant", text: report.text });
        return;
      }
    }

    let reply: string;
    try {
      reply = await answer(this.env.AI, this.state);
    } catch (error) {
      console.error("chat failed", error);
      reply = "I could not reach the model just now. Try again in a moment.";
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
