<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const open = ref(true);
const left = ref(0);
const pane = ref(0);
const peek = ref(true);

const fruits = ref([
  { id: 1, name: "Apple" },
  { id: 2, name: "Banana" },
  { id: 3, name: "Cherry" },
]);
const gone = ref(0);
const names = ["Apple", "Banana", "Cherry"];
function dropFirst() {
  fruits.value.shift();
}
function bringBack() {
  // Whichever of the three is missing comes back, under its own key.
  const id = [1, 2, 3].find((i) => !fruits.value.some((f) => f.id === i));
  if (id) fruits.value.push({ id, name: names[id - 1] });
}
function reverse() {
  fruits.value.reverse();
}
</script>

<template>
  <View class="gap-1">
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="open = !open"><Text>Toggle note</Text></Button>
    <Transition enter="fadeInUp" leave="fadeOutDown" @after-leave="left++">
      <Text v-if="open" testID="note" :style="{ padding: 4 }">A note that moves</Text>
    </Transition>
    <Text>Left: {{ left }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="pane = 1 - pane"><Text>Next pane</Text></Button>
    <Transition mode="out-in">
      <Text v-if="pane === 0">First pane</Text>
      <Text v-else>Second pane</Text>
    </Transition>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="peek = !peek"><Text>Toggle peek</Text></Button>
    <Transition appear enter="zoomIn" leave="zoomOut">
      <Text v-show="peek" testID="peek" class="text-sm">Peeking</Text>
    </Transition>
    <View class="flex-row flex-wrap gap-2">
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="dropFirst"><Text>Drop first fruit</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="bringBack"><Text>Bring a fruit back</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="reverse"><Text>Reverse fruits</Text></Button>
    </View>
    <View testID="fruits" class="gap-1 rounded-md bg-muted p-2">
      <TransitionGroup enter="fadeInRight" leave="fadeOutLeft" move="spring" @after-leave="gone++">
        <Text v-for="(fruit, i) in fruits" :key="fruit.id">{{ i + 1 }}. {{ fruit.name }}</Text>
      </TransitionGroup>
    </View>
    <Text>Fruits gone: {{ gone }}</Text>
  </View>
</template>
