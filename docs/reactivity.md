# Reactivity, stores and routing

Back to the [README](../README.md).

## Reactivity

Exported by `nsh-vue`:

- `ref`, `shallowRef`, `isRef`, `unref`, `toValue`, `toRef`, `toRefs`, `triggerRef` (runs a `shallowRef`'s readers again after its contents changed)
- `customRef((track, trigger) => ({ get, set }))`: a ref whose reads and writes are yours (a debounced ref)
- `reactive`, `isReactive`, `toRaw`, `shallowReactive` (its own keys only), `markRaw` (never made reactive)
- `readonly` (reads the object as it changes, nested objects too; a write warns and changes nothing), `shallowReadonly` (its own keys only), `isReadonly`, `isProxy`, `isShallow`
- `proxyRefs(object)`: its refs read and write as plain keys, as the template reads a script's refs
- `computed` (a getter, or `{ get, set }`)
- `watch` (a ref, a getter, a reactive object or an array of them; options `immediate`, `once` and `deep`: `true`, or a number of levels; on a reactive object, watched deeply anyway, `deep: false` follows its own keys only)
- `watch` and `watchEffect` return Vue 3.5's handle: call it, or its `stop`, to stop; `pause()` holds the watcher, and `resume()` runs it once if its source changed meanwhile. A stopped watcher runs its cleanups. `onWatcherCleanup(fn)` in a callback (before any `await`) runs `fn` before the next call or when the watcher stops, as the callback's `onCleanup` does. The option `flush` is accepted and changes nothing: see `watchPostEffect`.
- `watchEffect`. `watchPostEffect` is the same: NSH runs effects once the views show what changed, as `flush: "post"` does. `watchSyncEffect` is also the same: NSH runs an effect when the change that started it is done (a handler, a `batch`), not inside the write itself as `flush: "sync"` does.
- `effectScope()` (`run`, `stop`, `active`), `getCurrentScope`, `onScopeDispose`: the watchers made in `run` stop together, and the `onScopeDispose` callbacks run. A stopped watcher no longer runs; its effect stays until its component goes away. `onScopeDispose` in a setup, outside a scope, runs when the component goes away.
- `onBeforeMount` (after the setup, before the views are made), `onMounted`, `onUnmounted`, `onBeforeUnmount`
- `onBeforeUpdate`: as a change reaches the template, before the views show it, once per turn, with the state already changed. Like `onUpdated` (below), the component's own script imports it.
- `onActivated` and `onDeactivated`, in a component a `<KeepAlive>` keeps (and in the components it makes): `onActivated` as it first shows and each time it shows again, `onDeactivated` each time it hides, and as it goes away while shown. Outside a `<KeepAlive>` they never run, as in Vue.
- `onUpdated` runs after the component shows a change: a value its template reads changed, a `v-if` switched branch, a `v-for` gained or lost a row. NSH updates each value where it shows, so there is no re-render to hook: the changes of one turn run it once, a microtask later, when the views show them (as `nextTick` waits for), and the first render does not (that is `onMounted`). The component's own `<script setup>` imports it, since nsh-vue then watches that template; called from a composable whose component does not import it, it is an error. It watches the component's own elements: a value passed to a child `.vue` component is the child's to show, so a change there counts in the child, and the child reading its props does not count in the parent. As in Vue, a hook that writes state its own template reads updates the component again; after 100 such updates in a row nsh-vue stops with an error instead of looping forever.
- `onErrorCaptured((err) => ...)`: what a component below throws (its setup, a binding of its template, an effect, a listener) goes to the hooks above it, nearest first; one that returns `false` stops it, and what failed is gone, so Vue's usual boundary component works (`<slot v-if="!error" />` with a `v-else` message). An error no hook stops goes on to the app. As in Vue, a component's own errors go to the components above it, not to its own hook, and the hook's `instance` is `null`. Each component below a hook runs in an NSH `ErrorBoundary`; the others pay nothing.
- `nextTick` (a promise, or `nextTick(fn)`): NSH applies each write to the views at once, so after `open.value = true; await nextTick()` the `v-if` branch is made and its refs are set
- `provide(key, value)` and `inject(key, default?)`, `hasInjectionContext`, `useSlots`, `useModel(props, "name")` (`defineModel`'s ref from the props), `useId` (an id unique in the app)
- `defineAsyncComponent(() => import("./Chart.vue"))`, or `{ loader, loadingComponent, errorComponent, delay, timeout }`: the component loads the first time it shows, nothing (or `loadingComponent`, after `delay`, 200 ms) until then. Without an `errorComponent`, a failed load goes to `onErrorCaptured`. `import("./X.vue")` reads the compiled file, as a static import does.
- Types: `Ref`, `ShallowRef`, `ComputedRef`, `WritableComputedRef`, `MaybeRef`, `MaybeRefOrGetter`, `UnwrapRef`, `ShallowUnwrapRef`, `ToRefs`, `Reactive`, `WatchOptions`, `WatchEffectOptions`, `WatchHandle`, `WatchSource`, `WatchCallback`, `PropType`, `Component`, `InjectionKey`, `Slots`, `EffectScope`, `AsyncComponentOptions`

Vue's other script API is an error that says what to use instead: `getCurrentInstance` (an nsh-vue component has no instance), `onRenderTracked` and `onRenderTriggered` (NSH does not render a component as a whole), the server-render and hydration API, `useCssModule` and `useCssVars` (no `<style>`), custom elements, `h` and `resolveComponent`, and the low-level `effect`.

`import { ref } from "vue"` is also accepted in `.vue` files and rewritten to `nsh-vue`.

- `ref(obj)` and `reactive(obj)` make objects and arrays deeply reactive. `todos.value.push(x)` updates the UI.
- `Map`, `Set` and class instances are not made reactive.
- Every `.value` read in a template is an NSH binding. Effects and watchers are disposed with their component.

`provide` and `inject` work as in Vue, on one NSH `context`. `provide` is called in `<script setup>` or a composable it calls; the components the template renders, slot content included, `inject` the value of the nearest component above that provided the key. A component that provides a key itself still injects its ancestors' value for it. Key with a string or an `InjectionKey<T>` (`const key: InjectionKey<string> = Symbol()`). To provide something that changes, provide a ref. A component that provides nothing adds no provider to the tree.

## Stores

`defineStore` and `storeToRefs` are Pinia's, on nsh-vue's refs, with no plugin to install. Import them from `"pinia"`, which a `.vue` file reads as the `nsh-vue/pinia` module (in a `.ts` store file, add `"pinia": "nsh-vue/pinia"` to `nsh.json`'s `resolve.alias`), or from `nsh-vue`, which exports them too:

```ts
// stores.ts
import { computed, ref } from "nsh-vue";
import { defineStore } from "pinia";

export const useCart = defineStore("cart", () => {
  const items = ref<string[]>([]);
  const count = computed(() => items.value.length);
  function add(item: string) {
    items.value.push(item);
  }
  return { items, count, add };
});
```

A component calls `const cart = useCart()` and reads `cart.items`, `cart.count`, `cart.add("pear")`: the store's refs read and write as keys, as in Pinia. `const { count } = storeToRefs(cart)` takes its state and getters apart and keeps them live. An option store takes `{ state, getters, actions }`, with `this` the store in getters and actions. Every store has `$id`, `$patch({ ... })` (nested plain objects merged) or `$patch((store) => ...)`, and, for an option store, `$reset()`.

The store is made when `defineStore` runs, at its module's top level, so its `computed`s and `watch`es belong to no component and live as long as the app. Pinia makes a store on first use, but on NSH a store made then would go away with the component that used it first. One store's setup that calls another's `useStore()` needs that one defined first. There is no `createPinia`, `$subscribe`, `$onAction`, `$state` or plugins.

## Routing

vue-router's everyday API runs on NSH's own navigation: `<RouterView>` is a `NavStack`, so pages push and go back natively (the header's back button, swipe back, Android's back, the browser's back). Import from `"vue-router"`, which a `.vue` file reads as the `nsh-vue/router` module (in a `.ts` file, add `"vue-router": "nsh-vue/router"` to `nsh.json`'s `resolve.alias`), or from `nsh-vue`, which exports it too:

```ts
// router.ts, which App.vue imports (`import "./router"`) so the router is made before the pages show
import { createRouter } from "vue-router";
import { Home, NotFound, User } from "#components"; // without an outDir: import Home from "./Home"

export const router = createRouter({
  routes: [
    { path: "/", component: Home },
    { path: "/users/:id", name: "user", component: User, props: true },
    { path: "/old", redirect: "/" },
    { path: "/:rest(.*)*", component: NotFound },
  ],
});
```

Templates use `<RouterView />` (`flex-1` unless given a `class`) and `<RouterLink to="/users/3">` or `:to="{ name: 'user', params: { id: 3 } }"` without importing them. `<RouterLink>` is NSH's `Link`, with `activeClass` and `exactActiveClass`. In script, `useRouter()` has `push`, `replace`, `back`, `go(-n)`, `resolve`, `currentRoute`, `getRoutes` and `hasRoute`, and `useRoute()` gives `path`, `fullPath`, `name`, `params`, `query`, `hash` and `meta`. A route takes `path`, `component`, `name`, `redirect`, `props: true` and `meta`. A path is made of text segments, `:param`s and a last `:rest(.*)*`.

Where it differs from vue-router:

- **Each navigation is a page.** Pages stay mounted, with their state, while they are in the stack, so going to `/users/2` from `/users/1` makes a new page above the first, and back shows the first as it was. A page's `useRoute()` is its own and never changes; the components the page makes read it too. Outside `<RouterView>`, `useRoute()` follows the page on top.
- **No guards, nested routes or named views.** A native back swipe can't be stopped by `beforeEach` or `onBeforeRouteLeave`, so there are none. For a page that must not be left, NSH's `NavPage` has `popOnBack` and `onBackPress`. `children`, `components`, `alias`, regex params and lazy `() => import()` components are errors.
- **No `history`.** The stack is the history, and `createRouter` takes no `history`. The router made last is the app's; there is no `app.use(router)`.
- **The address follows the page on top.** The router starts at the app's address (`UrlScheme.url()`: the page's on the web, the link that launched the app) when a route matches it, with `/` under it so back goes home, and else at `/`. A link of the app's scheme (`nsh.json` `"schemes"`) opened while it runs pushes its page: `myapp://users/3` is `/users/3`. A link no route matches is ignored. Once the app claims a scheme, a link can open any route with any params, so a page treats its params as untrusted input. On the web, the router replaces the address as the top page changes. That is untested so far: the tests run headless, which has no address bar. On the web, an app served from a sub-path or as `/index.html` starts at the route that path matches, which is the catch-all if there is one.
- A page's root may be a `<NavPage>` for its title and header. NSH drops a `NavPage`'s content when a context provider stands between it and its stack, so a page whose root is a `NavPage` can't call `provide()` or `onErrorCaptured()`. Each of those puts a provider around the page.

