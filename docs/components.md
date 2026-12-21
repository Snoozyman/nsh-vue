# Writing components

How Vue's components and templates map to NSH. Back to the [README](../README.md).

## How it maps to NSH

| Vue | NSH |
|---|---|
| `ref` | signal |
| `computed` | `computed` |
| `v-if`, `v-else-if`, `v-else` | `<If>` |
| `v-for` | `<Each>` (use a `<List>` with a scoped slot for long lists) |
| `@press` | `onPress` |
| `v-model` on `Input` | `value` + `onChange` |
| `<slot>` | `children` |
| `v-show` | the `hidden` class |
| `provide`, `inject` | `context` |
| `emit("change", x)` | the `onChange` prop of the component |
| `onUnmounted` | `cleanup` |
| `onErrorCaptured` | `ErrorBoundary` around each component below |
| `defineProps` | props, read live as `props.title`, or taken apart (`const { title } = defineProps()`) |
| `{{ text }}` | text inside `<Text>` |

## Components

- `defineProps<{ title: string; count?: number }>()` or `defineProps(["title"])`. Read each prop as `props.title`.
- `withDefaults(defineProps<Props>(), { count: 0 })` gives defaults for props the parent leaves out.
- `defineEmits<{ change: [value: number] }>()` or `defineEmits(["change"])`. `emit("change", 3)` calls the parent's `@change` listener. The listener prop is `onChange`. `update:modelValue` becomes `onUpdateModelValue`.
- `defineModel<string>()` (prop `modelValue`) or `defineModel<boolean>("open")`. Writing `model.value = x` notifies the parent's `v-model`. Without a `v-model` from the parent, the component keeps the value itself.
- Attributes fall through as in Vue. What the parent passes that the component does not declare (as a prop, a slot, a model or an event) goes to its root element: `class` joins the root's classes, `style` its style, and the rest (`testID`, `@press`, any prop) are passed on. A template with several roots, a `v-for` or a `<slot>` at its root takes none. `$attrs` in the template and `useAttrs()` in the script give them, live. `defineOptions({ inheritAttrs: false })` keeps them off the root, to place them with `v-bind="$attrs"`.
- nsh-vue reads what the component declares from `defineProps`: its type argument (an object type, or an interface or type of the same file, with what it extends), or its array or object. When the type comes from another file it cannot name its keys: only `class` and `style` fall through, and `$attrs` is an error.
- In `nsh-vue check`, a parent may pass a typed component the props of its root element (a root `<View>`: `testID`, `@press`, …) as attributes.
- `defineOptions` reads `inheritAttrs`; its other options, and `defineSlots`, are accepted and ignored.
- `defineExpose`, and a `ref` on a `.vue` component, are errors: nsh-vue gives a parent no handle on a child component. Pass props down and emit events up.

The props can be taken apart as in Vue 3.5:

```vue
<script setup lang="ts">
const { title, count = 0, tone: color = "muted" } = defineProps<{ title: string; count?: number; tone?: string }>();
const summary = computed(() => `${title}: ${count}`); // follows both props
</script>
```

Each name reads its prop where it is used (`title` is `props.title`), so it follows the prop, in the script and the template. A default is the prop's default, as `withDefaults` gives it; `tone: color` reads the prop `tone` as `color`. As in Vue, the names cannot be assigned, and `watch(title, …)` is an error: watch a getter, `watch(() => title, …)`. One level only (`const { a: { b } }` is an error), and no rest (`...others`): read `$attrs`, or name the props.


A `<script setup>` may `await` at its top, as in Vue:

```vue
<script setup lang="ts">
const user = await loadUser(id); // the component shows once this resolves
const theme = inject("theme"); // still this component's, after the await
onMounted(() => …);
</script>
```

The component shows nothing until its setup resolves, then its template. After each `await`, the code that follows is still the component's, as Vue's compiler makes it: `inject`, `provide`, `onMounted`, `watch` and the other hooks work there. A `catch` around an `await` that rejects is the component's too. A setup that rejects goes to `onErrorCaptured`. `for await` at the top is an error; an `await` inside a function of the setup waits in that function only. Wrap async components in `<Suspense>` to show one fallback while they load.
## Template

- Refs are unwrapped: write `count`, not `count.value`. Props are reachable by name (`{{ title }}`) or as `props.title`. `$props` is the props object, `$attrs` the attributes and `$emit(...)` emits.
- `{{ expr }}` and text must be inside `<Text>`. A value shows as Vue shows it: `true` and `false` as words, a list or an object as indented JSON, nothing for `null`.
- Tags are PascalCase (`<View>`), or kebab or lowercase (`<my-row>`), which become `MyRow`. Multiple root nodes are allowed.
- `:prop="expr"` binds a live prop. `prop="text"` passes a string. A bare attribute (`disabled`) is `true`. Kebab-case prop names are camelized (`:read-only` becomes `readOnly`). `v-bind="obj"` spreads an object.
- `class="..."` takes static Tailwind classes. `:class` takes a string, array or object (`{ 'bg-primary': on }`) and merges with the static class.
- `:style="{ opacity: busy ? 0.5 : 1 }"` is an NSH style object. Numbers are points. A static `style="padding: 4px; color: red"` is one too: each declaration a camelCase key, `4px` and `4` the number 4, other values (`red`, `50%`) strings. `nsh-vue check` says which keys and values NSH does not take. CSS variables (`--gap`) and `!important` are errors. A `:style` beside it merges after it.
- Events: `@press="onPress"` or `v-on:press` becomes `onPress`. Any event name works (`@open-change` becomes `onOpenChange`). Inline statements receive `$event`: `@change="text = $event.value"`, `@press="count++"`. Each handler takes one event object. `@keydown` and `@keyup` on NSH elements are its `onKeyDown` and `onKeyUp`.
- Event modifiers:

  | Modifier | On NSH |
  |---|---|
  | `.once` | The listener runs the first time only, per element (each `v-for` row its own). |
  | `.enter`, `.tab`, `.delete`, `.esc`, `.space`, `.up`, `.down`, `.left`, `.right`, any key (`.page-down`, `.a`) | On `@key-down` and `@key-up`: the listener runs for that key (`KeyEvent.key`). |
  | `.ctrl`, `.alt`, `.shift`, `.meta`, `.exact` | The listener runs while those keys are held, read from the event's `modifiers`: key events and a `View`'s `@press`. A control that passes no event (`nsh/base`'s `Button`) never runs it. |
  | `.stop` | On touch events, `stopPropagation()`. A press already stops at the view pressed, and NSH's other events reach their listener alone; on key events, which reach every listening view around the focused one, it is an error. With no handler (`@press.stop`), the element takes the press, so the views around it do not hear it. |
  | `.prevent` | Nothing: NSH's events have no default action. On key events it is an error: mount a `captureKeys` policy. |
  | `.left`, `.right`, `.middle` on `@press` | As Vue's `@click.right` hears `contextmenu`: `@press.right` is NSH's `@context-menu` (a right click, Control-click on Apple platforms, or the keyboard's menu key), `@press.middle` its `@aux-click` for the middle button. A press is the left button's already. |
  | `.left`, `.right`, `.middle` on `@mouse-up` and `@aux-click` | The listener runs for that button (`e.button`). |
  | `.passive` | Nothing: NSH's listeners never block scrolling. |

  `.self` is an error: NSH's events do not say which view they began on, and a press on an inner view that hears no press reaches the outer one. Give the inner views a bare `@press.stop` instead. `.capture` is an error (NSH's events have no capture phase), and so is `.native` (gone in Vue 3). Two listeners of one event (`@key-down.enter` and `@key-down.esc`) both run.
- `v-if`, `v-else-if` and `v-else` become `<If>`. The branch is built when its truthiness flips and keeps its state while shown. When the condition is one name (`v-if="user"`), the branch reads it through `<If>`'s accessor of its value, typed without `null` and `undefined`, so `user.name` checks as in Vue. Assigning the name (`@press="user = null"`) still assigns it. A longer condition (`user && open`) narrows nothing.
- `v-show="open"` keeps the element made and hides it while `open` is false: it adds NSH's `hidden` class (`display: none`) after the element's other classes. On a `.vue` component, the class falls through to its root element, so it hides that (a component with several roots, or `inheritAttrs: false`, does not take it). On a `<template>` it is an error.
- `v-html="html"` shows the HTML as the element's content, in NSH's `TextView` from `nsh/base`: native text in blocks (headings, paragraphs, lists, quotes, links, tables, code), as a reader shows a page. There is no CSS and no script, so nothing in the HTML runs. As in Vue it replaces what the element holds, so give the element nothing else. Put it on a `<View>`: on a `<Text>` or a `.vue` component it is an error. For Markdown, skip the HTML: `<TextView :markdown="text" />` reads it directly.
- `v-for` takes `item in items`, `(item, index) in items`, `item of items` and `n in 5` (1 to 5). Give `:key="item.id"` when items are replaced by new objects. The item can be taken apart as in Vue: `({ id, user: { name }, tags = [] }, i) in users`, `[first, ...others] in rows`. Each name reads its part of the item where it is used, so a row still follows a change to its item; like the item, the names cannot be assigned.
- `:key` outside a `v-for` makes the element again when the key changes, with fresh state, as in Vue: `<Chart :key="userId" />` starts over for each user. It compiles to an `<Each>` over the one key. Under `<Transition>` it is an error: show the element with `v-if`.
- `v-model` depends on the element:

  | Element | Binds | Listener |
  |---|---|---|
  | `Input`, `Select`, `Slider`, `NumberInput`, `DatePicker`, `Combobox` (from `nsh` or `nsh/*`) | `value` | `onChange` |
  | `Switch`, `Checkbox`, `Radio` | `checked` | `onChange` |
  | `Toggle` | `pressed` | `onChange` |
  | A `.vue` component | `modelValue` | `onUpdateModelValue` |

  A `Checkbox` with a `value` binds as in Vue: `<Checkbox value="Jack" v-model="names">` is checked while the array `names` holds `"Jack"`, and checking it adds it. A `Radio` with a `value` is checked while the model is that value, and picks it.

  `v-model:checked="x"` names the prop explicitly. On a `.vue` component, `v-model:title="t"` binds `title` and `onUpdateTitle`.
- `<component :is="current" :title="t" />` shows the component `current` holds (a `shallowRef` of an imported component), with the other props and listeners. It is made again when `current` changes, and only then; `null` shows nothing. `is="Row"` (no colon) is the component `Row` in scope. A string in `:is` names one of the setup's components, imported or made there, as Vue resolves a registered one: `:is="'Row'"`, or `'my-row'` for `Row`; a name the setup does not have is an error when it shows.
- `<KeepAlive>` around a `<component :is>` keeps each component it showed made, hidden while another shows, with its state: switching back shows it as it was. `include` and `exclude` pick components by name (a component is named after its file: `Settings.vue` is `Settings`), as a comma list, a regular expression or an array; `:max="3"` keeps that many, dropping the one shown longest ago. Each kept component sits in a view of its own that grows as a `flex-1` child would. In it, `onActivated` and `onDeactivated` hear the component show and hide; a component `include` and `exclude` leave out hears neither, as in Vue. The compiler writes each name into its file as a string (`__name`), which a minifier leaves alone. `<KeepAlive>` around a `v-if` chain or a `<RouterView>` is an error.
- `<Teleport to="body">` shows its children above the page, outside every parent's layout and clipping, through NSH's `Overlay`: a toast, a popover, a full-screen sheet. They stay the component's children for everything else (provide/inject, events, lifetime). `:disabled="x"` keeps them in place. `to="#notes"` shows them at the end of the `<View id="notes">` (or `<ScrollView id>`), after what that view holds and what went there before; NSH's views have no `id`, so on a `View` it names a teleport target and nothing else. The target may be made before or after the `<Teleport>` (Vue's `defer` is accepted); with two such views at once, the first made takes them, as `querySelector` finds the first. `:to` may be bound to either; the view's `id` is written as it is (`:id` on a `View` is an error). Other selectors are errors. For a modal dialog use `Dialog` from `nsh/base`, which also traps focus and closes on Escape.
- `<Suspense>` shows its `#fallback` until every async setup below it (a `<script setup>` that awaits) has resolved, then its content, as in Vue. The content is made at once and hidden meanwhile; content with no async setup shows at once, without `@pending` or `@fallback`. After that it stays: an async component made later shows nothing until it is ready, without the fallback. `@pending`, `@fallback` and `@resolve` are heard as in Vue. It makes a view of its own that grows as a `flex-1` child would. `timeout` and `suspensible` are errors.
- `<Transition enter="fadeInUp" leave="fadeOut">` animates its child in and out with NSH's motions (the names of `motions`, or `:enter` a `MotionSpec` of your own), played natively. Its child is one element with `v-if` or `v-show`, or a `v-if`/`v-else` chain with `mode="out-in"`. A child that leaves stays until its motion ends, and comes back from there if it is wanted again meanwhile. `appear` plays `enter` on the first render too, and `@after-leave` runs once a child has left. The motion moves the element itself (its style takes the motion's opacity and transform last), so the layout around it does not change. Reduced motion is honored: the motions land at once. Around a `.vue` component, the motion moves the component's root element, through its fallthrough `style`; a component with `inheritAttrs: false` or several root elements gives the motion nothing to move. `name` gives the motions that play what the CSS of Vue's guide does for that name: `fade` (fadeIn, fadeOut), `slide-fade` and `list` (fadeInRight, fadeOutRight), `slide-up` (fadeInUp, fadeOutUp), `slide-down`, `zoom` and `scale` (zoomIn, zoomOut), `pop`, `bounce` (bounceIn, zoomOut); an `enter` or `leave` beside it wins. Other names, the `*-class` props and the JavaScript hooks are errors.
- `<TransitionGroup enter="fadeInRight" leave="fadeOutLeft">` does the same for each row of the one `v-for` in it, which needs a `:key`. A row that leaves stays where it was, showing its last item, until its motion ends, and comes back from there if its key returns meanwhile. `appear` and `@after-leave` (once per row) are `<Transition>`'s. The other rows slide to their new places with a layout animation: `move="spring"` (or `linear`, or the default `easeInEaseOut`), `:move` a `LayoutAnimationConfig`, `:move="false"` for none. That layout animation is NSH's `LayoutAnimation.configureNext`, so other views that change in the same commit move with it. In Vue the leaving row is taken out of the layout at once and the rows below close up while it fades; here they close up once it has left. `tag="View"` makes the element the rows go in, which takes the group's other attributes (`class`, `testID`, `:style`), as in Vue; without it the group makes no element of its own, so put it in the `<View>` its rows go in. `name` is `<Transition>`'s; `move-class` is an error.
- `v-text="expr"` sets the element's text child.
- `v-once` reads each value of the element and what is in it once: its bindings never run again, though its event handlers still run. `v-memo="[a, b]"` reads them again only when one of the dependencies changes value, as Vue compares them; on a `v-for` row (`v-memo="[item.id === selected]"`) each row has its own.
- `ref="input"` gives the element's NSH ref (`input.value?.focus()`, types such as `InputRef` and `ViewRef` from `"nsh/types"`) to `const input = useTemplateRef("input")`, as in Vue 3.5, whose key need not be the ref's name, or to `const input = ref()`. On an element of a `v-for` row, the ref holds every row's element, in an array; a row's leaves with it. `:ref="(el) => ..."` calls the function with the element. The key is tied at compile time, so call `useTemplateRef` with a string literal in `<script setup>` itself (`const input = useTemplateRef("input")`), not in a composable. `ref` on a `.vue` component is an error: a parent gets no handle on a child.
- Slots: `<slot />` renders `props.children`. `<slot name="header" />` renders the `header` prop. Content inside `<slot>` is the fallback, shown when the parent passes nothing. On the parent side, children of a component tag are its default slot. `<template #header>...</template>` passes the `header` prop. `<template #default="row">` passes a scoped slot, whose arguments are what NSH passes.
- A `<slot>` takes `v-if`, `v-else-if`, `v-else` and `v-for` like an element: `<slot v-if="open" name="header" />`. `v-bind="row"` passes an object's props to a scoped slot, with any `:prop` beside it.
- `$slots.header` (`$slots.default` for the default slot) is a function when the parent passed that slot, else `undefined`, so `<View v-if="$slots.footer"><slot name="footer" /></View>` shows the wrapper only for a footer. Asking does not make the slot's content; calling it (`$slots.footer()`) does. In the script, `useSlots()` gives the same object.

