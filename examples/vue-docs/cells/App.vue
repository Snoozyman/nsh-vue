<script setup>
import { Text, View } from 'nsh'
import Cell from './Cell.vue'
import { cells } from './store.js'

const cols = cells.map((_, i) => String.fromCharCode(65 + i))
</script>

<template>
<View class="p-4">
  <View class="flex-row">
    <Text class="w-8"></Text>
    <Text v-for="c in cols" class="w-24">{{ c }}</Text>
  </View>
  <View v-for="i in cells[0].length" class="flex-row">
    <Text class="w-8">{{ i - 1 }}</Text>
    <Cell v-for="(c, j) in cols" :r="i - 1" :c="j"></Cell>
  </View>
</View>
</template>
