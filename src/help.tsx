import React from "react";
import ReactDOM from "react-dom/client";
import { Help } from "./components/Help";
import "./theme.css";

// The help window is standalone; default it to the dark theme.
document.documentElement.setAttribute("data-theme", "dark");

ReactDOM.createRoot(document.getElementById("help-root") as HTMLElement).render(
  <React.StrictMode>
    <Help />
  </React.StrictMode>
);
