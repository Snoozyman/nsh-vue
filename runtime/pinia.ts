// nsh-vue's stores: Pinia's `defineStore` and `storeToRefs` on nsh-vue's
// refs. The `nsh-vue/pinia` module, which a .vue file's `"pinia"` reads;
// `nsh-vue` exports it too.

import { batch, untracked } from "nsh";
import { type ComputedRef, computed, isRef, reactive, readonly, type Ref, ref, toRaw, toRef, watch } from "./core";


/** A store's own refs, read and written as plain keys (Pinia unwraps them). */
type Unwrapped<S> = { [K in keyof S]: S[K] extends ComputedRef<infer V> | Ref<infer V> ? V : S[K] };

/** What every store has: its id, `$patch` and `$reset`. */
export interface StoreApi<Id extends string = string, State = Record<string, unknown>> {
  readonly $id: Id;
  /** Writes these keys (nested plain objects merged, arrays replaced), or runs `fn(store)`, as one change. */
  $patch(patch: DeepPartial<State> | ((store: any) => void)): void;
  /** Puts the state back as `state()` made it (an option store; a setup store has none to go back to). */
  $reset(): void;
}

type DeepPartial<T> = { [K in keyof T]?: T[K] extends readonly unknown[] ? T[K] : T[K] extends object ? DeepPartial<T[K]> : T[K] };

/** `useStore()`: the one store, made when `defineStore` ran. */
export type StoreDefinition<Id extends string, Store> = (() => Store) & { readonly $id: Id };

type Getters<S> = Record<string, ((state: Unwrapped<S>) => unknown) | (() => unknown)>;
type GetterValues<G> = { readonly [K in keyof G]: G[K] extends (...args: any[]) => infer R ? R : never };

/** The keys of a setup store that are state: its refs. */
type SetupState<S> = { [K in keyof S as S[K] extends ComputedRef ? never : S[K] extends Ref ? K : never]: Unwrapped<S>[K] };

const storeIds = new Set<string>();

/**
 * A Pinia-like store: `defineStore("cart", () => { const items = ref([]); ...; return { items, add } })`,
 * or with options `{ state, getters, actions }`. `useStore()` gives the one
 * store, whose refs read and write as keys (`cart.items`), as Pinia's do.
 *
 * The store is made now, when `defineStore` runs: at a module's top level,
 * as Pinia's stores are defined, its `computed`s and `watch`es belong to no
 * component and live as long as the app. (Made on first use, they would go
 * with the component that used it first.) So a store's setup that calls
 * another store's `useStore()` needs that one defined first.
 */
export function defineStore<Id extends string, S extends Record<string, unknown>>(
  id: Id,
  setup: () => S,
): StoreDefinition<Id, Unwrapped<S> & StoreApi<Id, SetupState<S>>>;
export function defineStore<
  Id extends string,
  S extends Record<string, unknown>,
  G extends Getters<S> = {},
  A extends Record<string, (...args: any[]) => any> = {},
>(
  id: Id,
  options: {
    state?: () => S;
    getters?: G & Getters<S> & ThisType<Unwrapped<S> & GetterValues<G> & StoreApi<Id, S>>;
    actions?: A & ThisType<Unwrapped<S> & GetterValues<G> & A & StoreApi<Id, S>>;
  },
): StoreDefinition<Id, Unwrapped<S> & GetterValues<G> & A & StoreApi<Id, S>>;
export function defineStore(id: string, source: any): StoreDefinition<string, any> {
  // A module run again (a reload in development) defines its stores again: the last one is used.
  if (storeIds.has(id)) console.warn(`defineStore: "${id}" is defined again; the store made now is used from here on`);
  storeIds.add(id);
  const store: any = untracked(() => (typeof source === "function" ? setupStore(id, source) : optionStore(id, source)));
  return Object.assign(() => store, { $id: id });
}

function setupStore(id: string, setup: () => Record<string, unknown>): object {
  const store: any = {};
  const own = setup();
  for (const key of Object.keys(own)) {
    const value = own[key];
    if (isRef(value)) {
      Object.defineProperty(store, key, {
        enumerable: true,
        get: () => value.value,
        set: (next) => {
          value.value = next;
        },
      });
    } else store[key] = value;
  }
  return withApi(store, id, () => {
    throw new Error(`$reset(): the store "${id}" is made by a setup function; write its own reset as an action`);
  });
}

function optionStore(
  id: string,
  options: { state?: () => object; getters?: Record<string, Function>; actions?: Record<string, Function> },
): object {
  const store: any = {};
  const state: any = reactive(options.state?.() ?? {});
  for (const key of Object.keys(state)) {
    Object.defineProperty(store, key, {
      enumerable: true,
      get: () => state[key],
      set: (next) => {
        state[key] = next;
      },
    });
  }
  for (const [key, getter] of Object.entries(options.getters ?? {})) {
    const value = computed(() => getter.call(store, store));
    Object.defineProperty(store, key, { enumerable: true, get: () => value.value });
  }
  for (const [key, action] of Object.entries(options.actions ?? {})) {
    store[key] = (...args: unknown[]) => action.apply(store, args);
  }
  return withApi(store, id, () => {
    const fresh: any = options.state?.() ?? {};
    batch(() => {
      for (const key of Object.keys(fresh)) state[key] = fresh[key];
    });
  });
}

function withApi(store: any, id: string, reset: () => void): object {
  Object.defineProperties(store, {
    $id: { value: id },
    $reset: { value: reset },
    $patch: {
      value: (patch: object | ((store: any) => void)) =>
        batch(() => (typeof patch === "function" ? patch(store) : merge(store, patch))),
    },
  });
  return store;
}

/** Writes `patch` into `target`: a plain object into the plain object there, anything else in its place. */
function merge(target: any, patch: any) {
  for (const key of Object.keys(patch)) {
    const next = patch[key];
    const here = target[key];
    if (isPlain(next) && isPlain(here)) merge(here, next);
    else target[key] = next;
  }
}

function isPlain(value: unknown): value is Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const proto = Object.getPrototypeOf(toRaw(value));
  return proto === Object.prototype || proto === null;
}

/**
 * Refs of a store's state and getters (not its actions), to take apart and
 * keep live: `const { items, total } = storeToRefs(cart)`.
 */
export function storeToRefs<S extends object>(
  store: S,
): { [K in keyof S as K extends `$${string}` ? never : S[K] extends (...args: any[]) => any ? never : K]: Ref<S[K]> } {
  const out: any = {};
  for (const key of Object.keys(store) as (keyof S & string)[]) {
    if (key.startsWith("$") || typeof (store as any)[key] === "function") continue;
    out[key] = toRef(store, key);
  }
  return out;
}
