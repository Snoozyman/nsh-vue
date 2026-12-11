// nsh-vue's runtime: Vue's reactivity API on NSH's reactive graph, and the
// helpers the .vue compiler's TSX calls (the names starting with `__`).
//
// A ref is one NSH signal; `reactive` gives each key of an object its own
// signal, made the first time something reads it. Everything runs on NSH's
// graph, so a `.value` read in a template is an NSH binding, `computed` is
// NSH's, and effects are disposed with the component that made them.

import { batch, cleanup, type Component, computed as nshComputed, context, createMotion, effect, ErrorBoundary, host, type Motion, type MotionName, type MotionSpec, mount, Overlay, type Signal, signal, split, Storage, untracked } from "nsh";

// ---------------------------------------------------------------- refs ---

const IS_REF = "__v_isRef";
const RAW = Symbol("nsh-vue.raw");

/** A value that can change: read and write it as `.value`. */
export interface Ref<T = any> {
  value: T;
  readonly [IS_REF]: true;
}

/** A value derived from others: read it as `.value`. */
export interface ComputedRef<T = any> {
  readonly value: T;
  readonly [IS_REF]: true;
}

/** A value, a ref of it or a getter of it. */
export type MaybeRefOrGetter<T> = T | Ref<T> | ComputedRef<T> | (() => T);

class RefImpl<T> {
  readonly [IS_REF] = true as const;
  #signal: Signal<T>;
  #shallow: boolean;

  constructor(value: T, shallow: boolean) {
    this.#shallow = shallow;
    this.#signal = signal(shallow ? value : toReactive(value));
  }

  get value(): T {
    return this.#signal();
  }

  set value(value: T) {
    this.#signal.set(this.#shallow ? value : toReactive(value));
  }
}

/** A ref holding `value`. An object or array in it is made `reactive`. */
export function ref<T>(value: T): Ref<T>;
export function ref<T = any>(): Ref<T | undefined>;
export function ref(value?: unknown): Ref {
  return isRef(value) ? value : (new RefImpl(value, false) as Ref);
}

/** A ref that notifies only when `.value` is replaced, not when its contents change. */
export function shallowRef<T>(value: T): Ref<T>;
export function shallowRef<T = any>(): Ref<T | undefined>;
export function shallowRef(value?: unknown): Ref {
  return isRef(value) ? value : (new RefImpl(value, true) as Ref);
}

export function isRef<T>(value: Ref<T> | unknown): value is Ref<T> {
  return typeof value === "object" && value !== null && (value as any)[IS_REF] === true;
}

/** `ref.value` for a ref, the value itself otherwise. */
export function unref<T>(value: T | Ref<T> | ComputedRef<T>): T {
  return isRef(value) ? value.value : (value as T);
}

/** `unref`, and calls a getter. */
export function toValue<T>(source: MaybeRefOrGetter<T>): T {
  return typeof source === "function" ? (source as () => T)() : unref(source);
}

/** A ref of `object[key]`: reading and writing it reads and writes the key. */
export function toRef<T extends object, K extends keyof T>(object: T, key: K): Ref<T[K]> {
  const existing = object[key];
  if (isRef(existing)) return existing as Ref<T[K]>;
  return {
    [IS_REF]: true,
    get value() {
      return object[key];
    },
    set value(value: T[K]) {
      object[key] = value;
    },
  } as Ref<T[K]>;
}

/** A ref of each key of `object` (a `reactive` object or props). */
export function toRefs<T extends object>(object: T): { [K in keyof T]: Ref<T[K]> } {
  const out = {} as { [K in keyof T]: Ref<T[K]> };
  for (const key of Object.keys(object) as (keyof T)[]) out[key] = toRef(object, key);
  return out;
}

// ------------------------------------------------------------ reactive ---

/** The signals of a reactive object's keys, made when first read. */
const versions = new WeakMap<object, Map<PropertyKey, Signal<number>>>();
const proxies = new WeakMap<object, any>();
/** The key reading the set of keys (`Object.keys`, `for in`) depends on. */
const KEYS = Symbol("nsh-vue.keys");
const ARRAY_MUTATORS = new Set(["push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"]);
const ARRAY_SEARCHES = new Set(["includes", "indexOf", "lastIndexOf"]);

function version(target: object, key: PropertyKey): Signal<number> {
  let keys = versions.get(target);
  if (!keys) versions.set(target, (keys = new Map()));
  let s = keys.get(key);
  if (!s) keys.set(key, (s = signal(0)));
  return s;
}

function track(target: object, key: PropertyKey) {
  version(target, key)();
}

function trigger(target: object, key: PropertyKey) {
  // Only keys something read have a signal: nothing else can depend on it.
  versions.get(target)?.get(key)?.update((n) => n + 1);
}

/** The objects `markRaw` keeps from being made reactive. */
const raws = new WeakSet<object>();

/** Whether `reactive` wraps `value`: plain objects and arrays. */
function wraps(value: unknown): value is object {
  if (typeof value !== "object" || value === null || Object.isFrozen(value)) return false;
  if (raws.has(value)) return false;
  if (Array.isArray(value)) return true;
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

const handlers: ProxyHandler<any> = {
  get(target, key, receiver) {
    if (key === RAW) return target;
    if (Array.isArray(target) && typeof key === "string") {
      if (ARRAY_MUTATORS.has(key)) {
        // A mutation reads what it changes (`length`): run it untracked, so
        // an effect that pushes does not depend on the array it changes,
        // and in one batch, so readers see the array once it is done.
        const method = (Array.prototype as any)[key];
        return (...args: unknown[]) => untracked(() => batch(() => method.apply(receiver, args)));
      }
      if (ARRAY_SEARCHES.has(key)) {
        const method = (Array.prototype as any)[key];
        return (...args: unknown[]) => {
          track(target, "length");
          for (let i = 0; i < target.length; i++) track(target, String(i));
          return method.apply(target, args.map(toRaw));
        };
      }
    }
    track(target, key);
    const value = Reflect.get(target, key, receiver);
    return wraps(value) && !shallows.has(receiver) ? reactive(value) : value;
  },
  set(target, key, value, receiver) {
    value = toRaw(value);
    const array = Array.isArray(target);
    const had = Object.prototype.hasOwnProperty.call(target, key);
    const old = target[key];
    const length = array ? target.length : 0;
    const ok = Reflect.set(target, key, value, receiver);
    if (!had || !Object.is(old, value)) {
      batch(() => {
        trigger(target, key);
        if (!had) trigger(target, KEYS);
        if (array && target.length !== length) {
          trigger(target, "length");
          // Shortening an array removes the entries past its new end.
          for (let i = target.length; i < length; i++) trigger(target, String(i));
        }
      });
    }
    return ok;
  },
  deleteProperty(target, key) {
    const had = Object.prototype.hasOwnProperty.call(target, key);
    const ok = Reflect.deleteProperty(target, key);
    if (had && ok) {
      batch(() => {
        trigger(target, key);
        trigger(target, KEYS);
      });
    }
    return ok;
  },
  has(target, key) {
    track(target, key);
    return Reflect.has(target, key);
  },
  ownKeys(target) {
    track(target, Array.isArray(target) ? "length" : KEYS);
    return Reflect.ownKeys(target);
  },
};

/**
 * `object`, reactive: reading a key in a binding, `computed` or effect
 * follows it, and writing one updates them. Nested plain objects and arrays
 * are reactive when read. Other objects (`Map`, `Date`, class instances) are
 * left as they are.
 */
export function reactive<T extends object>(object: T): T {
  if (!wraps(object)) return object;
  if ((object as any)[RAW]) return object;
  let proxy = proxies.get(object);
  if (!proxy) proxies.set(object, (proxy = new Proxy(object, handlers)));
  return proxy;
}

export function isReactive(value: unknown): boolean {
  return typeof value === "object" && value !== null && !!(value as any)[RAW];
}

/** The `shallowReactive` proxies, whose nested objects stay as they are. */
const shallows = new WeakSet<object>();
const shallowProxies = new WeakMap<object, any>();

/** `reactive` for the top level only: its keys are followed, the objects in them are left as they are. */
export function shallowReactive<T extends object>(object: T): T {
  if (!wraps(object) || (object as any)[RAW]) return object;
  let proxy = shallowProxies.get(object);
  if (!proxy) {
    shallowProxies.set(object, (proxy = new Proxy(object, handlers)));
    shallows.add(proxy);
  }
  return proxy;
}

/** Keeps `object` from ever being made reactive (a big immutable list, a class from a library); returns it. */
export function markRaw<T extends object>(object: T): T {
  raws.add(object);
  return object;
}

/** `T` with every key readonly, nested objects too. */
export type DeepReadonly<T> = T extends (...args: any[]) => any
  ? T
  : T extends object
    ? { readonly [K in keyof T]: DeepReadonly<T[K]> }
    : T;

const READONLY = Symbol("nsh-vue.readonly");
const readonlies = new WeakMap<object, any>();

/**
 * A view of `object` that reads it (a reactive one tracked, nested objects
 * readonly too) and cannot write it: a write warns and changes nothing, as in
 * Vue. Give it to code that should only read what you change.
 */
export function readonly<T extends object>(object: T): DeepReadonly<T> {
  if ((object as any)[READONLY]) return object as DeepReadonly<T>;
  let proxy = readonlies.get(object);
  if (!proxy) {
    const refuse = (key: PropertyKey) => {
      console.warn(`readonly: "${String(key)}" is not written, the object is readonly`);
      return true;
    };
    readonlies.set(
      object,
      (proxy = new Proxy(object, {
        get(target, key, receiver) {
          if (key === READONLY) return true;
          if (key === RAW) return toRaw(target);
          // Through this view, so an array's `push` writes here, and is refused.
          const value = Reflect.get(target, key, receiver);
          return wraps(toRaw(value)) ? readonly(value as object) : value;
        },
        set: (_, key) => refuse(key),
        deleteProperty: (_, key) => refuse(key),
        defineProperty: (_, key) => refuse(key),
      })),
    );
  }
  return proxy;
}

/** Whether `value` is a `readonly` view. */
export function isReadonly(value: unknown): boolean {
  return typeof value === "object" && value !== null && !!(value as any)[READONLY];
}

/** The plain object behind a `reactive` one. */
export function toRaw<T>(value: T): T {
  const raw = typeof value === "object" && value !== null ? (value as any)[RAW] : undefined;
  return raw ?? value;
}

function toReactive<T>(value: T): T {
  return wraps(value) ? (reactive(value) as T) : value;
}

// -------------------------------------------------------------- derive ---

/** A value computed from refs and reactive objects, again when they change. */
export function computed<T>(getter: () => T): ComputedRef<T>;
export function computed<T>(options: { get: () => T; set: (value: T) => void }): Ref<T>;
export function computed<T>(source: (() => T) | { get: () => T; set: (value: T) => void }): Ref<T> {
  const get = typeof source === "function" ? source : source.get;
  const set = typeof source === "function" ? undefined : source.set;
  const value = nshComputed(() => get());
  return {
    [IS_REF]: true,
    get value() {
      return value();
    },
    set value(next: T) {
      if (!set) throw new Error("nsh-vue: this computed ref is read-only (pass { get, set } to write it)");
      set(next);
    },
  } as Ref<T>;
}

// --------------------------------------------------------------- watch ---

/** Stops a watcher. */
export type WatchStopHandle = () => void;
export type OnCleanup = (fn: () => void) => void;

/** Runs `fn` now, and again whenever what it read changes. */
export function watchEffect(fn: (onCleanup: OnCleanup) => void): WatchStopHandle {
  let stopped = false;
  effect(() => {
    if (!stopped) fn(cleanup);
  });
  return () => {
    stopped = true;
  };
}

export interface WatchOptions {
  /** Call `callback` at once, with the current value. */
  immediate?: boolean;
  /** Follow every nested key of the value. A reactive object is watched deeply anyway. */
  deep?: boolean;
  /** Stop after the first call. */
  once?: boolean;
}

type WatchSource<T = any> = Ref<T> | ComputedRef<T> | (() => T) | object;

/**
 * Calls `callback(value, oldValue)` when `source` changes: a ref, a getter,
 * a reactive object (watched deeply), or an array of them.
 */
export function watch<T = any>(
  source: WatchSource<T> | WatchSource[],
  callback: (value: T, oldValue: T | undefined, onCleanup: OnCleanup) => void,
  options: WatchOptions = {},
): WatchStopHandle {
  const read = (s: WatchSource): unknown =>
    isRef(s) ? s.value : typeof s === "function" ? (s as () => unknown)() : s;
  const deepSource = !Array.isArray(source) && !isRef(source) && typeof source === "object";
  const getter = Array.isArray(source) ? () => source.map(read) : () => read(source as WatchSource);
  const deep = options.deep || deepSource;
  let first = true;
  let stopped = false;
  let old: unknown;
  effect(() => {
    if (stopped) return;
    const value = getter();
    if (deep) traverse(value, new Set());
    untracked(() => {
      if (first) {
        first = false;
        if (!options.immediate) {
          old = value;
          return;
        }
      }
      callback(value as T, old as T | undefined, cleanup);
      old = value;
      if (options.once) stopped = true;
    });
  });
  return () => {
    stopped = true;
  };
}

/** Reads every nested key of `value`, so the effect reading it follows them. */
function traverse(value: unknown, seen: Set<unknown>) {
  if (typeof value !== "object" || value === null || seen.has(value)) return;
  seen.add(value);
  if (isRef(value)) return traverse(value.value, seen);
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) traverse(value[i], seen);
  } else {
    for (const key of Object.keys(value)) traverse((value as any)[key], seen);
  }
}

// -------------------------------------------------------------- stores ---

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

// ----------------------------------------------------------- lifecycle ---

/** Runs `fn` once the component's views are made. */
export function onMounted(fn: () => void) {
  effect(() => untracked(fn));
}

/** Runs `fn` when the component goes away: its `v-if` hides, its `v-for` row leaves, its page pops. */
export function onUnmounted(fn: () => void) {
  cleanup(fn);
}

/** The same as `onUnmounted`: NSH removes a component's views after its cleanups. */
export function onBeforeUnmount(fn: () => void) {
  cleanup(fn);
}

/**
 * A promise that resolves once the view shows what was just written. NSH
 * applies each write to the views at once, so it is the next microtask:
 * `await nextTick()` after opening a `v-if` finds its elements made.
 */
export function nextTick(): Promise<void>;
export function nextTick<R>(fn: () => R): Promise<Awaited<R>>;
export function nextTick(fn?: () => unknown): Promise<unknown> {
  const done = Promise.resolve();
  return fn ? done.then(fn) : done;
}

// --------------------------------------------- components: their setup ---

/** A key of `provide` and `inject` that carries the type of its value. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars
export interface InjectionKey<T> extends Symbol {}

type Provides = Record<PropertyKey, unknown>;

/** What the components above provide: each component's own on its parent's prototype chain. */
const Provided = context<Provides | null>(null);

/** The component whose setup runs: its props, what its ancestors provide, and what it provides. */
interface Frame {
  props: Record<string, any>;
  parent: Provides | null;
  own: Provides | null;
  /** Its attributes (`$attrs`), when the compiler gave them. */
  attrs?: Record<string, any>;
}

let frame: Frame | null = null;

/** Gives `value` to the components below this one, which `inject(key)` it. */
export function provide<T, K = InjectionKey<T> | string | number>(
  key: K,
  value: K extends InjectionKey<infer V> ? V : T,
): void {
  if (!frame) throw new Error("provide() is called in <script setup>, or in a function it calls");
  frame.own ??= Object.create(frame.parent) as Provides;
  frame.own[key as PropertyKey] = value;
}

/**
 * What the nearest component above provided for `key`, else `defaultValue`
 * (`defaultValue()` with `treatDefaultAsFactory`). A component that provides
 * `key` itself still reads its ancestors', as in Vue.
 */
export function inject<T>(key: InjectionKey<T> | string): T | undefined;
export function inject<T>(key: InjectionKey<T> | string, defaultValue: T, treatDefaultAsFactory?: false): T;
export function inject<T>(key: InjectionKey<T> | string, defaultValue: T | (() => T), treatDefaultAsFactory: true): T;
export function inject(key: unknown, defaultValue?: unknown, treatDefaultAsFactory = false): unknown {
  const provides = frame ? frame.parent : untracked(() => Provided());
  if (provides && (key as PropertyKey) in provides) return provides[key as PropertyKey];
  if (arguments.length < 2) return undefined;
  return treatDefaultAsFactory && typeof defaultValue === "function" ? defaultValue() : defaultValue;
}

/** Whether `inject` can run here: in a component's setup. */
export function hasInjectionContext(): boolean {
  return frame !== null;
}

/** A component's slots, as `$slots` gives them in its template. */
export type Slots = Readonly<Record<string, ((...args: any[]) => any) | undefined>>;

/**
 * The attributes the parent passed that this component does not declare as
 * props, slots, models or events, as `$attrs`: `class`, `style`, listeners
 * of other events, any other prop. Live: it reads the props as they change.
 */
export function useAttrs(): Record<string, any> {
  if (!frame) throw new Error("useAttrs() is called in <script setup>");
  if (!frame.attrs) throw new Error("useAttrs(): compile this component again with this nsh-vue");
  return frame.attrs;
}

/** The slots the parent passed this component, as `$slots`: call `useSlots()` in `<script setup>`. */
export function useSlots(): Slots {
  if (!frame) throw new Error("useSlots() is called in <script setup>");
  return __slots(frame.props);
}

// ----------------------------------------------- the compiler's helpers ---

/** The prop of the listener of `event`: `change` → `onChange`, `update:modelValue` → `onUpdateModelValue`. */
export function __handler(event: string): string {
  let out = "on";
  for (const part of event.split(/[-:]/)) {
    if (part) out += part[0].toUpperCase() + part.slice(1);
  }
  return out;
}

/** `emit` of `defineEmits`: calls the listener the parent passed as a prop. */
export function __emits(props: Record<string, any>) {
  return (event: string, ...args: unknown[]) => {
    (props as Record<PropertyKey, any>)[EMITTED]?.(event, args);
    const listener = props[__handler(event)];
    if (typeof listener === "function") listener(...args);
    else if (Array.isArray(listener)) for (const l of listener) l(...args);
  };
}

/** `withDefaults(defineProps(), defaults)`: each prop the parent leaves out is its default. */
export function __defaults<T extends object>(props: T, defaults: Record<string, unknown>): T {
  return new Proxy(props, {
    get(target, key, receiver) {
      const value = Reflect.get(target, key, receiver);
      return value === undefined && typeof key === "string" && key in defaults ? defaults[key] : value;
    },
  });
}

/**
 * `defineModel(name)`: a ref of the prop `name` that the parent binds with
 * `v-model`; writing it calls `onUpdate<Name>`. Without a `v-model` the
 * component keeps the value itself.
 */
export function __model<T>(props: Record<string, any>, name: string, options: { default?: T } = {}): Ref<T> {
  const local = signal<T>(untracked(() => props[name]) ?? (options.default as T));
  const listener = __handler(`update:${name}`);
  return {
    [IS_REF]: true,
    get value() {
      const passed = props[name];
      return passed !== undefined ? passed : local();
    },
    set value(value: T) {
      local.set(value);
      props[listener]?.(value);
    },
  } as Ref<T>;
}

/** What an event's modifiers ask of its handler (`@key-down.ctrl.enter.once`). */
export interface __ListenerModifiers {
  /** `.once`: the handler runs the first time only. */
  once?: boolean;
  /** `.stop`: stop the event at this view (touch events; NSH's presses stop at the view pressed anyway). */
  stop?: boolean;
  /** Key modifiers: the handler runs for these keys only (`KeyEvent.key`, `Delete` and `Backspace` for `.delete`). */
  keys?: string[];
  /** System modifiers that must be held: `control`, `alt`, `shift`, `platform`. */
  mods?: ("control" | "alt" | "shift" | "platform")[];
  /** `.exact`: no other system modifier may be held. */
  exact?: boolean;
}

/** The `.once` listeners that ran, by the element's listener function and their place in it. */
const fired = new WeakMap<object, Set<number>>();

/**
 * Runs one listener of an element with Vue's event modifiers (`@press.once`,
 * `@key-down.enter`, `@press.shift`), given the event's `args`. `owner` is
 * the element's listener function, which NSH reads once per element, so
 * `.once` is kept per element (each `v-for` row its own); `index` is the
 * listener's place among the element's listeners of that event.
 */
export function __fire(
  owner: object,
  index: number,
  handler: (...args: any[]) => unknown,
  m: __ListenerModifiers,
  args: unknown[],
): void {
  if (m.once && fired.get(owner)?.has(index)) return;
  const e = args[0] as any;
  if (m.keys && !m.keys.some((k) => keyMatches(e?.key, k))) return;
  if (m.mods || m.exact) {
    const held = e?.modifiers;
    if (!held) return;
    const wanted = m.mods ?? [];
    if (!wanted.every((k) => held[k])) return;
    if (m.exact && (["control", "alt", "shift", "platform"] as const).some((k) => held[k] && !wanted.includes(k))) return;
  }
  if (m.stop) e?.stopPropagation?.();
  if (m.once) {
    let ran = fired.get(owner);
    if (!ran) fired.set(owner, (ran = new Set()));
    ran.add(index);
  }
  handler(...args);
}

/** Whether `KeyEvent.key` is the key a modifier names (`Enter`, a letter in either case). */
function keyMatches(key: unknown, wanted: string): boolean {
  if (typeof key !== "string") return false;
  return key === wanted || (wanted.length === 1 && key.toLowerCase() === wanted.toLowerCase());
}

/**
 * `<component :is="current">`: the component `is` names, made with the other
 * props, and made again only when `is` changes (to another component, or to
 * nothing: `null`, `undefined`, `false`). Its props stay live.
 */
export function __Dynamic(props: { is: Component<any> | null | undefined | false; [prop: string]: any }): ReturnType<Component> {
  const [, rest] = split(props, ["is"]);
  return () => {
    const is = props.is;
    if (!is) return null;
    if (typeof is !== "function") {
      throw new Error(`nsh-vue: <component :is> takes a component, not ${JSON.stringify(is)}: import it and bind it, :is="Row"`);
    }
    return untracked(() => is(rest));
  };
}

/**
 * `<Teleport to="body">`: its children on NSH's layer above the page (an
 * `Overlay` without an anchor), outside the layout and clipping of the views
 * around it, while they stay the component's for context, events and
 * lifetime. `disabled`: in place, where the `<Teleport>` is.
 */
export function __Teleport(props: { disabled?: boolean; children?: ReturnType<Component> }): ReturnType<Component> {
  return () =>
    props.disabled
      ? props.children
      : untracked(() =>
          Overlay({
            get children() {
              return props.children;
            },
          }),
        );
}

/**
 * `.nsh-vue/mount.tsx`, the entry a test opens to show one component alone:
 * the component `host.params.component` names, with `host.params.props`.
 * Each event it emits is added to the JSON list in storage under `"nsh-vue:emitted"`, as
 * `{ event, args }`: the test reads `app.storage()`.
 */
export function __mountOne(components: Record<string, (props: any) => ReturnType<Component>>): void {
  const params = host.params as { component?: string; props?: Record<string, unknown> };
  const name = params.component;
  const component = name === undefined ? undefined : components[name];
  if (!component) {
    throw new Error(
      `mount.tsx shows the component \`host.params.component\` names (${JSON.stringify(name)}): one of ${Object.keys(components).join(", ")}`,
    );
  }
  const emitted: { event: string; args: unknown[] }[] = [];
  const props = {
    ...params.props,
    [EMITTED]: (event: string, args: unknown[]) => {
      emitted.push({ event, args });
      void Storage.setItem("nsh-vue:emitted", JSON.stringify(emitted));
    },
  };
  mount(() => component(props));
}

/** Where `__emits` tells the mount entry what the component emits, by its name as emitted. */
const EMITTED = Symbol("nsh-vue.emitted");

/** What `<Transition>`'s child gets: the motion it moves on, and whether it shows (`v-show`). */
export interface __TransitionRow {
  /** Which branch of the `v-if` chain this is, from 0. */
  readonly branch: number;
  /** The motion's `{ opacity, transform }`, which the child's own style takes last. */
  readonly style: Motion["style"];
  /** `v-show`: false once it has left, until it enters again. */
  shown(): boolean;
}

interface Row {
  branch: number;
  leaving: boolean;
  enter: boolean;
  motion?: Motion;
  shown: Signal<boolean>;
}

/**
 * `<Transition>`: its child enters with the motion `enter` (`fadeIn`) and
 * leaves with `leave` (`fadeOut`), NSH's motions, played natively. `when`
 * says which branch of the `v-if` chain shows (`null`: none). One leaving
 * stays, as it was, until its motion ends; if it is wanted back meanwhile it
 * enters again from there. `appear` plays `enter` on the first render too;
 * `mode: "out-in"` lets the next branch in once the last has left; `keep`
 * (`v-show`) keeps the child made and hides it once it has left.
 */
export function __Transition(props: {
  when: () => number | null;
  enter?: MotionName | MotionSpec;
  leave?: MotionName | MotionSpec;
  appear?: boolean;
  mode?: "out-in" | "in-out" | "default";
  keep?: boolean;
  onAfterLeave?: () => void;
  children: (row: __TransitionRow) => ReturnType<Component>;
}): ReturnType<Component> {
  let alive = true;
  cleanup(() => {
    alive = false;
  });
  const enter = () => props.enter ?? "fadeIn";
  const leave = () => props.leave ?? "fadeOut";
  const make = (branch: number, play: boolean, shown = true): Row => ({
    branch,
    leaving: false,
    enter: play,
    shown: signal(shown),
  });
  const first = untracked(props.when);
  const appear = !!untracked(() => props.appear);
  const rows = signal<Row[]>(
    props.keep ? [make(0, appear && first !== null, first !== null)] : first === null ? [] : [make(first, appear)],
  );
  const afterLeave = () => untracked(() => props.onAfterLeave?.());

  const goOut = (row: Row) => {
    row.leaving = true;
    if (!row.motion) return done(row);
    row.motion.play(untracked(leave)).then(({ finished }) => {
      // A motion played since (the row wanted back) ended this one.
      if (alive && row.leaving && finished) done(row);
    });
  };
  const done = (row: Row) => {
    row.leaving = false;
    if (props.keep) row.shown.set(false);
    else rows.set(untracked(rows).filter((r) => r !== row));
    afterLeave();
    if (!props.keep) sync();
  };
  const comeBack = (row: Row) => {
    row.leaving = false;
    row.shown.set(true);
    row.motion?.play(untracked(enter));
  };

  function sync() {
    const want = untracked(props.when);
    const list = untracked(rows);
    if (props.keep) {
      const row = list[0];
      if (want === null && row.shown() && !row.leaving) goOut(row);
      else if (want !== null && (row.leaving || !row.shown())) comeBack(row);
      return;
    }
    const active = list.find((r) => !r.leaving);
    if (active?.branch === want) return;
    if (active) goOut(active);
    if (want === null) return;
    const back = list.find((r) => r.leaving && r.branch === want);
    if (back) return comeBack(back);
    if (untracked(() => props.mode) === "out-in" && untracked(rows).some((r) => r.leaving)) return;
    rows.set([...untracked(rows), make(want, true)]);
  }

  let started = false;
  effect(() => {
    props.when();
    if (started) sync();
    started = true;
  });

  // A row left before it was made is gone at once (`goOut` without a motion).
  return Each({
    get of() {
      return rows();
    },
    children: (row) =>
      untracked(() => {
        const r = row();
        const motion = createMotion(r.enter ? { enter: enter() } : {});
        r.motion = motion;
        return props.children({ branch: r.branch, style: motion.style, shown: r.shown });
      }),
  });
}

/** A value under `v-once`: read once, untracked, so its binding never runs again. */
export function __once<T>(value: () => T): T {
  return untracked(value);
}

/**
 * The element of a `v-memo="[a, b]"`: `children` gets the dependencies as
 * one accessor that changes only when one of their values does (as Vue
 * compares them), which each value under it reads through `__memo`.
 */
export function __Memo(props: {
  deps: () => readonly unknown[];
  children: (memo: () => readonly unknown[]) => ReturnType<Component>;
}): ReturnType<Component> {
  const memo = nshComputed(() => props.deps(), { equals: sameItems });
  return untracked(() => props.children(memo));
}

function sameItems(a: readonly unknown[], b: readonly unknown[]): boolean {
  return a.length === b.length && a.every((v, i) => Object.is(v, b[i]));
}

/**
 * A value under `v-memo`: its binding follows the memo's dependencies alone,
 * and reads the value untracked, so it is read again only when one of them
 * changes.
 */
export function __memo<T>(memo: () => unknown, value: () => T): T {
  memo();
  return untracked(value);
}

/** A `v-for` pattern's default: `value`, or the default while it is `undefined` (`{ tags = [] }`). */
export function __fallback<T, D>(value: T, fallback: () => D): Exclude<T, undefined> | D {
  return value === undefined ? fallback() : (value as Exclude<T, undefined>);
}

/** A `v-for` pattern's object rest (`{ id, ...rest }`): the item without the keys taken before it. */
export function __omit<T extends object>(value: T, keys: string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(value)) if (!keys.includes(key)) out[key] = (value as any)[key];
  return out;
}

/** `ref` of a setup binding that may or may not be a ref, read in a template. */
export const __unref = unref;

/** `:class`: a string, an array or an object of class names (`{ active: on }`) to one string. */
export function __class(...parts: unknown[]): string {
  let out = "";
  const add = (part: unknown) => {
    if (!part) return;
    if (typeof part === "string") out += (out ? " " : "") + part;
    else if (Array.isArray(part)) part.forEach(add);
    else if (typeof part === "object") {
      for (const [name, on] of Object.entries(part)) if (on) add(name);
    }
  };
  parts.forEach(add);
  return out;
}

/**
 * The items `v-for` shows: an array, an iterable or a count (`n in 5` is 1
 * to 5). Reading every item makes the list follow each change of a
 * reactive array, and the copy is a new array for `Each` to compare.
 */
export function __list<T>(source: readonly T[] | Iterable<T> | number | null | undefined): T[] {
  if (source == null) return [];
  if (typeof source === "number") return Array.from({ length: source }, (_, i) => (i + 1) as T);
  if (Array.isArray(source)) {
    const out = new Array<T>(source.length);
    for (let i = 0; i < source.length; i++) out[i] = source[i];
    return out;
  }
  return Array.from(source as Iterable<T>);
}

/**
 * A `{{ }}` interpolation's text, as Vue's `toDisplayString` makes it:
 * nothing for `null` and `undefined`, a list or a plain object as indented
 * JSON (refs, maps and sets readable in it), anything else as `String` does.
 */
export function __str(value: unknown): string {
  if (value == null) return "";
  if (typeof value === "string") return value;
  if (isRef(value)) return __str(value.value);
  if (
    Array.isArray(value) ||
    value instanceof Map ||
    value instanceof Set ||
    (typeof value === "object" &&
      (value.toString === Object.prototype.toString || typeof value.toString !== "function"))
  ) {
    return JSON.stringify(value, displayReplacer, 2);
  }
  return String(value);
}

function displayReplacer(_key: string, value: unknown): unknown {
  if (isRef(value)) return value.value;
  if (value instanceof Map) {
    return { [`Map(${value.size})`]: Object.fromEntries([...value.entries()].map(([k, v]) => [`${String(k)} =>`, v])) };
  }
  if (value instanceof Set) return { [`Set(${value.size})`]: [...value.values()] };
  if (typeof value === "symbol") return String(value);
  return value;
}

/**
 * Runs a component's setup and template untracked, as Vue runs `setup()`:
 * the bindings the template makes track their own reads, but nothing the
 * setup reads ties the component to whatever binding called it.
 */
export function __setup<T>(fn: () => T): T {
  return untracked(fn);
}

/**
 * A component compiled since `provide` came: runs its setup as `__setup` does,
 * then its template, which `setup` returns as a function, under what the
 * setup provided. (`__setup` stays for components compiled before; a
 * runtime older than the compiler fails the build on this import.)
 */
export function __component<T>(props: Record<string, any>, setup: () => () => T): T {
  // Below an `onErrorCaptured`, what this component throws (its setup, its
  // template's bindings, its effects and listeners) goes to the hooks of the
  // components above it, as in Vue: NSH's `ErrorBoundary` around it.
  const catcher = untracked(() => Provided()?.[CATCHER]) as Catcher | undefined;
  if (!catcher) return made(props, setup);
  return ErrorBoundary({
    fallback: (error) => captured(catcher, error),
    get children() {
      return made(props, setup) as never;
    },
  }) as T;
}

/** The `onErrorCaptured` hooks of a component, and of those above it. */
interface Catcher {
  hooks: ((error: unknown, instance: null, info: string) => boolean | void)[];
  up: Catcher | undefined;
}

const CATCHER = Symbol("onErrorCaptured");

/** What a boundary passed up last, which the boundaries above pass up again untouched. */
let passing: { error: unknown } | null = null;

/**
 * What failed is gone: the hooks run, nearest first, until one returns
 * `false`; then nothing shows in its place. Else the error goes up, past
 * the boundaries above (their hooks ran), to the app.
 */
function captured(catcher: Catcher, error: unknown): null {
  if (passing && passing.error === error) throw error;
  for (let c: Catcher | undefined = catcher; c; c = c.up) {
    for (const hook of c.hooks) if (untracked(() => hook(error, null, "")) === false) return null;
  }
  const mark = (passing = { error });
  queueMicrotask(() => {
    if (passing === mark) passing = null;
  });
  throw error;
}

/**
 * Runs `hook` with what a component below this one throws: its setup, its
 * template's bindings, its effects and listeners. Returning `false` stops it
 * there (show what failed differently, with a ref the hook sets); else it
 * goes on to the hooks above, then to the app. `instance` is `null` and
 * `info` empty: nsh-vue has no component instances.
 */
export function onErrorCaptured(hook: (error: unknown, instance: null, info: string) => boolean | void): void {
  if (!frame) throw new Error("onErrorCaptured() is called in <script setup>");
  frame.own ??= Object.create(frame.parent) as Provides;
  const own = frame.own;
  if (!Object.prototype.hasOwnProperty.call(own, CATCHER)) {
    own[CATCHER] = { hooks: [], up: frame.parent?.[CATCHER] as Catcher | undefined } satisfies Catcher;
  }
  (own[CATCHER] as Catcher).hooks.push(hook);
}

function made<T>(props: Record<string, any>, setup: () => () => T): T {
  return untracked(() => {
    const outer = frame;
    const current: Frame = { props, parent: Provided(), own: null };
    frame = current;
    let render: () => T;
    try {
      render = setup();
    } finally {
      frame = outer;
    }
    const own = current.own;
    if (!own) return render();
    // What the setup provided reaches the template's components, and the
    // slot content the template shows, through NSH's context.
    return Provided.Provider({
      value: own,
      get children() {
        // The template's element: `T` is what the component returns.
        return render() as never;
      },
    }) as T;
  });
}

/**
 * `$slots`: each slot the parent passed, as a function that shows it (with
 * the scoped slot's props), `undefined` for one it did not. Asking whether
 * a slot is there does not make its content: `v-if="$slots.header"`.
 */
export function __slots(props: Record<string, any>): Slots {
  // A slot's prop: `children` for the default slot, else its name in
  // camelCase, as the compiler names it (`#card-header` is `cardHeader`).
  const prop = (key: string) =>
    key === "default" ? "children" : key.replace(/-(\w)/g, (_, c: string) => c.toUpperCase());
  return new Proxy({} as Slots, {
    get(_, key) {
      if (typeof key !== "string" || !(prop(key) in props)) return undefined;
      return (...args: unknown[]) => {
        const slot = props[prop(key)];
        return typeof slot === "function" && args.length > 0 ? slot(...args) : slot;
      };
    },
    has(_, key) {
      return typeof key === "string" && prop(key) in props;
    },
  });
}

/**
 * A component's attributes (`$attrs`): its props less those it declares
 * (`declared`), live. `null`: nsh-vue could not name its props (a type it
 * imports), and only `class` and `style` are attributes.
 */
export function __attrsOf(props: Record<string, any>, declared: string[] | null): Record<string, any> {
  const attrs = declared === null ? split(props, ["class", "style"])[0] : split(props, declared)[1];
  if (frame) frame.attrs = attrs;
  return attrs;
}
