import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import Notice from "./Notice";
import "./styles.css";

// The browser's own menu has nothing to do with the app, but it can paste text.
document.addEventListener("contextmenu", (event) => {
  const { target } = event;
  const isText = target instanceof HTMLInputElement && target.type === "text";
  if (!isText) event.preventDefault();
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {location.hash === "#notice" ? <Notice /> : <App />}
  </StrictMode>,
);
