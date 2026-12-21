<script setup>
import { Text, View } from 'nsh'
import { Link, Radio, RadioGroup } from 'nsh/base'
import { ref, watchEffect } from 'vue'

const API_URL = `https://api.github.com/repos/vuejs/core/commits?per_page=3&sha=`
const branches = ['main', 'minor']

const currentBranch = ref(branches[0])
const commits = ref([])

watchEffect(async () => {
  // this effect will run immediately and then
  // re-run whenever currentBranch.value changes
  const url = `${API_URL}${currentBranch.value}`
  commits.value = await (await fetch(url)).json()
})

function truncate(v) {
  const newline = v.indexOf('\n')
  return newline > 0 ? v.slice(0, newline) : v
}

function formatDate(v) {
  return v.replace(/T|Z/g, ' ')
}
</script>

<template>
<View class="gap-2 p-4">
<Text class="text-2xl font-bold">Latest Vue Core Commits</Text>
<!-- PORT: <input type="radio" v-model> is a Radio, checked and changed by hand; NSH's radio draws nothing, so the dot is the app's -->
<RadioGroup axis="horizontal" accessibilityLabel="Branch" class="flex-row gap-4">
  <Radio v-for="branch in branches" :key="branch" :checked="currentBranch === branch" class="group flex-row items-center gap-1.5" @change="currentBranch = branch">
    <View class="size-4 items-center justify-center rounded-full border border-border">
      <View class="size-2 rounded-full group-checked:bg-foreground" />
    </View>
    <Text>{{ branch }}</Text>
  </Radio>
</RadioGroup>
<Text>vuejs/core@{{ currentBranch }}</Text>
<!-- PORT: <ul>/<li> are Views, each line of text a row; <a :href> is a Link -->
<View v-if="commits.length > 0" class="gap-5">
  <View v-for="{ html_url, sha, author, commit } in commits" :key="sha">
    <View class="flex-row flex-wrap gap-1">
      <Link :href="html_url"><Text class="text-[#42b883]">{{ sha.slice(0, 7) }}</Text></Link>
      <Text>- {{ truncate(commit.message) }}</Text>
    </View>
    <View class="flex-row flex-wrap gap-1">
      <Text>by</Text>
      <Link :href="author.html_url"><Text class="font-bold text-[#42b883]">{{ commit.author.name }}</Text></Link>
      <Text>at</Text>
      <Text class="font-bold">{{ formatDate(commit.author.date) }}</Text>
    </View>
  </View>
</View>
</View>
</template>
