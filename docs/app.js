(() => {
  const requested = new URLSearchParams(window.location.search).get("lang");
  const current = document.documentElement.lang;
  if (requested === "en" && current !== "en") {
    window.location.replace(`en.html${window.location.hash}`);
  }
})();
