<script setup>
import { Text, View } from 'nsh'
import { Input } from 'nsh/base'
import DemoGrid from './Grid.vue'
import { ref } from 'vue'

const searchQuery = ref('')
const gridColumns = ['name', 'power']
const gridData = [
  { name: 'Chuck Norris', power: Infinity },
  { name: 'Bruce Lee', power: 9000 },
  { name: 'Jackie Chan', power: 7000 },
  { name: 'Jet Li', power: 8000 }
]
</script>

<template>
<View class="gap-2 p-4">
<View class="flex-row items-center gap-2">
  <Text>Search</Text> <Input placeholder="Search" v-model="searchQuery" />
</View>
<DemoGrid
  :data="gridData"
  :columns="gridColumns"
  :filter-key="searchQuery">
</DemoGrid>
</View>
</template>
