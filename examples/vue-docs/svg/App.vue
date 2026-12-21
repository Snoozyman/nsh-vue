<script setup>
import { Text, View } from 'nsh'
import { Button, Input, Slider } from 'nsh/base'
import PolyGraph from './PolyGraph.vue'
import { ref, reactive } from 'vue'

const newLabel = ref('')
const stats = reactive([
  { label: 'A', value: 100 },
  { label: 'B', value: 100 },
  { label: 'C', value: 100 },
  { label: 'D', value: 100 },
  { label: 'E', value: 100 },
  { label: 'F', value: 100 }
])

function add() {
  // PORT: a press has no form to submit, so no e.preventDefault()
  if (!newLabel.value) return
  stats.push({
    label: newLabel.value,
    value: 100
  })
  newLabel.value = ''
}

function remove(stat) {
  if (stats.length > 3) {
    stats.splice(stats.indexOf(stat), 1)
  } else {
    alert("Can't delete more!")
  }
}
</script>

<template>
<View class="gap-2 p-4">
<PolyGraph :stats="stats"></PolyGraph>

<!-- controls -->
<View v-for="stat in stats" class="flex-row items-center gap-2">
  <Text class="w-5">{{stat.label}}</Text>
  <!-- PORT: <input type="range"> is NSH's Slider -->
  <Slider v-model="stat.value" :min="0" :max="100" class="w-40" :accessibilityLabel="stat.label" trackClass="h-6 justify-center" indicatorClass="h-1.5 rounded-full bg-muted" rangeClass="rounded-full bg-primary" thumbClass="size-4 rounded-full border border-primary bg-background" />
  <Text class="w-8">{{stat.value}}</Text>
  <Button @press="remove(stat)" :accessibilityLabel="`Remove ${stat.label}`"><Text>X</Text></Button>
</View>

<!-- PORT: <form> is a View -->
<View class="flex-row items-center gap-2">
  <Input placeholder="New stat" v-model="newLabel" />
  <Button @press="add"><Text>Add a Stat</Text></Button>
</View>

<!-- PORT: <pre id="raw"> is a monospaced Text -->
<Text class="font-mono text-sm">{{ stats }}</Text>
</View>
</template>
