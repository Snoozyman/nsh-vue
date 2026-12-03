<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref } from 'vue'

const message = ref('Hello World!')
const isRed = ref(true)
const color = ref('green')

function toggleRed() {
  isRed.value = !isRed.value
}

function toggleColor() {
  color.value = color.value === 'green' ? 'blue' : 'green'
}
</script>

<template>
<View class="gap-2 p-4">
<Text :title="message">
  Hover your mouse over me for a few seconds to see my dynamically bound title!
</Text>
<!-- PORT: a paragraph with @click becomes a Button around the Text; class `red` is the Tailwind text-red-500 -->
<Button @press="toggleRed">
  <Text :class="{ 'text-red-500': isRed }">This should be red... but click me to toggle it.</Text>
</Button>
<Button @press="toggleColor">
  <Text :style="{ color }">This should be green, and should toggle between green and blue on click.</Text>
</Button>
</View>
</template>
