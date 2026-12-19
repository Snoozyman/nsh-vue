<script setup lang="ts">
import { Text, View } from "nsh";
</script>

<template>
  <View class="gap-2 p-3">
    <Text>Home page</Text>
    <RouterLink to="/users/1"><Text class="text-primary underline">User 1</Text></RouterLink>
    <RouterLink :to="{ name: 'about' }"><Text class="text-primary underline">About us</Text></RouterLink>
    <RouterLink to="/old"><Text class="text-primary underline">Old about</Text></RouterLink>
  </View>
</template>
