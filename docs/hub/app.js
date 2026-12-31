(() => {
  const root = document.documentElement;
  const toggle = document.getElementById("theme-toggle");
  const media = window.matchMedia("(prefers-color-scheme: dark)");

  function resolvedTheme() {
    const explicit = root.getAttribute("data-theme");
    if (explicit === "dark" || explicit === "light") return explicit;
    return media.matches ? "dark" : "light";
  }

  function syncThemeButton() {
    if (!toggle) return;
    const isDark = resolvedTheme() === "dark";
    toggle.setAttribute("aria-pressed", String(isDark));
    toggle.setAttribute(
      "aria-label",
      isDark ? "Switch to light theme" : "Switch to dark theme",
    );
  }

  const saved = localStorage.getItem("hdh-theme");
  if (saved === "dark" || saved === "light") {
    root.setAttribute("data-theme", saved);
  }
  syncThemeButton();

  toggle?.addEventListener("click", () => {
    const next = resolvedTheme() === "dark" ? "light" : "dark";
    root.setAttribute("data-theme", next);
    localStorage.setItem("hdh-theme", next);
    syncThemeButton();
  });

  media.addEventListener("change", syncThemeButton);

  // Project status filter
  const filterBtns = Array.from(document.querySelectorAll(".filter-btn"));
  const cards = Array.from(document.querySelectorAll(".projects-grid .card"));

  for (const btn of filterBtns) {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("data-filter") || "all";
      for (const b of filterBtns) {
        const active = b === btn;
        b.classList.toggle("is-active", active);
        b.setAttribute("aria-pressed", String(active));
      }
      for (const card of cards) {
        const status = card.getAttribute("data-status");
        card.hidden = target !== "all" && status !== target;
      }
    });
  }

  // Non-blocking latest SoftLock release tag lookup (gracefully ignored if offline)
  const verEl = document.getElementById("softlock-version");
  if (verEl) {
    fetch("https://api.github.com/repos/whyarealltheuserstaken/softlock/releases/latest", {
      headers: { Accept: "application/vnd.github+json" },
    })
      .then((res) => (res.ok ? res.json() : null))
      .then((data) => {
        if (data && typeof data.tag_name === "string" && data.tag_name.length > 0) {
          verEl.textContent = `${data.tag_name} · Windows x64`;
        }
      })
      .catch(() => {
        // Keep default static badge when offline or rate-limited.
      });
  }
})();
