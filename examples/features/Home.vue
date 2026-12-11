<script setup lang="ts">
import { Text, View } from "nsh";
</script>

<template>
  <View class="gap-1">
    <Text>Home page</Text>
    <RouterLink to="/users/1"><Text>User 1</Text></RouterLink>
    <RouterLink :to="{ name: 'about' }"><Text>About us</Text></RouterLink>
    <RouterLink to="/old"><Text>Old about</Text></RouterLink>
  </View>
</template>
