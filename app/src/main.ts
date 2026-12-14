import "uplot/dist/uPlot.min.css";
import "./app.css";

import { mount } from "svelte";

import App from "./App.svelte";
import { loadSolver } from "./lib/solver";
import { app } from "./lib/state.svelte";

await loadSolver();
app.init();
mount(App, { target: document.getElementById("app")! });
