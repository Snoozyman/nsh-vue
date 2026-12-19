<!--
Vue's list-transition example: rows enter, leave and move through
<TransitionGroup>.
-->

<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref } from 'vue'

// PORT: Vue's example takes `shuffle` from lodash-es; this is the same shuffle (Fisher–Yates).
function _shuffle(list) {
  const out = list.slice()
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1))
    ;[out[i], out[j]] = [out[j], out[i]]
  }
  return out
}

// PORT: the CSS's `.fade-enter-from` / `.fade-leave-to` (opacity 0,
// scaleY(0.01) translate(30px, 0)) over 0.5s cubic-bezier(0.55, 0, 0.1, 1),
// as NSH motions.
const timing = { duration: 500, easing: [0.55, 0, 0.1, 1] }
const fadeIn = { ...timing, keyframes: { opacity: [0, 1], scaleY: [0.01, 1], translateX: [30, 0] } }
const fadeOut = { ...timing, keyframes: { opacity: [1, 0], scaleY: [1, 0.01], translateX: [0, 30] } }
// PORT: `.fade-move`'s transition, as the layout animation the other rows slide with.
const move = { duration: 500, update: { type: 'bezier', bezier: [0.55, 0, 0.1, 1] } }

const getInitialItems = () => [1, 2, 3, 4, 5]
const items = ref(getInitialItems())
let id = items.value.length + 1

function insert() {
  const i = Math.round(Math.random() * items.value.length)
  items.value.splice(i, 0, id++)
}

function reset() {
  items.value = getInitialItems()
}

function shuffle() {
  items.value = _shuffle(items.value)
}

function remove(item) {
  const i = items.value.indexOf(item)
  if (i > -1) {
    items.value.splice(i, 1)
  }
}
</script>

<template>
<View class="gap-2 p-4">
<View class="flex-row gap-2">
  <Button @press="insert"><Text>insert at random index</Text></Button>
  <Button @press="reset"><Text>reset</Text></Button>
  <Button @press="shuffle"><Text>shuffle</Text></Button>
</View>

<!-- PORT: tag="ul" class="container" is the View around it; name="fade"'s
     CSS classes are NSH's motions and :move's layout animation. A leaving
     row keeps its place until it has left, where Vue's `position: absolute`
     takes it out of the flow at once. -->
<View>
  <TransitionGroup :enter="fadeIn" :leave="fadeOut" :move="move">
    <!-- PORT: the row's "x" says which item it removes to screen readers. -->
    <View v-for="item in items" class="h-[30px] flex-row items-center justify-between border border-border bg-muted px-2" :key="item">
      <Text>{{ item }}</Text>
      <Button :accessibilityLabel="`remove ${item}`" @press="remove(item)"><Text>x</Text></Button>
    </View>
  </TransitionGroup>
</View>
</View>
</template>
