<script setup lang="ts">
import { Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { nextTick, ref } from "vue";
import Card from "./Card.vue";
import Probe from "./Probe.vue";
import Patterns from "./Patterns.vue";
import Modifiers from "./Modifiers.vue";
import Frozen from "./Frozen.vue";
import Dynamic from "./Dynamic.vue";
import Attrs from "./Attrs.vue";
import Teleported from "./Teleported.vue";
import Moving from "./Moving.vue";
import Errors from "./Errors.vue";
import Stores from "./Stores.vue";
import Routed from "./Routed.vue";
import Tab from "./Tab.vue";
import Tabs from "./Tabs.vue";
import { made } from "./probe";

const shown = ref(true);
const open = ref(false);
const found = ref("not yet");
const field = ref();
const tabs = ref(["One"]);

async function reveal() {
  open.value = true;
  await nextTick();
  found.value = field.value ? "found" : "missing";
}
</script>

<template>
  <View class="gap-2 p-4">
    <Card>
      <Text>Body</Text>
      <template #footer><Probe /></template>
    </Card>
    <Card />
    <Text>Made: {{ made }}</Text>

    <Text v-show="shown">Peekaboo</Text>
    <View v-show="shown" class="flex flex-row"><Text>Flexed</Text></View>
    <Button @press="shown = !shown"><Text>Toggle</Text></Button>

    <Button @press="reveal"><Text>Reveal</Text></Button>
    <Input v-if="open" ref="field" placeholder="Revealed" />
    <Text>Field: {{ found }}</Text>

    <Tabs>
      <Tab v-for="t in tabs" :key="t" :title="t" />
    </Tabs>
    <Tab title="Lone" />
    <Button @press="tabs.push('Two')"><Text>Add tab</Text></Button>

    <Patterns />
    <Modifiers />
    <Frozen />
    <Dynamic />
    <Attrs />
    <Teleported />
    <Moving />
    <Errors />
    <Stores />
    <Routed />
  </View>
</template>
