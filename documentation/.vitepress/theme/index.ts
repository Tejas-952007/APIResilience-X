import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import ExplainSimply from "./ExplainSimply.vue";
import Layout from "./Layout.vue";
import "./custom.css";

export default {
  extends: DefaultTheme,
  Layout,
  enhanceApp({ app }) {
    app.component("ExplainSimply", ExplainSimply);
  }
} satisfies Theme;
