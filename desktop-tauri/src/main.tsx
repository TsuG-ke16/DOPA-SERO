import React from "react";
import ReactDOM from "react-dom/client";
import "./index.css";
import App from "./App";
import { TaskbarBar } from "./components/TaskbarBar";

const params = new URLSearchParams(window.location.search);
const view = params.get("view");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {view === "taskbar" ? <TaskbarBar /> : <App />}
  </React.StrictMode>
);
