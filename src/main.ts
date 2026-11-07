import "./styles.css";

const app = document.querySelector<HTMLDivElement>("#app");
if (app) {
  const title = document.createElement("h1");
  title.textContent = "Git Events Monitor";
  app.append(title);
}
