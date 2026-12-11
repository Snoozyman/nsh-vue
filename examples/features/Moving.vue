<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const open = ref(true);
const left = ref(0);
const pane = ref(0);
const peek = ref(true);
</script>

<template>
  <View class="gap-1">
    <Button @press="open = !open"><Text>Toggle note</Text></Button>
    <Transition enter="fadeInUp" leave="fadeOutDown" @after-leave="left++">
      <Text v-if="open" testID="note" :style="{ padding: 4 }">A note that moves</Text>
    </Transition>
    <Text>Left: {{ left }}</Text>
    <Button @press="pane = 1 - pane"><Text>Next pane</Text></Button>
    <Transition mode="out-in">
      <Text v-if="pane === 0">First pane</Text>
      <Text v-else>Second pane</Text>
    </Transition>
    <Button @press="peek = !peek"><Text>Toggle peek</Text></Button>
    <Transition appear enter="zoomIn" leave="zoomOut">
      <Text v-show="peek" testID="peek" class="text-sm">Peeking</Text>
    </Transition>
  </View>
</template>
