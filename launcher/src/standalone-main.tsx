import React from "react";
import ReactDOM from "react-dom/client";
import StandaloneAcnhApp from "./StandaloneAcnhApp";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <StandaloneAcnhApp />
  </React.StrictMode>,
);
