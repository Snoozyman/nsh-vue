<script setup>
import { Scroll, View } from 'nsh'
import { Input } from 'nsh/base'
import { ref, computed } from 'vue'
import { marked } from './marked.js'

// PORT: Vue's example takes `debounce` from lodash-es; this is the same
// trailing debounce.
function debounce(fn, wait) {
  let timer
  return (...args) => {
    clearTimeout(timer)
    timer = setTimeout(() => fn(...args), wait)
  }
}

const input = ref('# hello')

const output = computed(() => marked(input.value))

const update = debounce((e) => {
  input.value = e.value
}, 100)
</script>

<template>
<!-- PORT: `height: 100vh` is a fixed height, as the example shows in a list of them; the textarea is a multiline Input, its `@input` NSH's `@change` -->
<View class="h-[480px] flex-row">
  <Input multiline :value="input" @change="update" class="h-full w-1/2 border-r border-[#ccc] bg-[#f6f6f6] p-5 font-mono text-sm" />
  <!-- PORT: the output's `overflow: auto` is a Scroll; v-html shows the HTML in NSH's TextView -->
  <Scroll class="h-full w-1/2 px-5">
    <View v-html="output" />
  </Scroll>
</View>
</template>
