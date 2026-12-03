<script setup>
import { Text, View } from 'nsh'
import { Checkbox, Input, Radio, RadioGroup, Select } from 'nsh/base'
import { ref } from 'vue'

const text = ref('Edit me')
const checked = ref(true)
const checkedNames = ref(['Jack'])
const picked = ref('One')
const selected = ref('A')
</script>

<template>
<View class="gap-2 p-4">
<Text class="text-xl font-semibold">Text Input</Text>
<Input v-model="text" />
<Text>{{ text }}</Text>

<Text class="text-xl font-semibold">Checkbox</Text>
<Checkbox v-model="checked"><Text>Checked: {{ checked }}</Text></Checkbox>

<Text class="text-xl font-semibold">Multi Checkbox</Text>
<Checkbox value="Jack" v-model="checkedNames"><Text>Jack</Text></Checkbox>
<Checkbox value="John" v-model="checkedNames"><Text>John</Text></Checkbox>
<Checkbox value="Mike" v-model="checkedNames"><Text>Mike</Text></Checkbox>
<Text>Checked names: {{ checkedNames }}</Text>

<Text class="text-xl font-semibold">Radio</Text>
<RadioGroup>
<Radio value="One" v-model="picked"><Text>One</Text></Radio>
<Radio value="Two" v-model="picked"><Text>Two</Text></Radio>
</RadioGroup>
<Text>Picked: {{ picked }}</Text>

<!-- PORT: <option> children become Select's :items -->
<Text class="text-xl font-semibold">Select</Text>
<Select v-model="selected" placeholder="Please select one" :items="[{ value: 'A', title: 'A' }, { value: 'B', title: 'B' }, { value: 'C', title: 'C' }]" />
<Text>Selected: {{ selected }}</Text>
<!-- PORT: <select multiple> dropped: NSH's multi-choice control is Combobox -->
</View>
</template>
