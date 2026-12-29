import { z } from "zod";
import type { SourceId } from "./sources";

export const BOATS = ["1x", "2x", "4x", "2-", "4-", "4+", "8+"] as const;
export const BLADES = ["comp", "smoothie", "fat"] as const;
export const RIGGERS = ["wing-bow", "wing-stern", "side-mounted", "unknown"] as const;

export type Boat = (typeof BOATS)[number];
export const isScull = (boat: Boat) => boat.endsWith("x");

/** Accepts "6:45" or "6:45.3"; returns seconds, or null if unreadable or implausible. */
export function parseErg(text: string): number | null {
  const m = /^(\d{1,2}):([0-5]\d(?:\.\d+)?)$/.exec(text.trim());
  if (!m) return null;
  const seconds = Number(m[1]) * 60 + Number(m[2]);
  return seconds >= 320 && seconds <= 660 ? seconds : null;
}

/** One time (crew average) or a comma-separated list, one per seat. */
export function parseErgList(text: string): number[] | null {
  const parts = text.split(",").map((p) => p.trim()).filter(Boolean);
  if (parts.length === 0 || parts.length > 8) return null;
  const seconds = parts.map(parseErg);
  return seconds.every((s): s is number => s !== null) ? seconds : null;
}

const measure = (min: number, max: number) => z.number().min(min).max(max).optional();

export const currentSchema = z.object({
  spread: measure(70, 180), // sweep spread, or sculling span
  inboard: measure(70, 130),
  length: measure(250, 400),
  height: measure(10, 26),
  pitch: measure(0, 10),
});

export const profileSchema = z.object({
  crewName: z.string().trim().min(1).max(60),
  boat: z.enum(BOATS),
  sex: z.enum(["men", "women"]),
  age: z.enum(["junior", "open", "masters"]),
  weightClass: z.enum(["heavy", "light"]),
  level: z.enum(["club", "national", "international"]),
  shellMake: z.string().trim().max(60).default(""),
  shellModel: z.string().trim().max(60).default(""),
  hullMinKg: measure(40, 130),
  hullMaxKg: measure(40, 130),
  riggerType: z.enum(RIGGERS),
  blade: z.enum(BLADES),
  current: currentSchema.default({}),
  erg2k: z.string().max(120).refine((s) => parseErgList(s) !== null, {
    message: "Enter 2k times as m:ss (one crew average, or up to 8 separated by commas)",
  }),
  avgWeightKg: measure(35, 130),
  technique: z.enum(["novice", "developing", "solid", "advanced"]),
  load: z.enum(["heavy", "ok", "light"]),
  stroke: z.enum(["short", "ok", "long"]),
  fade: z.boolean(),
  conditions: z.enum(["neutral", "headwind", "tailwind"]),
  notes: z.string().max(500).default(""),
});

export type Profile = z.infer<typeof profileSchema>;

export type Setting = "spread" | "inboard" | "length" | "height" | "pitch";

export interface Adjustment {
  reason: string;
  effect: string;
  // "published direction": a source says which way to move; the size of the step is this app's choice.
  basis: "published" | "published direction" | "app assumption";
  sources?: SourceId[]; // absent on recommendations saved before sources were recorded
}

export interface Recommendation {
  targets: { spread: number; inboard: number; length: number; height: number; pitch: string };
  outboard: number;
  gearing: number; // outboard / inboard
  changes: { setting: Setting; current: number; target: number; delta: number }[];
  loadChangePct: number | null;
  crewWatts: number;
  referenceWatts: number;
  adjustments: Adjustment[];
  warnings: string[];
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
  boat: Boat;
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
