import React from "react";
import ReactDOM from "react-dom/client";
import "./index.css";
import App from "./App";
import { TaskbarBar } from "./components/TaskbarBar";
import { DesktopPet } from "./components/DesktopPet";

const params = new URLSearchParams(window.location.search);
const view = params.get("view");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {view === "taskbar" ? (
      <TaskbarBar />
    ) : view === "pet" ? (
      // デスクトップを歩き回るキャラ（試作）
      <DesktopPet />
    ) : (
      <App />
    )}
  </React.StrictMode>
);
