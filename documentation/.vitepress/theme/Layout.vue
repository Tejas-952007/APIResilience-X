<script setup lang="ts">
import DefaultTheme from "vitepress/theme";
import ReaderBar from "./ReaderBar.vue";

const { Layout } = DefaultTheme;
</script>

<template>
  <Layout>
    <template #doc-before>
      <ReaderBar />
    </template>
  </Layout>
</template>
