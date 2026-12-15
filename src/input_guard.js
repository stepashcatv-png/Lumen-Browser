(() => {
  let edited = false;
  const onEdit = (e) => {
    if (e.isTrusted) edited = true;
  };
  window.addEventListener("input", onEdit, true);
  window.addEventListener("change", onEdit, true);
  window.__lumenHasEdits = () => edited;
})();
