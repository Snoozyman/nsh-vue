import { expect, test } from "nsh/test";
import { createRouter, type RouteRecordRaw } from "nsh-vue";

const Page = () => null;

test("resolve reads a path's params, query and hash, and builds a named route's path", () => {
  const router = createRouter({
    routes: [
      { path: "/", component: Page },
      { path: "/users/:id/posts/:post", name: "post", component: Page, meta: { auth: true } },
      { path: "/files/:rest(.*)*", component: Page },
    ],
  });
  const at = router.resolve("/users/a%20b/posts/9?tab=x&q=1%2B1#top");
  expect(at.params).toEqual({ id: "a b", post: "9" });
  expect(at.query).toEqual({ tab: "x", q: "1+1" });
  expect(at.hash).toBe("#top");
  expect(at.name).toBe("post");
  expect(at.meta).toEqual({ auth: true });
  expect(router.resolve({ name: "post", params: { id: "a/b", post: 2 }, query: { n: 1 } }).fullPath).toBe("/users/a%2Fb/posts/2?n=1");
  expect(router.resolve("/files/a/b/c.txt").params).toEqual({ rest: "a/b/c.txt" });
  expect(() => router.resolve("/users/1")).toThrow('no route matches "/users/1"');
  expect(() => router.resolve({ name: "post", params: { id: 1 } })).toThrow("needs the param `post`");
  expect(() => router.resolve("users")).toThrow('a path starts with "/"');
  expect(router.hasRoute("post")).toBe(true);
});

test("createRouter refuses what NSH's stack can't do, and says why", () => {
  const make = (routes: RouteRecordRaw[], extra = {}) => () => createRouter({ routes, ...extra });
  expect(make([{ path: "/", component: Page }], { history: {} })).toThrow("takes no `history`");
  expect(make([{ path: "/", component: Page, children: [] } as RouteRecordRaw])).toThrow("nested routes are not supported");
  expect(make([{ path: "/", component: Page, beforeEnter: () => true } as RouteRecordRaw])).toThrow("guards are not supported");
  expect(make([{ path: "/:id(\\d+)", component: Page }])).toThrow("other patterns are not supported");
  expect(make([{ path: "/" }])).toThrow("a route has a `component` or a `redirect`");
  expect(make([{ path: "/a", component: Page }])).toThrow("no route matches `/`");
  expect(make([{ path: "/", redirect: "/b" }, { path: "/b", redirect: "/" }])).toThrow("go round in circles");
});
