<script setup>
import { Text, View } from 'nsh'
import { Button, Progress, Slider } from 'nsh/base'
import { ref, onUnmounted, computed } from 'vue'

const duration = ref(15 * 1000)
const elapsed = ref(0)

let lastTime
let handle

const update = () => {
  elapsed.value = performance.now() - lastTime
  if (elapsed.value >= duration.value) {
    cancelAnimationFrame(handle)
  } else {
    handle = requestAnimationFrame(update)
  }
}

const reset = () => {
  elapsed.value = 0
  lastTime = performance.now()
  update()
}

const progressRate = computed(() =>
  Math.min(elapsed.value / duration.value, 1)
)

reset()

onUnmounted(() => {
  cancelAnimationFrame(handle)
})
</script>

<template>
<View class="gap-2 p-4">
<!-- PORT: <progress> runs 0..1; NSH's Progress runs 0..100 -->
<Text>Elapsed Time:</Text><Progress :value="progressRate * 100" class="w-60" trackClass="h-2 overflow-hidden rounded-full bg-muted" indicatorClass="h-full bg-primary" />

<Text>{{ (elapsed / 1000).toFixed(1) }}s</Text>

<View>
  <Text>Duration:</Text> <Slider v-model="duration" :min="1" :max="30000" class="w-60" trackClass="h-6 justify-center" indicatorClass="h-1.5 rounded-full bg-muted" rangeClass="rounded-full bg-primary" thumbClass="size-4 rounded-full border border-primary bg-background" />
  <Text>{{ (duration / 1000).toFixed(1) }}s</Text>
</View>

<Button @press="reset"><Text>Reset</Text></Button>
</View>
</template>
