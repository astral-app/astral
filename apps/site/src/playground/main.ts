import { mount } from "svelte";
import "./styles/playground.css";
import "./styles/phone.css";
import "../ui/ui.css";
import App from "./App.svelte";

mount(App, { target: document.body });
