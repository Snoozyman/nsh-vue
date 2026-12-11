<script setup lang="ts">
import { Window } from "nsh/desktop";
import Features from "./Features.vue";
import "./router";
</script>

<!-- The app itself: nsh-vue compiles it to App.tsx, NSH's entry, beside it (not in
     the outDir), which mounts it. -->
<template>
  <Window id="main"><Features /></Window>
</template>
