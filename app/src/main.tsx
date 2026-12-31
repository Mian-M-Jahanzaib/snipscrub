import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles.css";

// The browser's own menu has nothing to do with the app, but it can paste text.
document.addEventListener("contextmenu", (event) => {
  if (!(event.target instanceof HTMLTextAreaElement)) event.preventDefault();
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
