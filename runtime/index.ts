// nsh-vue's runtime: Vue's reactivity API on NSH's reactive graph, and the
// helpers the .vue compiler's TSX calls (the names starting with `__`).
//
// A ref is one NSH signal; `reactive` gives each key of an object its own
// signal, made the first time something reads it. Everything runs on NSH's
// graph, so a `.value` read in a template is an NSH binding, `computed` is
// NSH's, and effects are disposed with the component that made them.

import { batch, cleanup, type Component, computed as nshComputed, context, createMotion, effect, ErrorBoundary, host, LayoutAnimation, type LayoutAnimationConfig, type Motion, type MotionName, type MotionSpec, mount, Overlay, reduceMotion, type Signal, signal, split, Storage, untracked, UrlScheme, View } from "nsh";
import { createNavStack, Link, NavStack, type NavStackState, TextView } from "nsh/base";

// ---------------------------------------------------------------- refs ---

const IS_REF = "__v_isRef";
/** Read on a ref: whether it is a `shallowRef`. */
const SHALLOW = Symbol("shallow");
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
  /** Moved by `triggerRef`, which its readers read too. */
  #forced = signal(0);

  get [SHALLOW](): boolean {
    return this.#shallow;
  }

  constructor(value: T, shallow: boolean) {
    this.#shallow = shallow;
    this.#signal = signal(shallow ? value : toReactive(value));
  }

  get value(): T {
    this.#forced();
    return this.#signal();
  }

  trigger(): void {
    this.#forced.update((n) => n + 1);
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

/**
 * The element of the template's `ref="key"`, once it is made (`null` before):
 * the node NSH gives a ref (`input.value?.focus()`). In a `v-for` row, the
 * rows' elements, in an array. The compiler ties the key to this ref.
 */
export function useTemplateRef<T = any>(_key: string): Ref<T | null> {
  return shallowRef<T | null>(null);
}

/** `ref` on an element of a `v-for` row: the rows' elements, in an array, each taken out with its row. */
export function __refInFor(target: Ref<unknown>, el: unknown): void {
  const list = Array.isArray(target.value) ? (target.value as unknown[]) : [];
  target.value = [...list, el];
  cleanup(() => {
    const now = target.value;
    if (Array.isArray(now)) target.value = now.filter((x) => x !== el);
  });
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
/** What `watch` and `watchEffect` return, as in Vue 3.5: call it (or `stop`) to stop, `pause` and `resume` to hold its runs. */
export interface WatchHandle extends WatchStopHandle {
  stop: () => void;
  /** Holds the watcher: changes meanwhile run it once, on `resume`. */
  pause: () => void;
  resume: () => void;
}
export type OnCleanup = (fn: () => void) => void;

/**
 * When the watcher runs: accepted for Vue's sake, and the same in each
 * case. NSH runs effects once the change that started them is done (a
 * batch, a handler) and the views show it, which is Vue's `"post"`.
 */
export interface WatchEffectOptions {
  flush?: "pre" | "post" | "sync";
}

/** The cleanup function of the watcher running now (its callback, or `watchEffect`'s function). */
let activeWatcher: OnCleanup | undefined;

/**
 * Runs `fn` before the watcher running now runs again or stops, as Vue
 * 3.5's: call it in a `watch` callback or a `watchEffect`, before any
 * `await`.
 */
export function onWatcherCleanup(fn: () => void, failSilently = false): void {
  if (activeWatcher) activeWatcher(fn);
  else if (!failSilently) console.warn("onWatcherCleanup() is called outside a watcher, or after an await in one: it does nothing");
}

/**
 * One watcher's runs: `run` is called in an effect each time what it read
 * changed (`resumed` when it is `resume` that runs it), with the cleanup
 * functions of the run before called first. A paused watcher reads only
 * its resume signal, and runs once on `resume` if anything changed.
 */
function watcher(run: (onCleanup: OnCleanup, resumed: boolean) => void): WatchHandle {
  let stopped = false;
  let paused = false;
  let pending = false;
  const resumes = signal(0);
  const cleanups: (() => void)[] = [];
  const runCleanups = () => {
    for (const fn of cleanups.splice(0)) fn();
  };
  const onCleanup: OnCleanup = (fn) => {
    cleanups.push(fn);
  };
  owned(() => effect(() => {
    resumes();
    if (stopped) return;
    if (paused) {
      pending = true;
      return;
    }
    const resumed = pending;
    pending = false;
    runCleanups();
    cleanup(runCleanups);
    const outer = activeWatcher;
    activeWatcher = onCleanup;
    try {
      run(onCleanup, resumed);
    } finally {
      activeWatcher = outer;
    }
  }));
  const stop = () => {
    stopped = true;
    runCleanups();
  };
  inScope(stop);
  return Object.assign(() => stop(), {
    stop,
    pause: () => {
      paused = true;
    },
    resume: () => {
      if (!paused) return;
      paused = false;
      if (pending) resumes.update((n) => n + 1);
    },
  });
}

/** Runs `fn` now, and again whenever what it read changes. */
export function watchEffect(fn: (onCleanup: OnCleanup) => void, _options?: WatchEffectOptions): WatchHandle {
  return watcher((onCleanup) => fn(onCleanup));
}

/**
 * The same as `watchEffect`: NSH runs effects once the views show what
 * changed, which is when Vue's `flush: "post"` runs them.
 */
export function watchPostEffect(fn: (onCleanup: OnCleanup) => void): WatchHandle {
  return watchEffect(fn);
}

/**
 * `watchEffect`, as near Vue's `flush: "sync"` as NSH goes: NSH runs every
 * effect once the change that started it is done (a batch, a handler), not
 * inside the write itself.
 */
export function watchSyncEffect(fn: (onCleanup: OnCleanup) => void): WatchHandle {
  return watchEffect(fn);
}

// -------------------------------------------------------- effect scope ---

/** The scope `effectScope().run` runs in: what its watchers and `onScopeDispose` join. */
let activeScope: EffectScope | undefined;

/** Adds a watcher's stop to the active scope, if any; returns it. */
function inScope(stop: () => void): () => void {
  activeScope?.stops.push(stop);
  return stop;
}

/**
 * Watchers (`watch`, `watchEffect`) made in `run`, and the `onScopeDispose`
 * callbacks, stopped together by `stop()`. A stopped watcher no longer runs.
 * A scope made in another (`detached` false) stops with it.
 */
export class EffectScope {
  stops: (() => void)[] = [];
  #active = true;
  readonly parent: EffectScope | undefined;

  constructor(detached = false) {
    this.parent = detached ? undefined : activeScope;
    this.parent?.stops.push(() => this.stop());
  }

  get active(): boolean {
    return this.#active;
  }

  run<T>(fn: () => T): T | undefined {
    if (!this.#active) return undefined;
    const outer = activeScope;
    activeScope = this;
    try {
      return fn();
    } finally {
      activeScope = outer;
    }
  }

  stop(): void {
    if (!this.#active) return;
    this.#active = false;
    const stops = this.stops;
    this.stops = [];
    for (const stop of stops) stop();
  }
}

export function effectScope(detached = false): EffectScope {
  return new EffectScope(detached);
}

/** The scope `effectScope().run` runs in now, if any. */
export function getCurrentScope(): EffectScope | undefined {
  return activeScope;
}

/** Runs `fn` when the active scope stops; in a component's setup, outside a scope, when the component goes away. */
export function onScopeDispose(fn: () => void): void {
  if (activeScope) activeScope.stops.push(fn);
  else owned(() => cleanup(fn));
}

// ------------------------------------------------------- more refs ---

/**
 * A ref whose reads and writes `factory` decides: it gets `track` (call it
 * where the ref is read) and `trigger` (where its readers should run again),
 * and returns `{ get, set }`, as in Vue (a debounced ref).
 */
export function customRef<T>(factory: (track: () => void, trigger: () => void) => { get: () => T; set: (value: T) => void }): Ref<T> {
  const tick = signal(0);
  const { get, set } = factory(
    () => void tick(),
    () => tick.update((n) => n + 1),
  );
  return {
    [IS_REF]: true,
    get value() {
      return get();
    },
    set value(value: T) {
      set(value);
    },
  } as Ref<T>;
}

/** Runs what reads `ref` again, as if its value were replaced: after changing what a `shallowRef` holds. */
export function triggerRef(ref: Ref): void {
  if (ref instanceof RefImpl) ref.trigger();
}

const shallowReadonlies = new WeakMap<object, any>();

/** A view of `object` whose own keys cannot be written; the objects in them stay as they are. */
export function shallowReadonly<T extends object>(object: T): Readonly<T> {
  let proxy = shallowReadonlies.get(object);
  if (!proxy) {
    const refuse = (key: PropertyKey) => {
      console.warn(`shallowReadonly: "${String(key)}" is not written, the object is readonly`);
      return true;
    };
    shallowReadonlies.set(
      object,
      (proxy = new Proxy(object, {
        get(target, key, receiver) {
          if (key === READONLY) return true;
          if (key === SHALLOW) return true;
          if (key === RAW) return toRaw(target);
          return Reflect.get(target, key, receiver);
        },
        set: (_, key) => refuse(key),
        deleteProperty: (_, key) => refuse(key),
        defineProperty: (_, key) => refuse(key),
      })),
    );
  }
  return proxy;
}

/** Whether `value` is a `reactive` or `readonly` view. */
export function isProxy(value: unknown): boolean {
  return isReactive(value) || isReadonly(value);
}

/** Whether `value` is a `shallowRef`, `shallowReactive` or `shallowReadonly`. */
export function isShallow(value: unknown): boolean {
  if (typeof value !== "object" || value === null) return false;
  return shallows.has(value) || !!(value as any)[SHALLOW];
}

/**
 * A view of `object` whose refs read and write as plain keys (`state.count`
 * for a ref `count`), as Vue's `proxyRefs`, and as a template reads a
 * script's refs. A reactive object is returned as it is: it unwraps already.
 */
export function proxyRefs<T extends object>(object: T): ShallowUnwrapRef<T> {
  if (isReactive(object)) return object as ShallowUnwrapRef<T>;
  return new Proxy(object, {
    get: (target, key, receiver) => unref(Reflect.get(target, key, receiver)),
    set(target, key, value, receiver) {
      const current = Reflect.get(target, key, receiver);
      if (isRef(current) && !isRef(value)) {
        current.value = value;
        return true;
      }
      return Reflect.set(target, key, value, receiver);
    },
  }) as ShallowUnwrapRef<T>;
}

/** A value or a ref of it. */
export type MaybeRef<T = any> = T | Ref<T>;
/** A `shallowRef`. */
export type ShallowRef<T = any> = Ref<T>;
/** A `computed` with a setter. */
export type WritableComputedRef<T = any> = Ref<T>;
/** The value a ref holds, or the type itself. */
export type UnwrapRef<T> = T extends Ref<infer V> | ComputedRef<infer V> ? V : T;
/** An object's keys, each unwrapped one level (`proxyRefs`). */
export type ShallowUnwrapRef<T> = { [K in keyof T]: UnwrapRef<T[K]> };
/** `toRefs(object)`: a ref for each key. */
export type ToRefs<T> = { [K in keyof T]: Ref<T[K]> };
/** `reactive(object)`. */
export type Reactive<T> = T;
/** A runtime prop declaration's type, as in Vue: `{ items: Array as PropType<Item[]> }`. */
export type PropType<T> = (new (...args: any[]) => T & {}) | (() => T) | ((new (...args: any[]) => T & {}) | (() => T))[];
/** A component: a `.vue` file's default export. */
export type { Component };

let ids = 0;

/** An id unique in the app, for linking views (`accessibilityLabelledBy`), as Vue's `useId`. */
export function useId(): string {
  return `v-${ids++}`;
}

export interface WatchOptions extends WatchEffectOptions {
  /** Call `callback` at once, with the current value. */
  immediate?: boolean;
  /**
   * Follow the nested keys of the value: every one (`true`), or that many
   * levels down (a number). A reactive object is watched deeply unless
   * this is `false`, which follows its own keys only.
   */
  deep?: boolean | number;
  /** Stop after the first call. */
  once?: boolean;
}

/** What `watch` follows: a ref, a getter or a reactive object. */
export type WatchSource<T = any> = Ref<T> | ComputedRef<T> | (() => T) | object;
/** What `watch` calls: the new value, the one before, and the cleanup of this call. */
export type WatchCallback<V = any, OV = any> = (value: V, oldValue: OV, onCleanup: OnCleanup) => void;

/**
 * Calls `callback(value, oldValue)` when `source` changes: a ref, a getter,
 * a reactive object (watched deeply), or an array of them.
 */
export function watch<T = any>(
  source: WatchSource<T> | WatchSource[],
  callback: (value: T, oldValue: T | undefined, onCleanup: OnCleanup) => void,
  options: WatchOptions = {},
): WatchHandle {
  const read = (s: WatchSource): unknown =>
    isRef(s) ? s.value : typeof s === "function" ? (s as () => unknown)() : s;
  const deepSource = !Array.isArray(source) && !isRef(source) && typeof source === "object";
  const getter = Array.isArray(source) ? () => source.map(read) : () => read(source as WatchSource);
  const depth =
    options.deep === true ? Infinity
    : typeof options.deep === "number" ? options.deep
    : deepSource ? (options.deep === false ? 1 : Infinity)
    : 0;
  let first = true;
  let old: unknown;
  const changed = (value: unknown) =>
    depth > 0 ||
    (Array.isArray(source) && Array.isArray(value) && Array.isArray(old)
      ? value.some((v, i) => !Object.is(v, (old as unknown[])[i]))
      : !Object.is(value, old));
  let done = false;
  let handle: WatchHandle | undefined = undefined;
  handle = watcher((onCleanup, resumed) => {
    const value = getter();
    if (depth > 0) traverse(value, new Set(), depth);
    untracked(() => {
      if (first) {
        first = false;
        if (!options.immediate) {
          old = value;
          return;
        }
      } else if (resumed && !changed(value)) {
        return;
      }
      callback(value as T, old as T | undefined, onCleanup);
      old = value;
      if (options.once) {
        done = true;
        handle?.stop();
      }
    });
  });
  if (done) handle.stop();
  return handle;
}

/** Reads the nested keys of `value`, `depth` levels down, so the effect reading it follows them. */
function traverse(value: unknown, seen: Set<unknown>, depth: number) {
  if (depth <= 0 || typeof value !== "object" || value === null || seen.has(value)) return;
  seen.add(value);
  if (isRef(value)) return traverse(value.value, seen, depth);
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) traverse(value[i], seen, depth - 1);
  } else {
    for (const key of Object.keys(value)) traverse((value as any)[key], seen, depth - 1);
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
  owned(() => effect(() => untracked(fn)));
}

/** Runs `fn` when the component goes away: its `v-if` hides, its `v-for` row leaves, its page pops. */
export function onUnmounted(fn: () => void) {
  owned(() => cleanup(fn));
}

/** The same as `onUnmounted`: NSH removes a component's views after its cleanups. */
export function onBeforeUnmount(fn: () => void) {
  owned(() => cleanup(fn));
}

/** A component's `onUpdated` hooks, and whether its template has shown a change since they last ran. */
export interface __Updates {
  hooks: (() => void)[];
  /** `onBeforeUpdate`'s, run as the first change of a turn reaches the template. */
  before: (() => void)[];
  /** Its views are made: what its template reads again from now on is an update. */
  live: boolean;
  queued: boolean;
  /** Its hooks are running: an update now is one they made. */
  running: boolean;
  /** How many times in a row the hooks updated the template again. */
  chain: number;
}

/**
 * Runs `fn` after the component's template shows a change: a value it reads
 * changed, a `v-if` switched branch, a `v-for` gained or lost a row. NSH
 * updates each value where it shows, so there is no re-render; the changes
 * of one turn run `fn` once, a microtask later, when the views show them
 * (as `nextTick` waits for). Not on the first render: that is `onMounted`.
 */
export function onUpdated(fn: () => void) {
  const updates = frame?.updates;
  if (!updates) {
    throw new Error(
      "nsh-vue: onUpdated() runs in the <script setup> of a .vue file that imports it: nsh-vue watches the template of a component whose script imports onUpdated, so a composable that calls it needs its component to import it too",
    );
  }
  updates.hooks.push(fn);
}

/**
 * Runs `fn` as a change reaches the component's template, before the views
 * show it: once per turn, with the state already changed, as in Vue. As
 * `onUpdated`, it needs the component's own script to import it.
 */
export function onBeforeUpdate(fn: () => void) {
  const updates = frame?.updates;
  if (!updates) {
    throw new Error(
      "nsh-vue: onBeforeUpdate() runs in the <script setup> of a .vue file that imports it: nsh-vue watches the template of a component whose script imports it, so a composable that calls it needs its component to import it too",
    );
  }
  updates.before.push(fn);
}

/** Runs `fn` after the setup, before the component's views are made. */
export function onBeforeMount(fn: () => void) {
  if (!frame) throw new Error("nsh-vue: onBeforeMount() is called in <script setup>, or in a function it calls");
  (frame.beforeMount ??= []).push(fn);
}

/** The compiler's start of a component that imports `onUpdated`: where its hooks go. */
export function __updates(): __Updates {
  const updates: __Updates = { hooks: [], before: [], live: false, queued: false, running: false, chain: 0 };
  if (frame) frame.updates = updates;
  // As `onMounted`'s: after the first render, whose reads are no update.
  effect(() =>
    untracked(() => {
      updates.live = true;
    }),
  );
  cleanup(() => {
    updates.live = false;
  });
  return updates;
}

/**
 * A template value of a component that imports `onUpdated`: read again
 * after the first render, the template shows a change, and its hooks run
 * once the turn's changes have.
 */
export function __updated<T>(updates: __Updates, value: T): T {
  if (updates.live && !updates.queued && (updates.hooks.length > 0 || updates.before.length > 0)) {
    // A hook that writes what its own template shows updates it again: as
    // Vue, stop after 100 in a row rather than run forever.
    updates.chain = updates.running ? updates.chain + 1 : 0;
    if (updates.chain > 100) {
      updates.chain = 0;
      throw new Error(
        "nsh-vue: onUpdated changed what its own template shows 100 times in a row: a hook that writes state its component shows updates it again",
      );
    }
    updates.queued = true;
    // Before the views show it: this value is not yet where it shows.
    for (const hook of updates.before) untracked(hook);
    queueMicrotask(() => {
      updates.queued = false;
      if (!updates.live) return;
      updates.running = true;
      try {
        for (const hook of updates.hooks) untracked(hook);
      } finally {
        updates.running = false;
      }
    });
  }
  return value;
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
  /** Its `onBeforeMount` hooks. */
  beforeMount?: (() => void)[];
  /**
   * After an `await` in its async setup: what needs the component to own it
   * (hooks, watchers, cleanups), run once the component shows, in it.
   */
  later?: (() => void)[];
  /** Its `onUpdated` hooks, when its script imports `onUpdated`. */
  updates?: __Updates;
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

/**
 * `defineModel`'s ref, for code that has the props: `useModel(props,
 * "open")` reads the prop and writes back through `onUpdateOpen`, keeping
 * the value itself without a `v-model`, as in Vue.
 */
export function useModel<T = any>(props: Record<string, any>, name: string, options: { default?: T } = {}): Ref<T> {
  return __model(props, name, options);
}

/** How `defineAsyncComponent` loads a component, and what it shows meanwhile. */
export interface AsyncComponentOptions<P> {
  loader: () => Promise<Component<P> | { default: Component<P> }>;
  /** Shown while it loads, after `delay`. */
  loadingComponent?: Component<any>;
  /** Shown if it fails, with `{ error }`; without one, the error goes to `onErrorCaptured`. */
  errorComponent?: Component<any>;
  /** Milliseconds before the loading component shows (200). */
  delay?: number;
  /** Milliseconds after which loading fails (none). */
  timeout?: number;
}

/**
 * A component loaded when it is first shown, from `loader` (`() =>
 * import("./Chart.vue")`): nothing (or `loadingComponent`) until it loads,
 * then the component with the props given. Loaded once for every place it shows.
 */
export function defineAsyncComponent<P = any>(
  source: AsyncComponentOptions<P>["loader"] | AsyncComponentOptions<P>,
): Component<P> {
  const options: AsyncComponentOptions<P> = typeof source === "function" ? { loader: source } : source;
  let loaded: Component<P> | undefined;
  let loading: Promise<Component<P>> | undefined;
  const load = () =>
    (loading ??= options.loader().then(
      (module) => (loaded = (module as { default?: Component<P> }).default ?? (module as Component<P>)),
      (error) => {
        loading = undefined;
        throw error;
      },
    ));
  return ((props: P) => {
    const state = signal<"loading" | "loaded" | "failed">(loaded ? "loaded" : "loading");
    const late = signal((options.delay ?? 200) === 0);
    let error: unknown;
    if (!loaded) {
      const timers: ReturnType<typeof setTimeout>[] = [];
      if (!untracked(late)) timers.push(setTimeout(() => late.set(true), options.delay ?? 200));
      if (options.timeout !== undefined) {
        timers.push(
          setTimeout(() => {
            if (untracked(state) !== "loading") return;
            error = new Error(`nsh-vue: the async component took longer than ${options.timeout} ms to load`);
            state.set("failed");
          }, options.timeout),
        );
      }
      cleanup(() => timers.forEach(clearTimeout));
      load().then(
        () => untracked(state) === "loading" && state.set("loaded"),
        (e) => {
          error = e;
          state.set("failed");
        },
      );
    }
    return () => {
      switch (state()) {
        case "loaded":
          return untracked(() => loaded!(props));
        case "failed":
          if (options.errorComponent) return untracked(() => options.errorComponent!({ error }));
          throw error;
        default:
          return late() && options.loadingComponent ? untracked(() => options.loadingComponent!({})) : null;
      }
    };
  }) as unknown as Component<P>;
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
  /** `.left`, `.right`, `.middle` on `@mouse-up` and `@aux-click`: the handler runs for that button only (`e.button`). */
  button?: "left" | "right" | "middle";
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
  if (m.button && e?.button !== m.button) return;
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
export function __Dynamic(props: {
  is: Component<any> | string | null | undefined | false;
  __named?: Record<string, unknown>;
  [prop: string]: any;
}): ReturnType<Component> {
  const [, rest] = split(props, ["is", "__named"]);
  return () => {
    const is = resolveIs(props.is, props.__named);
    if (!is) return null;
    return untracked(() => is(rest));
  };
}

/**
 * What `<component :is>` shows: a component, or nothing (`null`,
 * `undefined`, `false`), or one of the setup's components by its name, as
 * Vue resolves a registered one: `'Row'`, or `'my-row'` for `Row`.
 */
function resolveIs(is: unknown, named: Record<string, unknown> | undefined): Component<any> | null {
  if (!is) return null;
  if (typeof is === "function") return is as Component<any>;
  if (typeof is === "string") {
    const pascal = is.replace(/(^|-)(\w)/g, (_, __, c: string) => c.toUpperCase());
    const found = named?.[is] ?? named?.[pascal];
    if (typeof found === "function") return found as Component<any>;
    const names = Object.entries(named ?? {})
      .filter(([, c]) => typeof c === "function")
      .map(([n]) => n);
    throw new Error(
      `nsh-vue: <component :is=${JSON.stringify(is)}> names no component of this setup${names.length ? ` (${names.join(", ")})` : ""}: import it, or bind it, :is="Row"`,
    );
  }
  throw new Error(`nsh-vue: <component :is> takes a component or its name, not ${JSON.stringify(is)}`);
}

/**
 * `v-html="html"`: the HTML as NSH's `TextView` shows it, native text in
 * blocks (headings, paragraphs, lists, links, tables), as a reader shows a
 * page: no CSS and no scripts. Nothing in it runs.
 */
export function __Html(props: { html: unknown }): ReturnType<Component> {
  return TextView({
    get html() {
      const html = props.html;
      return html == null ? "" : String(html);
    },
  });
}

/** Whether the components below a `<KeepAlive>` show: what `onActivated` and `onDeactivated` follow. */
const KEPT = Symbol("nsh-vue.keepAlive");

/** Component names, as `<KeepAlive>`'s `include` and `exclude` take them. */
type KeepPattern = string | RegExp | (string | RegExp)[];

function matches(is: Component<any>, pattern: KeepPattern | undefined): boolean {
  if (pattern === undefined) return false;
  const name: string = (is as { __name?: string }).__name ?? is.name;
  const list = Array.isArray(pattern) ? pattern : typeof pattern === "string" ? pattern.split(",").map((p) => p.trim()) : [pattern];
  return list.some((p) => (typeof p === "string" ? p === name : p.test(name)));
}

interface KeptRow {
  is: Component<any>;
  active: Signal<boolean>;
}

/**
 * `<KeepAlive><component :is="current" /></KeepAlive>`: each component it
 * shows stays made when another takes its place, hidden until it shows again,
 * with its state; `include` and `exclude` pick them by name (a file's
 * component is named after the file), `max` keeps that many, dropping the one
 * shown longest ago. Each sits in a view of its own, which grows as a `flex-1`
 * child would.
 */
export function __KeepAlive(props: {
  is: Component<any> | string | null | undefined | false;
  __named?: Record<string, unknown>;
  include?: KeepPattern;
  exclude?: KeepPattern;
  max?: number | string;
  [prop: string]: any;
}): ReturnType<Component> {
  const [, rest] = split(props, ["is", "__named", "include", "exclude", "max"]);
  const rows = signal<KeptRow[]>([]);
  const parent = untracked(() => Provided());
  effect(() => {
    const is = resolveIs(props.is, props.__named);
    const { include, exclude } = props;
    const max = Number(props.max ?? 0);
    untracked(() => {
      const keeps = (c: Component<any>) => (include === undefined || matches(c, include)) && !matches(c, exclude);
      const old = rows();
      const current = is ? (old.find((r) => r.is === is) ?? { is, active: signal(false) }) : null;
      let next = old.filter((r) => r !== current && keeps(r.is));
      if (current) next.push(current);
      if (max > 0 && next.length > max) next = next.slice(next.length - max);
      batch(() => {
        for (const r of next) r.active.set(r === current);
        rows.set(next);
      });
    });
  });
  return Each({
    get of() {
      return rows();
    },
    children: (row) =>
      untracked(() => {
        const r = row();
        const value = Object.create(parent) as Provides;
        // As in Vue, a component it does not keep hears no activation.
        const keeps = untracked(() => (props.include === undefined || matches(r.is, props.include)) && !matches(r.is, props.exclude));
        if (keeps) value[KEPT] = r.active;
        // Made once, here: a getter of View's children may be read again.
        const content = Provided.Provider({
          value,
          get children() {
            return untracked(() => r.is(rest)) as never;
          },
        });
        return View({
          get style() {
            return r.active() ? { flexGrow: 1 } : { display: "none" as const };
          },
          children: content,
        });
      }),
  });
}

/** Runs `fn` each time the component shows again under a `<KeepAlive>`, and once it first shows. Outside one, never. */
export function onActivated(fn: () => void) {
  kept(fn, true);
}

/** Runs `fn` each time a `<KeepAlive>` hides the component, and when it goes away while shown. Outside one, never. */
export function onDeactivated(fn: () => void) {
  kept(fn, false);
}

function kept(fn: () => void, when: boolean) {
  const provides = frame ? frame.parent : untracked(() => Provided());
  const active = provides?.[KEPT] as Signal<boolean> | undefined;
  if (!active) return;
  let first = true;
  owned(() => effect(() => {
    const on = active();
    const was = first;
    first = false;
    // Activated as it first shows; deactivated only once it showed.
    if (on === when && (when || !was)) untracked(fn);
  }));
  if (!when) owned(() => cleanup(() => untracked(active) && untracked(fn)));
}

/**
 * `<Teleport to="body">`: its children on NSH's layer above the page (an
 * `Overlay` without an anchor), outside the layout and clipping of the views
 * around it, while they stay the component's for context, events and
 * lifetime. `to="#id"`: at the end of the `<View id="id">`, after what
 * went there before, whenever that view is made. `disabled`: in place,
 * where the `<Teleport>` is.
 */
export function __Teleport(props: { to: string; disabled?: boolean; children?: ReturnType<Component> }): ReturnType<Component> {
  return () => {
    if (props.disabled) return props.children;
    const to = props.to;
    if (to === "body") {
      return untracked(() =>
        Overlay({
          get children() {
            return props.children;
          },
        }),
      );
    }
    if (typeof to !== "string" || !/^#[\w-]+$/.test(to)) {
      throw new Error(`<Teleport to=${JSON.stringify(to)}>: NSH has \`body\` and \`#id\`, the <View id="id"> with that id`);
    }
    const goes: Teleported = { children: untracked(() => props.children) };
    const target = teleportTarget(to.slice(1)).goes;
    untracked(() => target.update((list) => [...list, goes]));
    cleanup(() => target.update((list) => list.filter((g) => g !== goes)));
    return null;
  };
}

/** What a `<Teleport to="#id">` shows at its target. */
interface Teleported {
  children: unknown;
}

/** An id's teleport target: what goes there, and the `<View id>`s made with it. */
interface TeleportTarget {
  goes: Signal<Teleported[]>;
  views: Signal<object[]>;
}

const teleportTargets = new Map<string, TeleportTarget>();

function teleportTarget(id: string): TeleportTarget {
  let target = teleportTargets.get(id);
  if (!target) teleportTargets.set(id, (target = { goes: signal<Teleported[]>([]), views: signal<object[]>([]) }));
  return target;
}

/**
 * The end of a `<View id="id">`: what each `<Teleport to="#id">` shows
 * there, in the order they came. With two such views at once, the first
 * made shows it, as `querySelector` finds the first; then the next.
 */
export function __TeleportTarget(props: { id: string }): ReturnType<Component> {
  const target = teleportTarget(untracked(() => props.id));
  const view = {};
  untracked(() => target.views.update((views) => [...views, view]));
  cleanup(() => target.views.update((views) => views.filter((v) => v !== view)));
  return (() => (target.views()[0] === view ? target.goes().map((g) => g.children) : null)) as ReturnType<Component>;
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

/** What a `<TransitionGroup>` row's element gets: the motion it moves on. */
export interface __TransitionGroupRow {
  /** The motion's `{ opacity, transform }`, which the row's own style takes last. */
  readonly style: Motion["style"];
}

/** How `<TransitionGroup>`'s rows move to their new places: a preset of `LayoutAnimation`, a config, or `false` (at once). */
export type __Move = keyof LayoutAnimationConfigs | LayoutAnimationConfig | false;
type LayoutAnimationConfigs = typeof LayoutAnimation.Presets;

interface GroupRow<T> {
  key: unknown;
  item: Signal<T>;
  index: Signal<number>;
  leaving: boolean;
  enter: boolean;
  motion?: Motion;
}

/**
 * `<TransitionGroup>`: a `v-for` whose rows enter with the motion `enter`
 * (`fadeIn`) and leave with `leave` (`fadeOut`), as `<Transition>`'s child
 * does. A row that leaves stays where it was, showing its last item, until
 * its motion ends; if its key comes back meanwhile, it enters again from
 * there. The other rows slide to their places with a layout animation of the
 * commit that moves them (`move`, easing in and out; `false` for none), app
 * wide as `LayoutAnimation.configureNext` is. Reduced motion is honored.
 */
export function __TransitionGroup<T>(props: {
  of: readonly T[];
  key: (item: T, index: number) => unknown;
  enter?: MotionName | MotionSpec;
  leave?: MotionName | MotionSpec;
  appear?: boolean;
  move?: __Move;
  onAfterLeave?: () => void;
  children: (item: () => T, index: () => number, row: __TransitionGroupRow) => ReturnType<Component>;
}): ReturnType<Component> {
  let alive = true;
  cleanup(() => {
    alive = false;
  });
  const enter = () => props.enter ?? "fadeIn";
  const leave = () => props.leave ?? "fadeOut";
  const keysOf = (list: readonly T[]) => {
    const keys = list.map((item, i) => props.key(item, i));
    const seen = new Set<unknown>();
    for (const key of keys) {
      if (seen.has(key)) throw new Error(`nsh-vue: two rows of a <TransitionGroup> have the key ${JSON.stringify(key)}: each row's :key is its own`);
      seen.add(key);
    }
    return keys;
  };
  const make = (key: unknown, item: T, index: number, play: boolean): GroupRow<T> => ({
    key,
    item: signal(item),
    index: signal(index),
    leaving: false,
    enter: play,
  });
  // Moves, as one layout animation of the commit that makes them: only
  // `update`, so rows that come and go keep their own motions.
  const move = () => {
    const how = untracked(() => props.move);
    if (how === false || untracked(reduceMotion)) return;
    const config = how === undefined ? LayoutAnimation.Presets.easeInEaseOut : typeof how === "string" ? LayoutAnimation.Presets[how] : how;
    if (!config) throw new Error(`nsh-vue: <TransitionGroup>'s move is "easeInEaseOut", "linear", "spring", a LayoutAnimationConfig or false, not ${JSON.stringify(how)}`);
    LayoutAnimation.configureNext({ duration: config.duration, update: config.update ?? { type: "easeInEaseOut" } });
  };
  const afterLeave = () => untracked(() => props.onAfterLeave?.());

  const first = untracked(() => props.of);
  const appear = !!untracked(() => props.appear);
  const firstKeys = untracked(() => keysOf(first));
  const rows = signal<GroupRow<T>[]>(first.map((item, i) => make(firstKeys[i], item, i, appear)));

  const goOut = (row: GroupRow<T>) => {
    row.leaving = true;
    if (!row.motion) return done(row);
    row.motion.play(untracked(leave)).then(({ finished }) => {
      // A motion played since (the key back) ended this one.
      if (alive && row.leaving && finished) done(row);
    });
  };
  const done = (row: GroupRow<T>) => {
    row.leaving = false;
    move();
    rows.set(untracked(rows).filter((r) => r !== row));
    afterLeave();
  };
  const comeBack = (row: GroupRow<T>) => {
    row.leaving = false;
    row.motion?.play(untracked(enter));
  };

  function sync(list: readonly T[]) {
    const keys = untracked(() => keysOf(list));
    const old = untracked(rows);
    const byKey = new Map(old.map((r) => [r.key, r]));
    const wanted = new Set(keys);
    // Rows that are no longer in the list stay after the row they followed
    // that still is (before the first, when none did).
    const after = new Map<unknown, GroupRow<T>[]>();
    const lead: GroupRow<T>[] = [];
    const out: GroupRow<T>[] = [];
    let anchor: unknown = undefined;
    let anchored = false;
    for (const r of old) {
      if (wanted.has(r.key)) {
        anchor = r.key;
        anchored = true;
        continue;
      }
      if (!r.leaving) out.push(r);
      if (anchored) after.set(anchor, [...(after.get(anchor) ?? []), r]);
      else lead.push(r);
    }
    const back: GroupRow<T>[] = [];
    const next: GroupRow<T>[] = [...lead];
    keys.forEach((key, i) => {
      let row = byKey.get(key);
      if (row) {
        row.item.set(list[i]);
        row.index.set(i);
        if (row.leaving) back.push(row);
      } else {
        row = make(key, list[i], i, true);
      }
      next.push(row, ...(after.get(key) ?? []));
    });
    if (next.length !== old.length || next.some((r, i) => r !== old[i])) {
      move();
      rows.set(next);
    }
    for (const r of back) comeBack(r);
    for (const r of out) goOut(r);
  }

  let started = false;
  effect(() => {
    const list = props.of;
    if (started) sync(list);
    started = true;
  });

  return Each({
    get of() {
      return rows();
    },
    children: (row) =>
      untracked(() => {
        const r = row();
        const motion = createMotion(r.enter ? { enter: enter() } : {});
        r.motion = motion;
        return props.children(r.item, r.index, { style: motion.style });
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
    for (const hook of current.beforeMount ?? []) hook();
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
 * Runs `fn`, which needs the component to own what it makes (an effect, a
 * cleanup): now, or, after an `await` in an async setup, where the
 * component no longer runs, once it shows.
 */
function owned(fn: () => void): void {
  if (frame?.later) frame.later.push(fn);
  else fn();
}

/** What an `await` of an async setup gave: its value, or what it threw. */
type Settled<T> = { ok: true; value: T } | { ok: false; error: unknown };

/** `await x` at the top of an async `<script setup>` awaits `__settle(x)`, which never throws, so `__resume` runs either way. */
export function __settle<T>(value: T | PromiseLike<T>): Promise<Settled<T>> {
  return Promise.resolve(value).then(
    (value) => ({ ok: true, value }),
    (error: unknown) => ({ ok: false, error }),
  );
}

/**
 * `await x` at the top of an async `<script setup>`, as the compiler writes
 * it (`__resume(await __settle(x), __f)`): the setup's frame again for the
 * code after it (a `catch` too, when `x` rejects), as Vue's
 * `withAsyncContext` restores the instance, until that code waits again or
 * ends. Then the value, or the error thrown again.
 */
export function __resume<T>(settled: Settled<T>, setupFrame: Frame): T {
  setupFrame.later ??= [];
  frame = setupFrame;
  queueMicrotask(() => {
    if (frame === setupFrame) frame = null;
  });
  if (!settled.ok) throw settled.error;
  return settled.value;
}

/** What a `<Suspense>` gives the components below it: each async setup tells it of its promise. */
interface SuspenseRegistry {
  /** Holds the `<Suspense>` until the returned function is called (once is enough). */
  hold(): () => void;
}

const SUSPENSE = Symbol("nsh-vue.suspense");

/**
 * A component whose `<script setup>` awaits: shows nothing until its setup
 * resolves, then its template, as Vue's async setup does. A `<Suspense>`
 * above it waits for it. A setup that throws goes to `onErrorCaptured`.
 */
export function __asyncComponent<T>(
  props: Record<string, any>,
  setup: (setupFrame: Frame) => Promise<() => T>,
): ReturnType<Component> {
  const catcher = untracked(() => Provided()?.[CATCHER]) as Catcher | undefined;
  if (!catcher) return madeAsync(props, setup);
  return ErrorBoundary({
    fallback: (error) => captured(catcher, error),
    get children() {
      return madeAsync(props, setup) as never;
    },
  }) as ReturnType<Component>;
}

function madeAsync<T>(props: Record<string, any>, setup: (setupFrame: Frame) => Promise<() => T>): ReturnType<Component> {
  return untracked(() => {
    const parent = Provided();
    const outer = frame;
    const current: Frame = { props, parent, own: null };
    frame = current;
    let promise: Promise<() => T>;
    try {
      promise = setup(current);
    } finally {
      frame = outer;
    }
    const done = signal<{ render: () => T } | { error: unknown } | null>(null);
    // Held until the template is made: an async component in it holds the
    // `<Suspense>` itself before this one lets go, however the promises run.
    const release = (parent?.[SUSPENSE] as SuspenseRegistry | undefined)?.hold();
    promise.then(
      (render) => done.set({ render }),
      (error) => {
        done.set({ error });
        release?.();
      },
    );
    return () => {
      const result = done();
      if (!result) return null;
      if ("error" in result) throw result.error;
      const made = untracked(() => {
        // The hooks and watchers made after an `await`, owned here.
        const later = current.later ?? [];
        current.later = undefined;
        for (const fn of later) fn();
        for (const hook of current.beforeMount ?? []) hook();
        const own = current.own;
        if (!own) return result.render();
        return Provided.Provider({
          value: own,
          get children() {
            return result.render() as never;
          },
        });
      });
      if (release) untracked(release);
      return made;
    };
  }) as ReturnType<Component>;
}

/**
 * `<Suspense>`: its default content, made at once but hidden, and its
 * `#fallback` in its place until every async setup below it has resolved,
 * as in Vue. Then the content shows, and async components made after that
 * show nothing until they are ready, without the fallback.
 */
export function __Suspense(props: {
  children?: any;
  fallback?: any;
  onPending?: () => void;
  onFallback?: () => void;
  onResolve?: () => void;
}): ReturnType<Component> {
  const pending = signal(0);
  const resolved = signal(false);
  const parent = untracked(() => Provided());
  const value = Object.create(parent) as Provides;
  value[SUSPENSE] = {
    hold() {
      if (untracked(resolved)) return () => {};
      pending.update((n) => n + 1);
      let held = true;
      return () => {
        if (!held) return;
        held = false;
        pending.update((n) => n - 1);
      };
    },
  } satisfies SuspenseRegistry;
  const finish = () => {
    if (untracked(resolved)) return;
    resolved.set(true);
    untracked(() => props.onResolve?.());
  };
  // Made once, here: a getter of View's children may be read again.
  const content = Provided.Provider({
    value,
    get children() {
      return props.children as never;
    },
  });
  // The content is made, and its async setups hold the Suspense: as in Vue,
  // it falls back if one does, else it is resolved at once.
  if (untracked(pending) > 0) {
    untracked(() => {
      props.onPending?.();
      props.onFallback?.();
    });
  } else finish();
  effect(() => {
    if (pending() === 0) finish();
  });
  return View({
    get style() {
      return { flexGrow: 1 };
    },
    children: [
      View({
        get style() {
          return resolved() ? { flexGrow: 1 } : { display: "none" as const };
        },
        children: content,
      }),
      () => (resolved() ? null : props.fallback),
    ],
  }) as ReturnType<Component>;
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

// -------------------------------------------------------------- router ---
//
// vue-router's everyday API on NSH's own navigation: `<RouterView>` is a
// `NavStack` (native push and back, swipe back, a system header), and each
// navigation is a page of it. Routes are flat, one page each.

/** A route of `createRouter`'s `routes`: a path and the page it shows. */
export interface RouteRecordRaw {
  /** `/users/:id`; `:rest(.*)*` (or `(.*)`) takes the rest of the path. */
  path: string;
  /** The page: a component, imported (`() => import(...)` is not supported). */
  component?: Component<any>;
  /** A name `push({ name, params })` and `<RouterLink :to="{ name }">` take. */
  name?: string;
  /** Where the route goes instead: a path. */
  redirect?: string;
  /** `true`: the page gets the route's params as props. */
  props?: boolean;
  /** Anything the app keeps with the route, as `route.meta`. */
  meta?: Record<string, unknown>;
}

/** Where a page is: its own, for as long as the page is in the stack. */
export interface RouteLocation {
  path: string;
  /** The path with its query and hash. */
  fullPath: string;
  name: string | undefined;
  params: Record<string, string>;
  query: Record<string, string>;
  hash: string;
  meta: Record<string, unknown>;
}

/** vue-router's name for what `useRoute()` gives. */
export type RouteLocationNormalizedLoaded = RouteLocation;

/** Where to go: a path (`"/users/3?tab=posts"`), or a route's name with its params. */
export type RouteLocationRaw =
  | string
  | {
      path?: string;
      name?: string;
      params?: Record<string, string | number>;
      query?: Record<string, string | number>;
      hash?: string;
    };

/** The app's router, which `createRouter` makes and `useRouter()` gives. */
export interface Router {
  /** The route of the page on top. */
  readonly currentRoute: Ref<RouteLocation>;
  /** Pushes a page for `to` (nothing when it is the page on top). Throws when no route matches. */
  push(to: RouteLocationRaw): Promise<void>;
  /** Replaces the page on top with one for `to`. */
  replace(to: RouteLocationRaw): Promise<void>;
  /** Pops the page on top, as the back button does. */
  back(): void;
  /** `go(-n)` pops `n` pages; the stack has no forward. */
  go(delta: number): void;
  /** Where `to` goes, without going. Throws when no route matches. */
  resolve(to: RouteLocationRaw): RouteLocation;
  getRoutes(): RouteRecordRaw[];
  hasRoute(name: string): boolean;
}

/** A page of the stack: made once per navigation, so the stack finds it again by identity. */
interface RouterEntry {
  route: RouteLocation;
  record: RouteRecordRaw;
}

interface Matcher {
  record: RouteRecordRaw;
  /** Each segment: a literal, a param, or the rest of the path. */
  segments: ({ text: string } | { param: string } | { rest: string })[];
}

const ROUTE_KEYS = new Set(["path", "component", "name", "redirect", "props", "meta"]);
const UNSUPPORTED_ROUTE_KEYS: Record<string, string> = {
  children: "nested routes are not supported: routes are flat, each one a page of NSH's stack",
  components: "named views are not supported: give the route one `component`",
  beforeEnter: "guards are not supported: a native back swipe can't be stopped by one; check in the page instead",
  alias: "aliases are not supported: add a route with `redirect`",
};

let activeRouter: (Router & { nav: NavStackState<RouterEntry>; stop(): void }) | null = null;

function theRouter(what: string) {
  if (!activeRouter) throw new Error(`${what} needs a router: call createRouter({ routes }) first, at a module's top level`);
  return activeRouter;
}

function compile(record: RouteRecordRaw): Matcher {
  if (!record.path.startsWith("/")) throw new Error(`createRouter: a route's path starts with "/": ${JSON.stringify(record.path)}`);
  const parts = record.path.split("/").filter(Boolean);
  const segments = parts.map((part, i): Matcher["segments"][number] => {
    const rest = /^:(\w+)\(\.\*\)\*?$/.exec(part);
    if (rest) {
      if (i !== parts.length - 1) throw new Error(`createRouter: ${record.path}: \`:${rest[1]}(.*)\` comes last`);
      return { rest: rest[1] };
    }
    if (/^:\w+$/.test(part)) return { param: part.slice(1) };
    if (/[:()*+?]/.test(part)) {
      throw new Error(`createRouter: ${record.path}: a segment is a text, \`:param\`, or a last \`:rest(.*)*\`; other patterns are not supported`);
    }
    return { text: part };
  });
  return { record, segments };
}

function decode(text: string): string | null {
  try {
    return decodeURIComponent(text);
  } catch {
    return null;
  }
}

function matchPath(matcher: Matcher, path: string): Record<string, string> | null {
  const parts = path.split("/").filter(Boolean);
  const params: Record<string, string> = {};
  for (let i = 0; i < matcher.segments.length; i++) {
    const segment = matcher.segments[i];
    if ("rest" in segment) {
      const rest = parts.slice(i).map(decode);
      if (rest.includes(null)) return null;
      params[segment.rest] = rest.join("/");
      return params;
    }
    const part = parts[i];
    if (part === undefined) return null;
    const text = decode(part);
    if (text === null) return null;
    if ("text" in segment ? segment.text !== text : false) return null;
    if ("param" in segment) params[segment.param] = text;
  }
  return parts.length === matcher.segments.length ? params : null;
}

function parseQuery(search: string): Record<string, string> {
  const query: Record<string, string> = {};
  for (const pair of search.split("&")) {
    if (!pair) continue;
    const [key, value = ""] = pair.split("=");
    const k = decode(key.replace(/\+/g, " "));
    const v = decode(value.replace(/\+/g, " "));
    if (k !== null && v !== null) query[k] = v;
  }
  return query;
}

function stringifyQuery(query: Record<string, string | number>): string {
  const pairs = Object.entries(query).map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(String(v))}`);
  return pairs.length ? `?${pairs.join("&")}` : "";
}

/** The app's path an address names: an http(s) URL's path; `myapp://users/3` → `/users/3`; a path as it is. */
function pathOfUrl(url: string): string | null {
  const scheme = /^([a-z][a-z0-9+.-]*):(.*)$/i.exec(url);
  if (!scheme) return url.startsWith("/") ? url : null;
  const rest = scheme[2];
  if (/^https?$/i.test(scheme[1])) return rest.replace(/^\/\/[^/?#]*/, "") || "/";
  return "/" + rest.replace(/^\/+/, "");
}

/**
 * The app's router: `createRouter({ routes })`, at a module's top level (a
 * `router.ts`), as vue-router's is made. There is no `app.use(router)`: the
 * router made last is the one `useRouter()`, `<RouterView>` and
 * `<RouterLink>` use. Its history is NSH's navigation stack, so it takes no
 * `history`.
 *
 * It starts at the app's address (`UrlScheme.url()`: the page's on the web,
 * the link that launched the app) when a route matches it, else at `/`. A
 * link of the app's scheme opened while it runs (`UrlScheme` `open`) pushes
 * its page; the address follows the page on top.
 */
export function createRouter(options: { routes: RouteRecordRaw[] }): Router {
  for (const key of Object.keys(options)) {
    if (key === "history") {
      throw new Error("createRouter: nsh-vue's router takes no `history`: its history is NSH's navigation stack, and the address follows it");
    }
    if (key !== "routes") throw new Error(`createRouter: \`${key}\` is not supported`);
  }
  const matchers = options.routes.map((record) => {
    for (const key of Object.keys(record)) {
      if (key in UNSUPPORTED_ROUTE_KEYS) throw new Error(`createRouter: ${record.path}: ${UNSUPPORTED_ROUTE_KEYS[key]}`);
      if (!ROUTE_KEYS.has(key)) throw new Error(`createRouter: ${record.path}: \`${key}\` is not supported`);
    }
    if (record.props !== undefined && record.props !== true && record.props !== false) {
      throw new Error(`createRouter: ${record.path}: \`props\` is true or false (the params as props); a function or an object is not supported`);
    }
    if (!record.component === !record.redirect) {
      throw new Error(`createRouter: ${record.path}: a route has a \`component\` or a \`redirect\``);
    }
    return compile(record);
  });

  const resolve = (to: RouteLocationRaw, depth = 0): RouterEntry => {
    if (depth > 10) throw new Error(`router: the redirects of ${JSON.stringify(to)} go round in circles`);
    let path: string;
    let query: Record<string, string> = {};
    let hash = "";
    let named: Matcher | undefined;
    if (typeof to === "string") {
      const at = to.indexOf("#");
      if (at >= 0) [to, hash] = [to.slice(0, at), to.slice(at)];
      const q = to.indexOf("?");
      path = q >= 0 ? to.slice(0, q) : to;
      if (q >= 0) query = parseQuery(to.slice(q + 1));
    } else {
      query = Object.fromEntries(Object.entries(to.query ?? {}).map(([k, v]) => [k, String(v)]));
      hash = to.hash ?? "";
      const wanted = to.name;
      if (wanted !== undefined) {
        named = matchers.find((m) => m.record.name === wanted);
        if (!named) throw new Error(`router: no route is named ${JSON.stringify(wanted)}`);
        const params = to.params ?? {};
        path =
          "/" +
          named.segments
            .map((s) => {
              if ("text" in s) return encodeURIComponent(s.text);
              const name = "param" in s ? s.param : s.rest;
              const value = params[name];
              if (value === undefined) throw new Error(`router: ${named!.record.path} needs the param \`${name}\``);
              return "rest" in s ? String(value).split("/").map(encodeURIComponent).join("/") : encodeURIComponent(String(value));
            })
            .filter(Boolean)
            .join("/");
      } else if (to.path !== undefined) {
        path = to.path;
      } else {
        throw new Error("router: go where? Give a path or a route's name");
      }
    }
    if (!path.startsWith("/")) throw new Error(`router: a path starts with "/": ${JSON.stringify(path)}`);
    for (const matcher of named ? [named] : matchers) {
      const params = matchPath(matcher, path);
      if (!params) continue;
      if (matcher.record.redirect) return resolve(matcher.record.redirect, depth + 1);
      const fullPath = path + stringifyQuery(query) + hash;
      const route: RouteLocation = Object.freeze({
        path,
        fullPath,
        name: matcher.record.name,
        params: Object.freeze(params),
        query: Object.freeze(query),
        hash,
        meta: matcher.record.meta ?? {},
      });
      return { route, record: matcher.record };
    }
    throw new Error(`router: no route matches ${JSON.stringify(path)}`);
  };
  const tryResolve = (path: string | null): RouterEntry | null => {
    if (path === null) return null;
    try {
      return resolve(path);
    } catch {
      return null;
    }
  };
  // The pages to show for an address: `/` under it, so back goes home.
  const stackFor = (entry: RouterEntry): RouterEntry[] => {
    const home = entry.route.path === "/" ? null : tryResolve("/");
    return home ? [home, entry] : [entry];
  };

  const home = () => {
    try {
      return resolve("/");
    } catch (error) {
      if (String(error).includes("no route matches")) throw new Error("createRouter: no route matches `/`, where the app starts");
      throw error;
    }
  };
  const start = tryResolve(pathOfUrl(UrlScheme.url() ?? "")) ?? home();
  const nav = untracked(() => createNavStack<RouterEntry>(stackFor(start)));
  const top = () => {
    const routes = nav.routes();
    return routes[routes.length - 1];
  };
  const current = nshComputed(() => top().route);
  const currentRoute = {
    [IS_REF]: true,
    get value() {
      return current();
    },
    set value(_: RouteLocation) {
      throw new Error("router.currentRoute is read-only: router.push() goes elsewhere");
    },
  } as unknown as Ref<RouteLocation>;

  let stopped = false;
  // The address follows the page on top (on the web, the address bar).
  let shown = UrlScheme.url() === null ? null : pathOfUrl(UrlScheme.url()!);
  effect(() => {
    if (stopped) return;
    const fullPath = top().route.fullPath;
    if (fullPath === shown) return;
    shown = fullPath;
    untracked(() => UrlScheme.setUrl(fullPath));
  });
  // A link of the app's scheme: its page on top. The address is untrusted: one no route matches is ignored.
  const unlistenOpen = UrlScheme.on("open", ({ url }) => {
    const entry = tryResolve(pathOfUrl(url));
    if (!entry || entry.route.fullPath === untracked(top).route.fullPath) return;
    nav.push(entry);
  });
  // An address the stack does not account for (typed, or the browser's forward).
  const unlistenChange = UrlScheme.on("change", ({ url }) => {
    const entry = tryResolve(pathOfUrl(url));
    if (!entry) return;
    shown = entry.route.fullPath;
    nav.setRoutes(stackFor(entry));
  });

  const router = {
    nav,
    currentRoute,
    push(to: RouteLocationRaw) {
      const entry = resolve(to);
      if (entry.route.fullPath !== untracked(top).route.fullPath) nav.push(entry);
      return Promise.resolve();
    },
    replace(to: RouteLocationRaw) {
      const entry = resolve(to);
      if (entry.route.fullPath !== untracked(top).route.fullPath) nav.replace(entry);
      return Promise.resolve();
    },
    back() {
      nav.pop();
    },
    go(delta: number) {
      if (delta > 0) throw new Error("router.go(n): NSH's stack has no forward; go(-n) pops n pages");
      if (delta < 0) nav.pop(-delta);
    },
    resolve: (to: RouteLocationRaw) => resolve(to).route,
    getRoutes: () => matchers.map((m) => m.record),
    hasRoute: (name: string) => matchers.some((m) => m.record.name === name),
    stop() {
      stopped = true;
      unlistenOpen();
      unlistenChange();
    },
  };
  // A module run again (a reload in development) makes its router again: the last one is used.
  if (activeRouter) {
    console.warn("createRouter: a router is made again; the one made now is used from here on");
    activeRouter.stop();
  }
  activeRouter = router;
  return router;
}

/** The app's router (`createRouter`'s), to navigate: `useRouter().push("/users/3")`. */
export function useRouter(): Router {
  return theRouter("useRouter()");
}

/**
 * The route of the page this component is on, which stays its own while the
 * page is in the stack (another page pushed on top has its own): a param
 * change is a new page. Outside `<RouterView>`, the route on top, live.
 */
export function useRoute(): RouteLocation {
  const provides = frame ? frame.parent : untracked(() => Provided());
  const router = theRouter("useRoute()");
  // In a page: the page being made (its components made with it), else the
  // page on top, where a component made later is made by what the user does.
  // (The page's route can't come by context: NSH drops a `NavPage`'s content
  // when a context provider stands between it and its stack.)
  if (provides?.[IN_VIEW]) return (pageMade ?? untracked(() => router.nav.routes().at(-1)!)).route;
  return new Proxy({} as RouteLocation, {
    get: (_, key) => (router.currentRoute.value as any)[key],
    has: (_, key) => key in router.currentRoute.value,
    ownKeys: () => Reflect.ownKeys(router.currentRoute.value),
    getOwnPropertyDescriptor: (_, key) => ({
      value: (router.currentRoute.value as any)[key],
      enumerable: true,
      configurable: true,
    }),
  });
}

/** Marks what `<RouterView>` shows, for `useRoute`. */
const IN_VIEW = Symbol("nsh-vue.routerView");

/** The page `<RouterView>` makes now. */
let pageMade: RouterEntry | null = null;

/**
 * `<RouterView>`: the router's pages, as NSH's `NavStack` (`flex-1` unless
 * given a `class`). Each page is the route's component, made once while it
 * is in the stack; its root may be a `<NavPage>` for its header.
 */
export function RouterView(props: { class?: string; style?: any; testID?: string }): ReturnType<Component> {
  const router = theRouter("<RouterView>");
  const value = Object.create(untracked(() => Provided())) as Provides;
  value[IN_VIEW] = true;
  return Provided.Provider({
    value,
    get children() {
      return untracked(() =>
        NavStack<RouterEntry>({
          state: router.nav,
          get class() {
            return props.class ?? "flex-1";
          },
          get style() {
            return props.style;
          },
          get testID() {
            return props.testID;
          },
          children: (entry) =>
            untracked(() => {
              const outer = pageMade;
              pageMade = entry;
              try {
                const page = entry.record.component!(entry.record.props ? { ...entry.route.params } : {});
                if (page && typeof (page as any).then === "function") {
                  throw new Error(`${entry.record.path}: a route's component is imported, not loaded (\`() => import(...)\` is not supported)`);
                }
                return page;
              } finally {
                pageMade = outer;
              }
            }),
        }),
      ) as never;
    },
  });
}

/**
 * `<RouterLink to="/about">`: NSH's `Link`, which pushes its route (replaces,
 * with `replace`). `exactActiveClass` applies on its route, `activeClass`
 * also below it (`/users` at `/users/3`); `current` tells screen readers.
 */
export function RouterLink(props: {
  to: RouteLocationRaw;
  replace?: boolean;
  activeClass?: string;
  exactActiveClass?: string;
  class?: string;
  children?: any;
}): ReturnType<Component> {
  const router = theRouter("<RouterLink>");
  const target = nshComputed(() => router.resolve(props.to));
  const exact = () => router.currentRoute.value.fullPath === target().fullPath;
  const active = () => {
    const at = router.currentRoute.value.path;
    const path = target().path;
    return at === path || (path !== "/" && at.startsWith(path.replace(/\/$/, "") + "/"));
  };
  return Link({
    get href() {
      return target().fullPath;
    },
    openWith: "app",
    get current() {
      return exact();
    },
    get class() {
      return __class(props.class, active() && props.activeClass, exact() && props.exactActiveClass);
    },
    onOpen: () => void (props.replace ? router.replace(props.to) : router.push(props.to)),
    get children() {
      return props.children;
    },
  });
}

/** The compiler's names for `<RouterView>` and `<RouterLink>` in a template that does not import them. */
export const __RouterView = RouterView;
export const __RouterLink = RouterLink;
