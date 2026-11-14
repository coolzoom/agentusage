import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { Ball } from "./components/Ball";
import "./styles.css";

const isBall = getCurrentWindow().label === "ball";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {isBall ? <Ball /> : <App />}
  </React.StrictMode>,
);
