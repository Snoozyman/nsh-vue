import { expect, test } from "nsh/test";
import { computed, customRef, effectScope, getCurrentScope, isProxy, isReactive, isReadonly, markRaw, onScopeDispose, reactive, readonly, shallowReactive, shallowReadonly, shallowRef, triggerRef, useId } from "nsh-vue";

test("readonly reads the object as it changes, and writes nothing", () => {
  const state = reactive({ n: 1, inner: { m: 2 } });
  const view = readonly(state);
  const sum = computed(() => view.n + view.inner.m);
  expect(sum.value).toBe(3);
  state.n = 10;
  expect(sum.value).toBe(12);
  (view as any).n = 99;
  (view.inner as any).m = 99;
  expect(state.n).toBe(10);
  expect(state.inner.m).toBe(2);
  expect(isReadonly(view)).toBe(true);
  expect(isReadonly(view.inner)).toBe(true);
  expect(isReadonly(state)).toBe(false);
});

test("shallowReactive follows its own keys, not the objects in them", () => {
  const state = shallowReactive({ n: 1, inner: { m: 2 } });
  const n = computed(() => state.n);
  const m = computed(() => state.inner.m);
  expect([n.value, m.value]).toEqual([1, 2]);
  state.n = 5;
  state.inner.m = 7;
  expect(n.value).toBe(5);
  expect(m.value).toBe(2);
  expect(isReactive(state.inner)).toBe(false);
});

test("markRaw keeps an object from being made reactive", () => {
  const big = markRaw({ rows: [1, 2, 3] });
  const state = reactive({ big });
  expect(isReactive(state.big)).toBe(false);
  expect(state.big).toBe(big);
});

test("readonly refuses an array's mutators, and leaves other objects as they are", () => {
  const state = reactive({ items: [1], at: new Date(0), names: new Map([["a", 1]]) });
  const view = readonly(state);
  (view.items as any).push(2);
  expect(state.items.length).toBe(1);
  expect(view.at.getTime()).toBe(0);
  expect(view.names.get("a")).toBe(1);
});

test("customRef reads and writes through its factory, and triggers when it says", () => {
  let stored = 1;
  const doubled = customRef<number>((track, trigger) => ({
    get: () => {
      track();
      return stored * 2;
    },
    set: (value) => {
      stored = value;
      trigger();
    },
  }));
  const plusOne = computed(() => doubled.value + 1);
  expect(plusOne.value).toBe(3);
  doubled.value = 5;
  expect(plusOne.value).toBe(11);
});

test("triggerRef runs a shallowRef's readers again after its contents change", () => {
  const list = shallowRef([1, 2]);
  const length = computed(() => list.value.length);
  expect(length.value).toBe(2);
  list.value.push(3);
  expect(length.value).toBe(2);
  triggerRef(list);
  expect(length.value).toBe(3);
});

test("shallowReadonly refuses its own keys, not those of the objects in them", () => {
  const view = shallowReadonly({ n: 1, inner: { m: 2 } });
  (view as any).n = 9;
  view.inner.m = 9;
  expect(view.n).toBe(1);
  expect(view.inner.m).toBe(9);
  expect(isReadonly(view)).toBe(true);
  expect(isProxy(view)).toBe(true);
  expect(isProxy(reactive({}))).toBe(true);
  expect(isProxy({})).toBe(false);
});

test("effectScope runs its onScopeDispose callbacks when stopped, nested scopes too", () => {
  const disposed: string[] = [];
  const outer = effectScope();
  outer.run(() => {
    expect(getCurrentScope()).toBe(outer);
    onScopeDispose(() => disposed.push("outer"));
    const inner = effectScope();
    inner.run(() => onScopeDispose(() => disposed.push("inner")));
    const detached = effectScope(true);
    detached.run(() => onScopeDispose(() => disposed.push("detached")));
  });
  expect(getCurrentScope()).toBe(undefined);
  outer.stop();
  expect(disposed).toEqual(["outer", "inner"]);
  expect(outer.active).toBe(false);
  expect(outer.run(() => 1)).toBe(undefined);
});

test("useId gives a new id each call", () => {
  expect(useId()).not.toBe(useId());
});
