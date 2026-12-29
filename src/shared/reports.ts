/**
 * What a chat message reports, decided in code. The model alone proved unreliable at this: it missed
 * plain reports and recorded a requested number as a measurement.
 */
import { parseErg } from "./types";

// A question, a hypothetical or a request says nothing about the crew or the boat.
const ASKS_FIRST =
  /^(?:please\s+)?(?:what|how|why|should|shall|would|could|can|will|does|did|ignore|pretend|suppose|imagine|tell|give|use|set|make|change|try|recommend)(?![\w'’])/i;
const ASKS_ANYWHERE = /\b(?:if|(?:we|i|you|they) should|should (?:we|i)|want(?:s|ed)? to|we want|i want|ignore|pretend|tell (?:us|me))\b/i;

/** Splits a message and keeps the sentences that state something. */
export function statements(message: string): { text: string; all: boolean } {
  const parts = message
    .split(/(?<=[.!?])\s+|[;\n]+|\s+[-–—]\s+|,\s*(?=(?:what|how|why|should|can|could|would)\b)/i)
    .map((p) => p.trim())
    .filter(Boolean);
  const kept = parts.filter((p) => !p.endsWith("?") && !ASKS_FIRST.test(p) && !ASKS_ANYWHERE.test(p));
  return { text: kept.join(" "), all: kept.length === parts.length };
}

const QUALIFIERS = "(?:(?:still|too|very|really|a bit|a little|quite|pretty|rather|so)\\s+)*";
const NOT_ABOUT_LOAD = "(?!\\s+(?:rain|wind|breeze|chop|headwind|tailwind|crew|weights?|shell|hull|outside|out)\\b)";
const LOAD = new RegExp(
  `(?:\\b(?:load|gearing|it)\\s+(?:still\\s+)?(?:felt|feels|feeling|is|was)\\s+` +
    `|\\b(?:load|it)(?:'s|’s)\\s+|^load\\s+` +
  `|\\b(?:boat|blades?|oars?)\\s+(?:still\\s+)?(?:felt|feels)\\s+` +
    `|^(?:still|too|felt|feels)\\s+)` +
    `${QUALIFIERS}(heavy|light)\\b${NOT_ABOUT_LOAD}`,
  "i",
);
// Old news or a denial: leave these to the model.
const NOT_NOW = /\b(?:not|no longer|never|used to|last (?:week|month|season|time|year)|yesterday)\b|n['’]t\b/i;

/** The plain reports that code can read without a model. `text` is the output of `statements`. */
export function plainReport(text: string): { load?: "heavy" | "light"; erg2k?: string } {
  const out: { load?: "heavy" | "light"; erg2k?: string } = {};

  const loads = new Set<string>();
  for (const clause of text.split(/(?<=[.!])\s+|,|\bbut\b|\band\b/i)) {
    const found = NOT_NOW.test(clause) ? null : LOAD.exec(clause.trim());
    if (found) loads.add(found[1]!.toLowerCase());
  }
  if (loads.size === 1) out.load = [...loads][0] as "heavy" | "light";

  // One new 2k time. Targets and comparisons between two times are left to the model.
  const times = text.match(/\b\d{1,2}:[0-5]\d(?:\.\d+)?\b/g) ?? [];
  if (/\b(?:2k|2000\s?m|erg)/i.test(text) && !/\b(?:goal|target|aim|hope)/i.test(text) && !NOT_NOW.test(text)) {
    if (times.length === 1 && parseErg(times[0]!) !== null) out.erg2k = times[0]!;
  }
  return out;
}
