// How an inbox item is named to people (ATM-831): with its project's key, `ATM-IN-3`, so it names one item across
// projects; its ID (`IN-3`) is what the routes take, and what an older atm gives alone.

/** An item's name: its key (`ATM-IN-3`), else its ID */
export function itemName(item: { id?: string; key?: string }): string {
  return item.key ?? item.id ?? '';
}
