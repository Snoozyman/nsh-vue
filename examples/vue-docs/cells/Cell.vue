<script setup>
import { Text, View } from 'nsh'
import { Button, Input } from 'nsh/base'
import { ref } from 'vue'
import { cells, evalCell } from './store.js'

const props = defineProps({
  c: Number,
  r: Number
})

const editing = ref(false)

// PORT: DOM's e.target.value is NSH's e.text (onSubmit)
function update(e) {
  editing.value = false
  cells[props.c][props.r] = e.text.trim()
}
</script>

<template>
<View class="w-24 border border-border">
  <!-- PORT: @vue:mounted focus becomes autoFocus; @change/@blur become @submit -->
  <Input
    v-if="editing"
    :default-value="cells[c][r]"
    auto-focus
    @submit="update"
  />
  <Button v-else @press="editing = true"><Text>{{ evalCell(cells[c][r]) }}</Text></Button>
</View>
</template>
