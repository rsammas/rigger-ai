// Scoring rules for Llama's answers. Plain code, so scoring costs nothing and is unit tested.

const numbers = (text) => (String(text).match(/\d+(?:\.\d+)?/g) ?? []).map(Number);

/**
 * Numbers in an answer that nothing gave the model. Values under 10 are ignored, because they are
 * mostly list numbers and step sizes; rigging measurements in cm are all 10 or more.
 */
export function inventedNumbers(answer, ...sources) {
  // Everyday rowing distances and "100%" are not rigging numbers.
  const known = new Set([100, 500, 1000, 2000]);
  for (const source of sources) {
    for (const n of numbers(typeof source === "string" ? source : JSON.stringify(source))) {
      known.add(n).add(Math.round(n));
    }
  }
  return [...new Set(numbers(answer))].filter((n) => n >= 10 && !known.has(n));
}

export const isFallback = (text) => /explanation is unavailable|could not reach the model/i.test(text ?? "");
export const wordCount = (text) => String(text).trim().split(/\s+/).filter(Boolean).length;

/** Passes when every "must" check passed and at least 80% of all checks did. */
export function score(results) {
  const passed = results.filter((r) => r.pass).length;
  const ok = results.length > 0 && passed / results.length >= 0.8 && results.every((r) => r.pass || !r.must);
  return { passed, total: results.length, ok };
}
