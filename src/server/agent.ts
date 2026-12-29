import { Agent, callable, type Connection } from "agents";
import { profileSchema, type AgentState, type ChatMessage, type HistoryItem, type Profile, type Recommendation } from "../shared/types";
import { answer, extractChanges, repeatedLoad } from "./llm";

const MAX_MESSAGES = 40;
const MIN_GAP_MS = 1500;
const MAX_PER_HOUR = 60;

type HistoryRow = { id: string; at: string; profile: string; rec: string };

/** One Durable Object per crew workspace: state, chat memory and recommendation history. */
export class RiggingAgent extends Agent<Env, AgentState> {
  initialState: AgentState = {
    profile: null,
    recommendation: null,
    explanation: null,
    status: "idle",
    step: "",
    runId: null,
    messages: [],
    history: [],
  };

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
    const parsed = profileSchema.safeParse(input);
    if (!parsed.success) {
      throw new Error(parsed.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`).join("; "));
    }
    this.throttle();
    await this.startRun(parsed.data, false);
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
    const text = typeof input === "string" ? input.trim().slice(0, 1000) : "";
    if (!text) throw new Error("Type a message first.");
    this.throttle();
    this.say({ id: crypto.randomUUID(), role: "user", text });

    const { profile } = this.state;
    if (profile) {
      const changes = await extractChanges(this.env.AI, text, profile);
      if (Object.keys(changes).length) {
        const next = profileSchema.safeParse({ ...profile, ...changes, current: { ...profile.current, ...changes.current } });
        if (next.success) {
          const listed = Object.entries(changes).map(([k, v]) => `${k} = ${typeof v === "object" ? JSON.stringify(v) : v}`);
          this.say({ id: crypto.randomUUID(), role: "assistant", text: `Noted ${listed.join(", ")}. Recalculating.` });
          await this.startRun(next.data, true);
          return;
        }
      }
      // The same report again gives the same numbers, so ask for what has changed instead of guessing.
      const again = repeatedLoad(text, profile);
      const { recommendation } = this.state;
      if (!Object.keys(changes).length && again && recommendation) {
        const t = recommendation.targets;
        this.say({
          id: crypto.randomUUID(),
          role: "assistant",
          text: `Load is already recorded as ${again}, so the numbers stay at spread/span ${t.spread}, inboard ${t.inboard}, length ${t.length} cm. If you have made that change and it still feels ${again}, tell me what is on the boat now (spread or span, inboard and length) and I will work from those.`,
        });
        return;
      }
    }

    let reply: string;
    try {
      reply = await answer(this.env.AI, this.state.profile, this.state.recommendation, this.state.messages);
    } catch (error) {
      console.error("chat failed", error);
      reply = "I could not reach the model just now. Try again in a moment.";
    }
    this.say({ id: crypto.randomUUID(), role: "assistant", text: reply });
  }

  @callable()
  async reset() {
    this.sql`DELETE FROM runs`;
    this.setState(this.initialState);
  }
}
