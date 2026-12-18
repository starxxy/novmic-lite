(() => {
  const supported = new Set(["zh-CN", "en"]);
  const buttons = [...document.querySelectorAll("[data-set-lang]")];
  const queryLang = new URLSearchParams(window.location.search).get("lang");
  const storedLang = localStorage.getItem("novmic-lite-guide-lang");

  function normalizeLang(value) {
    if (value === "zh" || value === "zh-CN") return "zh-CN";
    if (value === "en") return "en";
    return null;
  }

  function updateUrl(lang) {
    const url = new URL(window.location.href);
    if (lang === "zh-CN") {
      url.searchParams.delete("lang");
    } else {
      url.searchParams.set("lang", lang);
    }
    window.history.replaceState({}, "", url);
  }

  function setLanguage(lang, options = {}) {
    const nextLang = supported.has(lang) ? lang : "zh-CN";
    document.documentElement.lang = nextLang;
    document.documentElement.dataset.lang = nextLang;
    document.title = nextLang === "en"
      ? "novmic Lite · Guide"
      : "novmic Lite · 操作指南";

    for (const button of buttons) {
      button.setAttribute("aria-pressed", String(button.dataset.setLang === nextLang));
    }

    if (options.persist !== false) {
      localStorage.setItem("novmic-lite-guide-lang", nextLang);
    }
    if (options.updateUrl !== false) {
      updateUrl(nextLang);
    }
  }

  for (const button of buttons) {
    button.addEventListener("click", () => {
      setLanguage(button.dataset.setLang);
    });
  }

  const initialLang = normalizeLang(queryLang)
    || normalizeLang(storedLang)
    || ((navigator.language || "").toLowerCase().startsWith("en") ? "en" : "zh-CN");
  setLanguage(initialLang, { persist: false, updateUrl: Boolean(queryLang) });
})();
