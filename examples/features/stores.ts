import { computed, ref, watch } from "nsh-vue";
import { defineStore } from "pinia";

/** A setup store: its refs are its state, its computeds its getters, its functions its actions. */
export const useCart = defineStore("cart", () => {
  const items = ref<string[]>([]);
  const count = computed(() => items.value.length);
  // A watch of the store's own: it lives as long as the app, not as its first user.
  const changes = ref(0);
  watch(items, () => changes.value++, { deep: true });
  function add(item: string) {
    items.value.push(item);
  }
  return { items, count, changes, add };
});

/** An option store. */
export const useCounter = defineStore("counter", {
  state: () => ({ n: 0, info: { by: "nobody" } }),
  getters: {
    double: (state) => state.n * 2,
    label(): string {
      return `${this.double} by ${this.info.by}`;
    },
  },
  actions: {
    inc(by = 1) {
      this.n += by;
    },
  },
});
