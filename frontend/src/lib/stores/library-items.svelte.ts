import { SvelteSet } from "svelte/reactivity";

export class ItemStore {
	#selectedItems = new SvelteSet<number>();

	get items() {
		return [...this.#selectedItems];
	}

	get count() {
		return this.#selectedItems.size;
	}

	clear() {
		this.#selectedItems.clear();
	}

	has(id: number | null | undefined): boolean {
		return id != null && this.#selectedItems.has(id);
	}

	/** Select every id in `ids` (already-selected ones stay selected). */
	addMany(ids: readonly number[]) {
		for (const id of ids) this.#selectedItems.add(id);
	}

	/** Deselect every id in `ids`. */
	removeMany(ids: readonly number[]) {
		for (const id of ids) this.#selectedItems.delete(id);
	}

	toggle(id: number | null | undefined) {
		if (id == null) return;

		if (this.#selectedItems.has(id)) {
			this.#selectedItems.delete(id);
		} else {
			this.#selectedItems.add(id);
		}
	}
}
