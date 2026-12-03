<script setup>
import { Text, View } from 'nsh'
import { Button, Input, Select } from 'nsh/base'
import { ref, reactive, computed, watch } from 'vue'

const names = reactive(['Emil, Hans', 'Mustermann, Max', 'Tisch, Roman'])
const selected = ref('')
const prefix = ref('')
const first = ref('')
const last = ref('')

const filteredNames = computed(() =>
  names.filter((n) =>
    n.toLowerCase().startsWith(prefix.value.toLowerCase())
  )
)

watch(selected, (name) => {
  [last.value, first.value] = name.split(', ')
})

function create() {
  if (hasValidInput()) {
    const fullName = `${last.value}, ${first.value}`
    if (!names.includes(fullName)) {
      names.push(fullName)
      first.value = last.value = ''
    }
  }
}

function update() {
  if (hasValidInput() && selected.value) {
    const i = names.indexOf(selected.value)
    names[i] = selected.value = `${last.value}, ${first.value}`
  }
}

function del() {
  if (selected.value) {
    const i = names.indexOf(selected.value)
    names.splice(i, 1)
    selected.value = first.value = last.value = ''
  }
}

function hasValidInput() {
  return first.value.trim() && last.value.trim()
}
</script>

<template>
<View class="gap-2 p-4">
<View><Input v-model="prefix" placeholder="Filter prefix" /></View>

<!-- PORT: <select size=5><option v-for> becomes Select's :items -->
<Select v-model="selected" :items="filteredNames.map((name) => ({ value: name, title: name }))" />

<Text>Name:</Text><Input v-model="first" placeholder="Name" />
<Text>Surname:</Text><Input v-model="last" placeholder="Surname" />

<View class="flex-row gap-2">
  <Button @press="create"><Text>Create</Text></Button>
  <Button @press="update"><Text>Update</Text></Button>
  <Button @press="del"><Text>Delete</Text></Button>
</View>
<Text v-for="name in filteredNames">{{ name }}</Text>
</View>
</template>
