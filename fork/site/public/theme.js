// Set the theme before first paint: the visitor's saved choice, else the system's.
(function () {
  var root = document.documentElement, saved = null;
  try { saved = localStorage.getItem("theme"); } catch (e) {}
  if (saved !== "light" && saved !== "dark") {
    saved = window.matchMedia && matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  root.setAttribute("data-theme", saved);
  root.className += " js";
})();
