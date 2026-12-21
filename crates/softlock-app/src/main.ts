import { mount } from "svelte";
import "./ui/tokens.css";
import App from "./App.svelte";

const target = document.getElementById("app");
if (!target) {
  throw new Error("missing app root");
}

export default mount(App, { target });
