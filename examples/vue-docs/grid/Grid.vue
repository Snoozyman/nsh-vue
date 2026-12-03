<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref, computed } from 'vue'

const props = defineProps({
  data: Array,
  columns: Array,
  filterKey: String
})

const sortKey = ref('')
const sortOrders = ref(
  props.columns.reduce((o, key) => ((o[key] = 1), o), {})
)

const filteredData = computed(() => {
  let { data, filterKey } = props
  if (filterKey) {
    filterKey = filterKey.toLowerCase()
    data = data.filter((row) => {
      return Object.keys(row).some((key) => {
        return String(row[key]).toLowerCase().indexOf(filterKey) > -1
      })
    })
  }
  const key = sortKey.value
  if (key) {
    const order = sortOrders.value[key]
    data = data.slice().sort((a, b) => {
      a = a[key]
      b = b[key]
      return (a === b ? 0 : a > b ? 1 : -1) * order
    })
  }
  return data
})

function sortBy(key) {
  sortKey.value = key
  sortOrders.value[key] *= -1
}

function capitalize(str) {
  return str.charAt(0).toUpperCase() + str.slice(1)
}
</script>

<template>
<View v-if="filteredData.length">
  <View class="flex-row">
    <!-- PORT: a th with @click becomes a Button -->
    <Button v-for="key in columns"
      class="flex-1"
      @press="sortBy(key)">
      <Text :class="{ 'font-semibold': sortKey == key }">{{ capitalize(key) }} {{ sortOrders[key] > 0 ? '▲' : '▼' }}</Text>
    </Button>
  </View>
  <View v-for="entry in filteredData" class="flex-row">
    <Text v-for="key in columns" class="flex-1">
      {{entry[key]}}
    </Text>
  </View>
</View>
<Text v-else>No matches found.</Text>
</template>
