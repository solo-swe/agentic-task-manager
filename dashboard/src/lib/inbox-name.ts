/** An item's name: its key (`ATM-IN-3`), else its ID */
export function itemName(item: { id?: string; key?: string }): string {
  return item.key ?? item.id ?? '';
}
