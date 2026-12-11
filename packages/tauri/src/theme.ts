export type Theme = "system" | "light" | "dark";

export function applyTheme(theme: Theme) {
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const isDark = theme === "dark" || (theme === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", isDark);
}

export function initSystemTheme() {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  applyTheme("system");
  media.addEventListener("change", () => applyTheme("system"));
}
