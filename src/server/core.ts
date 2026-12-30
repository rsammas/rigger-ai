// The Rust in lib.rs, typed for the agent and the Workflow. Values cross the boundary as JSON.
import * as rust from "./build/rules.js";
// Wrangler imports a .wasm file as a compiled module.
import wasm from "./build/rules_bg.wasm";

rust.initSync({ module: wasm });

// Half an emoji (saved by an earlier version, or sent by a script) is valid to JavaScript but not to Rust.
const json = (value: unknown) => JSON.stringify(value, (_key, v) => (typeof v === "string" ? v.toWellFormed() : v));

// Only the fields the TypeScript reads. The full shapes are in src/shared/types.rs.
export interface Profile {
  crewName: string;
  boat: string;
}

export interface Recommendation {
  targets: { spread: number; inboard: number; length: number; height: number };
}

export interface ChatMessage {
  id: string;
  role: "user" | "assistant";
  text: string;
}

export interface HistoryItem {
  id: string;
  at: string;
  crewName: string;
  boat: string;
  spread: number;
  inboard: number;
  length: number;
}

export interface AgentState {
  profile: Profile | null;
  recommendation: Recommendation | null;
  explanation: string | null;
  status: "idle" | "running" | "error";
  step: string;
  runId: string | null;
  messages: ChatMessage[];
  history: HistoryItem[];
}

export type Report = { action: "rerun"; profile: Profile; note: string } | { action: "reply"; text: string } | { action: "answer" };

export const initialState = (): AgentState => JSON.parse(rust.initial_state());

export const parseProfile = (input: unknown): Profile => JSON.parse(rust.parse_profile(json(input ?? null)));

export const calculate = (profile: Profile): Recommendation => JSON.parse(rust.calculate(json(profile)));

export const explain = (ai: Ai, profile: Profile, rec: Recommendation): Promise<string> =>
  rust.explain(ai, json(profile), json(rec));

export const answer = (ai: Ai, state: AgentState): Promise<string> => rust.answer(ai, json(state));

export const readReport = async (ai: Ai, message: string, state: AgentState): Promise<Report> =>
  JSON.parse(await rust.read_report(ai, message.toWellFormed(), json(state)));
