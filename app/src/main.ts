import "uplot/dist/uPlot.min.css";
import "./app.css";

import { mount } from "svelte";

import App from "./App.svelte";
import { library } from "./lib/enclosures.svelte";
import { loadSolver } from "./lib/solver";
import { app } from "./lib/state.svelte";

await loadSolver();
await library.load();
app.init();
mount(App, { target: document.getElementById("app")! });
