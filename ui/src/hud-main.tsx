import React from "react";
import ReactDOM from "react-dom/client";
import { HudRoot } from "./hud/HudRoot";
import "./global.css";
import "./hud/hud.css";

ReactDOM.createRoot(document.getElementById("hud-root") as HTMLElement).render(
  <React.StrictMode>
    <HudRoot />
  </React.StrictMode>,
);
