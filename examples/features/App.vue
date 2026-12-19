<script setup lang="ts">
import { Scroll } from "nsh";
import { Window } from "nsh/desktop";
import Features from "./Features.vue";
import "./router";
</script>

<!-- The app itself: nsh-vue compiles it to App.tsx, NSH's entry, beside it (not in
     the outDir), which mounts it. -->
<template>
  <Window id="main" title="nsh-vue features">
    <Scroll class="flex-1 bg-background text-foreground"><Features /></Scroll>
  </Window>
</template>
