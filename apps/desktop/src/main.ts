import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { applyPlatformAttr } from "./lib/platform";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/components.css";

applyPlatformAttr();

const app = createApp(App);
app.use(createPinia());
app.mount("#app");
