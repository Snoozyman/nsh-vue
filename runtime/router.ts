// nsh-vue's router, the `nsh-vue/router` module, which a .vue file's
// `"vue-router"` reads (`nsh-vue` exports it too): vue-router's everyday API
// on NSH's own navigation. `<RouterView>` is a `NavStack` (native push and
// back, swipe back, a system header), and each navigation is a page of it.
// Routes are flat, one page each.

import { type Component, computed as nshComputed, context, effect, split, untracked, UrlScheme } from "nsh";
import { createNavStack, Link, NavStack, type NavStackState } from "nsh/base";
import { __class, __frame, __IS_REF as IS_REF, __Provided as Provided, type __Provides as Provides, type Ref } from "./core";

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
  const frame = __frame();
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
