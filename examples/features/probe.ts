import { ref } from "nsh-vue";

/** How many times a Probe component was set up. */
export const made = ref(0);

/** How many times a pane of `<component :is>` was set up. */
export const panes = ref(0);
export const seen = ref(0);

/** How many times `Updated` ran its `onUpdated` hook. */
export const updates = ref(0);

/** What the panes under `<KeepAlive>` heard: `onActivated` and `onDeactivated`, in order. */
export const activations = ref<string[]>([]);

/** What the Lifecycle card's hooks heard, in order. */
export const lifecycle = ref<string[]>([]);
