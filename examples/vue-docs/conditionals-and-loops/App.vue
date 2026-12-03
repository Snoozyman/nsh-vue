<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref } from 'vue'

const show = ref(true)
const list = ref([1, 2, 3])
</script>

<template>
<View class="gap-2 p-4">
<Button @press="show = !show"><Text>Toggle List</Text></Button>
<Button @press="list.push(list.length + 1)"><Text>Push Number</Text></Button>
<Button @press="list.pop()"><Text>Pop Number</Text></Button>
<Button @press="list.reverse()"><Text>Reverse List</Text></Button>

<View v-if="show && list.length">
  <Text v-for="item of list">{{ item }}</Text>
</View>
<Text v-else-if="list.length">List is not empty, but hidden.</Text>
<Text v-else>List is empty.</Text>
</View>
</template>
