import React from "react";
import ReactDOM from "react-dom/client";
import StandaloneGameApp from "./StandaloneGameApp";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <StandaloneGameApp />
  </React.StrictMode>,
);
