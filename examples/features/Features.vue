<script setup lang="ts">
import { Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { computed, nextTick, ref } from "vue";
import Card from "./Card.vue";
import Probe from "./Probe.vue";
import Patterns from "./Patterns.vue";
import Modifiers from "./Modifiers.vue";
import Frozen from "./Frozen.vue";
import Keyed from "./Keyed.vue";
import SignIn from "./SignIn.vue";
import Dynamic from "./Dynamic.vue";
import Attrs from "./Attrs.vue";
import Teleported from "./Teleported.vue";
import Moving from "./Moving.vue";
import Kept from "./Kept.vue";
import Lifecycle from "./Lifecycle.vue";
import Suspended from "./Suspended.vue";
import Refs from "./Refs.vue";
import Updated from "./Updated.vue";
import Section from "./Section.vue";
import Badge from "./Badge.vue";
import Errors from "./Errors.vue";
import Stores from "./Stores.vue";
import Routed from "./Routed.vue";
import Tab from "./Tab.vue";
import Tabs from "./Tabs.vue";
import { lifecycle, made, updates } from "./probe";

const shown = ref(true);
const open = ref(false);
const found = ref("not yet");
const field = ref();
const heardLifecycle = computed(() => lifecycle.value.join(", "));
const names = ["One", "Two", "Three", "Four"];
const tabs = ref(["One"]);
const clicks = ref(0);

async function reveal() {
  open.value = true;
  await nextTick();
  found.value = field.value ? "found" : "missing";
}
</script>

<template>
  <View class="gap-4 p-4">
    <View class="gap-1">
      <Text class="text-2xl font-semibold">nsh-vue features</Text>
      <Text class="text-sm text-muted-foreground">Each card is one Vue feature running on NSH's native views. Press the buttons to see it work.</Text>
    </View>

    <Section title="Slots" caption="A card shows its fallback when the parent passes nothing, and $slots says whether a footer was passed, without making its content.">
      <View class="flex-row gap-2">
        <Card class="flex-1">
          <Text>Body</Text>
          <template #footer><Probe /></template>
        </Card>
        <Card class="flex-1" />
      </View>
      <Text class="text-sm text-muted-foreground">Made: {{ made }}</Text>
    </Section>

    <Section title="Tabs: provide and inject" caption="NSH's tab list keeps no state. Tabs provides which tab is selected, and each Tab, passed in as slot content, injects it to show itself selected.">
      <Tabs label="Sections">
        <Tab v-for="t in tabs" :key="t" :title="t" />
      </Tabs>
      <Tab title="Lone" />
      <Button v-if="tabs.length < names.length" class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="tabs.push(names[tabs.length])"><Text>Add tab</Text></Button>
    </Section>

    <Section title="v-show, template refs and nextTick" caption="v-show hides without remaking. After nextTick, the element a v-if just made has its ref.">
      <Text v-show="shown">Peekaboo</Text>
      <View v-show="shown" class="flex flex-row"><Text>Flexed</Text></View>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="shown = !shown"><Text>Toggle</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="reveal"><Text>Reveal</Text></Button>
      <Input v-if="open" ref="field" placeholder="Revealed" class="rounded-md border border-input px-3 py-2" />
      <Text>Field: {{ found }}</Text>
    </Section>

    <Section title="v-for patterns" caption="Destructured rows with defaults, following the item when it changes.">
      <Patterns />
    </Section>

    <Section title="Event modifiers" caption=".once fires once and .shift only with Shift held. Focus the card and press Ctrl+Enter or Esc for the key modifiers.">
      <Modifiers />
    </Section>

    <Section title="v-once and v-memo" caption="v-once reads its values once; v-memo reads them again only when its dependencies change.">
      <Frozen />
    </Section>

    <Section title=":key outside v-for" caption="A new key makes the element again, with fresh state: Restart sets the ticker's taps back to 0; Change label changes only the text.">
      <Keyed />
    </Section>

    <Section title="v-if narrows its name" caption="In a v-if=&quot;user&quot; branch, user is typed without null, so user.name checks.">
      <SignIn />
    </Section>

    <Section title="Dynamic components" caption="<component :is> is made again when `is` changes, not when a prop does.">
      <Dynamic />
    </Section>

    <Section title="Fallthrough attributes" caption="class, testID and listeners a component does not declare go to its root element.">
      <Attrs />
    </Section>

    <Section title="Teleport" caption="Teleport to body shows its children above the page, unclipped; :disabled keeps them in place. to=&quot;#notes&quot; shows them at the end of the View with id=&quot;notes&quot;.">
      <Teleported />
    </Section>

    <Section title="Transition and TransitionGroup" caption="NSH's native motions as elements enter and leave. A leaving element stays until its motion ends; list rows slide to their new places.">
      <Moving />
    </Section>

    <Section title="Destructured props and style strings" caption="const { label, count = 0 } = defineProps() reads each prop where it is used, so the badge follows its count; a style string, padding: 6px, is a style object.">
      <View class="flex-row flex-wrap items-center gap-2">
        <Badge label="Clicks" :count="clicks" tone="primary" />
        <Badge label="Idle" />
        <Button class="rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="clicks++"><Text>Click the badge</Text></Button>
      </View>
    </Section>

    <Section title="Lifecycle and async components" caption="onBeforeMount runs after the setup, onBeforeUpdate as a change reaches the template; defineAsyncComponent loads a component when it first shows; useModel is defineModel from the props.">
      <Lifecycle />
      <Text class="text-sm text-muted-foreground">Heard: {{ heardLifecycle }}</Text>
    </Section>

    <Section title="Suspense and async setup" caption="A <script setup> that awaits shows once its setup resolves; inject and onMounted still work after the await. Suspense shows its fallback until every async setup below it is ready.">
      <Suspended />
    </Section>

    <Section title="KeepAlive" caption="Each pane stays made while the other shows, with its count; onActivated and onDeactivated hear it show and hide.">
      <Kept />
    </Section>

    <Section title="Template refs" caption="useTemplateRef ties a ref to its key in the template; in a v-for row, the ref holds every row's element.">
      <Refs />
    </Section>

    <Section title="onUpdated" caption="Runs after the component shows a change: once per turn, however many values changed, and not on the first render.">
      <Updated />
      <Text class="text-sm text-muted-foreground">Updates: {{ updates }}</Text>
    </Section>

    <Section title="Errors" caption="onErrorCaptured catches what a component below throws; returning false stops it there.">
      <Errors />
    </Section>

    <Section title="Stores" caption="defineStore and storeToRefs: Pinia's API on nsh-vue's refs. A store outlives the component that used it first.">
      <Stores />
    </Section>

    <Section title="Router" caption="vue-router's API on NSH's navigation stack: each navigation is a page with its own route.">
      <Routed />
    </Section>
  </View>
</template>
