<script setup lang="ts">
import { Window } from "nsh/desktop";
import Todos from "./Todos.vue";
</script>

<!-- The app itself: nsh-vue compiles it to App.tsx, NSH's entry, which mounts it. -->
<template>
  <Window id="main"><Todos /></Window>
</template>
