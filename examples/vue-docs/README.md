# Vue's examples on NSH

All 20 examples on [vuejs.org/examples](https://vuejs.org/examples/), each a folder, run on NSH with nsh-vue. `examples.test.ts` drives each one as a user would and checks what the Vue version shows.

```sh
nsh-vue dev    # every example in one window: pick one in the list
nsh-vue test
```

`App.vue` lists the examples and shows the one picked; nsh-vue compiles it to the entry, `App.tsx`. The tests open each example alone through nsh-vue's `.nsh-vue/mount.tsx`, by its component's name (`counter/App.vue` is `CounterApp`).

The scripts are Vue's, unchanged apart from DOM event reads (`e.target.value` is `e.value`). The templates swap browser tags for NSH's (`<div>` → `<View>`, `<button @click>` → `<Button @press>`, `<select>` → `<Select :items>`). Every other change is marked `PORT:` where it is made:

- `<a @click.prevent>` is a `Button`; `<select multiple>` is left out.
- `<progress>` runs from 0 to 1 and NSH's `Progress` from 0 to 100.
- The tree's double click has no NSH equivalent; `v-show` joins the `v-if`.
- The cells' `<input>` focuses with `auto-focus` and saves on submit.
- `cells/store.js` imports from `"vue"`, which `nsh.json` aliases to `nsh-vue`.
- The modal's `<style>` is classes (`position: fixed` is `fixed inset-0`), its transition NSH motions, the container's scale played on the mask.
- The markdown editor's `marked` and lodash's `debounce` come from npm, which an NSH app cannot import: `markdown/marked.js` is a small `marked` of the same shape, and the debounce a local one. Its `<textarea>` is a multiline `Input`, and `v-html` shows the HTML in NSH's `TextView`.
- The fetching-data radios are NSH's `Radio`s, checked and changed by hand, with a dot of the app's own; its links are `Link`s. The test answers GitHub's API with `open`'s `network`, so it needs no network.
- The list transition's CSS classes are NSH motions with the same curve and duration, its `.fade-move` a layout animation, and lodash's `shuffle` a local one. A leaving row keeps its place until it has left.
- The SVG graph and the circle drawer draw on NSH's `Canvas` (`:draw`), with the colors of their `style.css`: the polygon is a `Path2D` of the same points, and the axis labels and the circle drawer's tip are `Text`s placed over the canvas. The circles hear no events of their own, so a press on the canvas finds the circle under it, as the drawer's `onClick` already does; `@contextmenu.prevent` is `@press.right`, and a press says where it landed as `position`, not `clientX`. `<pre>` is a monospaced `Text`.

The examples are from [vuejs/docs](https://github.com/vuejs/docs) (`src/examples`), © Yuxi (Evan) You and Vue documentation contributors, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), and changed as described above.
