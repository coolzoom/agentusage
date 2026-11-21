import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { Ball } from "./components/Ball";
import { Stage } from "./components/Stage";
import "./styles.css";

const label = getCurrentWindow().label;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {label === "ball" ? <Ball /> : label === "stage" ? <Stage /> : <App />}
  </React.StrictMode>,
);
