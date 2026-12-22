import { mount } from "svelte";
import "pretendard/dist/web/variable/pretendardvariable.css";
import "./tokens.css";
import "./base.css";
import App from "./App.svelte";

export default mount(App, { target: document.getElementById("app")! });
