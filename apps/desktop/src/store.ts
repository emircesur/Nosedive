/** Settings live in plain webview storage. Damaged entries fall back to a usable value. */
export function parsed<T>(raw: string | null | undefined, fallback: T): T {
  try {
    return (JSON.parse(raw ?? "") as T) ?? fallback;
  } catch {
    return fallback;
  }
}
export const MAX_RECIPES = 10;
export function recipeList(raw: string | null | undefined): string[] {
  const rows = parsed<unknown>(raw, []);
  if (!Array.isArray(rows)) return [];
  return [
    ...new Set(
      rows.filter((x): x is string => typeof x === "string" && !!x.trim()),
    ),
  ].slice(0, MAX_RECIPES);
}
export const bytes = (text: string) => new TextEncoder().encode(text).length;
