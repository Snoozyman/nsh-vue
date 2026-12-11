import { createRouter } from "vue-router";
import { About, Home, NotFound, UserPage } from "#components";

/** The app's router: App.vue imports it, so it is made before the pages show. */
export const router = createRouter({
  routes: [
    { path: "/", component: Home },
    { path: "/users/:id", component: UserPage, props: true },
    { path: "/about", name: "about", component: About },
    { path: "/old", redirect: "/about" },
    { path: "/:rest(.*)*", component: NotFound },
  ],
});
