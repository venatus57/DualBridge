import { mount } from "svelte";
// Fonts are bundled: the app works offline and the CSP only allows 'self'.
// Archivo's width axis gives the condensed italic display style.
import "@fontsource-variable/archivo/wdth.css";
import "@fontsource-variable/archivo/wdth-italic.css";
import "@fontsource-variable/martian-mono/wdth.css";
import "./app.css";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
